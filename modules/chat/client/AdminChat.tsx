import { holdsPrivilege, useAdminGrants } from "@open-workspace/client-core/admin";
import type { AdminPageProps } from "@open-workspace/client-core/admin";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { formatWhen } from "@open-workspace/client-core/model";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { ChevronLeft, ChevronRight } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { adminPrivilegeIds } from "@open-workspace/core/admin-privileges";
import { useCallback, useEffect, useRef, useState } from "react";
import { ChatPolicyPanel } from "./ChatPolicyPanel";
import { ForwardPolicy } from "./ForwardPolicy";
import { AdminForwardRules } from "./ForwardRules";
import { MessageStylePolicy } from "./MessageStylePolicy";
import { AdminEmoji } from "./OrganizationEmoji";
import "./chat.css";

/*
 * Admin › Apps › Chat (CHAT-072, CAT-42): the provider's state, how much it holds, groups and spaces with their
 * members, never their messages. An administrator removes a member from a space, gives a space a manager or deletes a
 * space; each goes through Chat's capabilities, which record it in the audit log.
 */

interface Overview {
  provider: { configured: boolean; ready: boolean; reason?: string; server?: string; version?: string };
  conversations: number;
  messages: number;
  lastBackup: number | null;
}
interface Listed {
  id: string;
  kind: "group" | "space";
  name: string;
  department?: string;
  allowsGuests: boolean;
  createdAt: number;
  lastActivityAt: number;
  members: { id: string; name: string; role: string; external: boolean }[];
}

const pageSize = 20;

function ConversationMembers({ entry }: { entry: Listed }) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const [members, setMembers] = useState<Listed["members"]>([]);
  const [offset, setOffset] = useState(0);
  const [more, setMore] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const read = useCallback(
    async (start: number) => {
      setBusy(true);
      setError("");
      try {
        const [room] = await callCapability<(Listed & { moreMembers?: boolean })[]>("chat.admin.conversation.list", {
          conversation: entry.id,
          memberOffset: start,
          memberLimit: pageSize,
        });
        setMembers(room?.members ?? []);
        setOffset(start);
        setMore(Boolean(room?.moreMembers));
      } catch (failure) {
        setError(errorText(failure));
      } finally {
        setBusy(false);
      }
    },
    [entry.id],
  );
  function update(work: Promise<unknown>) {
    setBusy(true);
    void work.then(
      () => read(0),
      (failure) => {
        setError(errorText(failure));
        setBusy(false);
      },
    );
  }
  return (
    <details
      onToggle={(event) => {
        setOpen(event.currentTarget.open);
        if (event.currentTarget.open) void read(0);
      }}
    >
      <summary>{t("chat.admin.roster")}</summary>
      {open && (
        <>
          {error && (
            <p role="alert" className="ad-error">
              {error}
            </p>
          )}
          {busy ? (
            <LoadingBar label={t("chat.admin.loadingMembers")} />
          ) : (
            <>
              <ul className="ch-admin-members">
                {members.map((member) => (
                  <li key={member.id}>
                    <PersonChip id={member.id} name={member.name} size={22} />
                    {member.role === "manager" ? ` (${t("chat.manager")})` : ""}
                    {member.external ? ` · ${t("chat.external")}` : ""}
                    {entry.kind === "space" && member.role !== "manager" && !member.external && (
                      <button
                        type="button"
                        className="ad-button"
                        onClick={() =>
                          update(callCapability("chat.admin.manager.add", { conversation: entry.id, user: member.id }))
                        }
                      >
                        {t("chat.makeManager")}
                      </button>
                    )}
                    <button
                      type="button"
                      className="ad-button"
                      onClick={() =>
                        update(callCapability("chat.admin.member.remove", { conversation: entry.id, user: member.id }))
                      }
                    >
                      {t("chat.removeFromSpace")}
                    </button>
                  </li>
                ))}
              </ul>
              {offset > 0 && (
                <Button variant="outlined" className="ad-button" onClick={() => void read(offset - pageSize)}>
                  {t("chat.admin.previousMembers")}
                </Button>
              )}
              {more && (
                <Button variant="outlined" className="ad-button" onClick={() => void read(offset + pageSize)}>
                  {t("chat.admin.nextMembers")}
                </Button>
              )}
            </>
          )}
        </>
      )}
    </details>
  );
}

export default function AdminChat(props: AdminPageProps) {
  // Its people read nothing else here: a department's administrator is refused what the rest of the page asks for.
  return props.panel === "style" ? (
    <MessageStylePolicy scopes={props.delegatedScopes} roleAssignments={props.roleAssignments} />
  ) : (
    <ChatAdministration panel={props.panel} />
  );
}

function ChatAdministration({ panel }: { panel?: string }) {
  const t = useT();
  const locale = useLocale();
  const grants = useAdminGrants();
  // Forwarding is ruled per connected chat platform, and those are listed to whoever manages the connections.
  const managesPlatforms = !grants || holdsPrivilege(grants, adminPrivilegeIds.identityAppsManage);
  const managesSpaces = !grants || holdsPrivilege(grants, adminPrivilegeIds.chatSpacesManage);
  const needsRooms = managesSpaces && (panel === "spaces" || (panel === "connections" && managesPlatforms));
  const [search, setSearch] = useState("");
  const query = panel === "spaces" ? search.trim() : "";
  const [cursors, setCursors] = useState<string[]>([]);
  const [overview, setOverview] = useState<Overview>();
  const [conversations, setConversations] = useState<Listed[]>();
  const [error, setError] = useState("");
  const [more, setMore] = useState(false);
  const [loading, setLoading] = useState(false);
  const pending = useRef<AbortController | undefined>(undefined);
  const readConversations = useCallback(
    async (pages: string[] = []) => {
      if (!needsRooms) return;
      pending.current?.abort();
      const controller = new AbortController();
      pending.current = controller;
      const { signal } = controller;
      const after = pages.at(-1);
      setError("");
      setLoading(true);
      try {
        const batch = await callCapability<Listed[]>(
          "chat.admin.conversation.list",
          { limit: pageSize + 1, summary: true, ...(query && { query }), ...(after && { after }) },
          { signal },
        );
        if (signal.aborted) return;
        const rows = batch.slice(0, pageSize);
        // Forwarding keeps earlier options selectable. The member table shows one page at a time.
        setConversations((previous) => (panel === "connections" && after ? [...(previous ?? []), ...rows] : rows));
        setCursors(pages);
        setMore(batch.length > pageSize);
      } catch (failure) {
        if (!signal.aborted) setError(errorText(failure));
      } finally {
        if (!signal.aborted) setLoading(false);
      }
    },
    [needsRooms, panel, query],
  );
  useEffect(
    () =>
      scheduleLoad(() => {
        setError("");
        setLoading(false);
        setConversations(undefined);
        setCursors([]);
        setMore(false);
        if (panel === "service") {
          const controller = new AbortController();
          const { signal } = controller;
          void callCapability<Overview>("chat.admin.overview.get", {}, { signal }).then(setOverview, (failure) => {
            if (!signal.aborted) setError(errorText(failure));
          });
          return () => controller.abort();
        }
        if (!needsRooms) return;
        // Admin reads are audited. Wait for typing to settle before searching.
        const timer = query ? window.setTimeout(() => void readConversations(), 300) : undefined;
        if (!query) void readConversations();
        return () => {
          window.clearTimeout(timer);
          pending.current?.abort();
        };
      }),
    [needsRooms, panel, query, readConversations],
  );
  async function deleteSpace(conversation: string) {
    const signal = pending.current?.signal;
    setLoading(true);
    try {
      await callCapability("chat.admin.conversation.delete", { conversation });
      if (!signal?.aborted) await readConversations(conversations?.length === 1 ? cursors.slice(0, -1) : cursors);
    } catch (failure) {
      if (!signal?.aborted) {
        setError(errorText(failure));
        setLoading(false);
      }
    }
  }
  const last = conversations?.at(-1);
  return (
    <>
      {error && (
        <p className="ad-error" role="alert">
          {error}
        </p>
      )}
      {panel === "service" && overview && (
        <dl className="ch-admin-facts" aria-label={t("chat.adminServer")}>
          <dt>{t("chat.adminServer")}</dt>
          <dd>
            {!overview.provider.configured
              ? t("chat.adminNotConfigured")
              : overview.provider.ready
                ? t("chat.adminRunning")
                : t("chat.adminNotAnswering")}
            {overview.provider.reason ? ` (${overview.provider.reason})` : ""}
          </dd>
          <dt>{t("chat.adminVersion")}</dt>
          <dd>
            {[overview.provider.server, overview.provider.version].filter(Boolean).join(" ") || t("chat.adminUnknown")}
          </dd>
          <dt>{t("chat.adminHolds")}</dt>
          <dd>{t("chat.adminCounts", { conversations: overview.conversations, messages: overview.messages })}</dd>
          <dt>{t("chat.adminBackup")}</dt>
          <dd>{overview.lastBackup ? formatWhen(overview.lastBackup, locale) : t("chat.adminNoBackup")}</dd>
        </dl>
      )}
      <div hidden={panel !== "policy"}>
        <ChatPolicyPanel />
      </div>
      {panel === "emoji" && <AdminEmoji />}
      {panel === "connections" && (
        <>
          {managesPlatforms && (
            <p className="ad-actions">
              <a className="ad-button" href="#/admin/p/identity.platforms">
                {t("chat.admin.platforms")}
              </a>
            </p>
          )}
          {managesPlatforms && (
            <ForwardPolicy
              conversations={(conversations ?? []).map((room) => ({ ...room, name: room.name || room.id }))}
              onBind={(id, department) =>
                setConversations((rooms) =>
                  rooms?.map((room) => (room.id === id ? { ...room, department: department ?? undefined } : room)),
                )
              }
              onConflict={() => void readConversations()}
            />
          )}
          <AdminForwardRules />
        </>
      )}
      {panel === "connections" && needsRooms && more && last && (
        <button
          type="button"
          className="text-button"
          disabled={loading}
          onClick={() => void readConversations([last.id])}
        >
          {t("chat.rules.moreConversations")}
        </button>
      )}
      {panel === "spaces" && !managesSpaces && <p className="ad-message">{t("chat.admin.spacesDenied")}</p>}
      {panel === "spaces" && managesSpaces && (
        <section className="ad-section">
          <h2>{t("chat.adminConversations")}</h2>
          <div className="ad-filters">
            <input
              className="ad-input"
              type="search"
              aria-label={t("chat.admin.search")}
              placeholder={t("chat.admin.search")}
              maxLength={128}
              value={search}
              onChange={(event) => setSearch(event.target.value)}
            />
            {(more || cursors.length > 0) && (
              <div className="ad-list-pages">
                <span aria-live="polite">{t("workspace.search.page", { number: cursors.length + 1 })}</span>
                <IconButton
                  icon={ChevronLeft}
                  label={t("workspace.admin.previous")}
                  disabled={loading || !cursors.length}
                  onClick={() => void readConversations(cursors.slice(0, -1))}
                />
                <IconButton
                  icon={ChevronRight}
                  label={t("workspace.admin.next")}
                  disabled={loading || !more}
                  onClick={() => last && void readConversations([...cursors, last.id])}
                />
              </div>
            )}
          </div>
          {loading && <LoadingBar label={t("chat.admin.loadingMembers")} />}
          {error && !conversations && (
            <Button variant="outlined" className="ad-button" onClick={() => void readConversations()}>
              {t("chat.retry")}
            </Button>
          )}
          {conversations && !conversations.length && (
            <p className="ad-message">{t(query ? "workspace.admin.noMatches" : "chat.adminNone")}</p>
          )}
          {conversations && conversations.length > 0 && (
            <div className="ad-scroll">
              <table className="ad-table ad-records" aria-label={t("chat.adminConversations")}>
                <thead>
                  <tr>
                    <th>{t("chat.adminName")}</th>
                    <th>{t("chat.adminKind")}</th>
                    <th>{t("chat.adminMembers")}</th>
                    <th>{t("chat.adminActivity")}</th>
                    <th aria-label={t("chat.moreMessageActions")} />
                  </tr>
                </thead>
                <tbody>
                  {conversations.map((entry) => (
                    <tr key={entry.id}>
                      <td className="ad-record-title">{entry.name || entry.id}</td>
                      <td className="ad-record-status">
                        {entry.kind === "space" ? t("chat.adminSpace") : t("chat.adminGroup")}
                        {entry.allowsGuests ? ` · ${t("chat.external")}` : ""}
                      </td>
                      <td>
                        <ConversationMembers entry={entry} />
                      </td>
                      <td data-label={t("chat.adminActivity")}>{formatWhen(entry.lastActivityAt, locale)}</td>
                      <td>
                        {entry.kind === "space" && (
                          <button
                            type="button"
                            className="ad-button"
                            disabled={loading}
                            onClick={() => void deleteSpace(entry.id)}
                          >
                            {t("chat.deleteSpace")}
                          </button>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </section>
      )}
    </>
  );
}
