import { useSession } from "@open-workspace/client-core/account";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { PeoplePicker } from "@open-workspace/client-core/people/PeoplePicker";
import { workspaceOrigin } from "@open-workspace/client-core/server";
import { errorText, useOfferedApp } from "@open-workspace/client-core/shell";
import { ChevronLeft, ChevronRight, Copy, Mail, MessageSquare, Phone } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import type { CallSnapshot } from "@open-workspace/core/call";
import { useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import type { MeetingView } from "./common";

interface Destination {
  id: string;
  name?: string;
  encrypted?: boolean;
  people?: { id: string; name: string }[];
  avatarPeople?: { id: string; name: string }[];
}

export function Invite({
  meeting,
  snapshot,
  refresh,
  children,
}: {
  meeting: MeetingView;
  snapshot: CallSnapshot;
  refresh?(): void;
  children: ReactNode;
}) {
  const t = useT();
  const chat = useOfferedApp("chat");
  const principal = useSession()?.principal;
  const [mode, setMode] = useState<"call" | "email" | "chat">();
  const [copied, setCopied] = useState(false);
  const link = workspaceOrigin() + "/#/meet/" + meeting.code;
  const [query, setQuery] = useState("");
  const [user, setUser] = useState("");
  const [rooms, setRooms] = useState<Destination[]>();
  const [conversation, setConversation] = useState("");
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState("");
  const [sent, setSent] = useState(false);
  const retry = useRef<{ conversation: string; id: string }>(undefined);
  const excluded = snapshot.participants
    .filter((p) => p.admission !== "left" && p.admission !== "invited")
    .map((p) => p.user.id);
  useEffect(() => {
    if (mode !== "chat" || !chat) return;
    const controller = new AbortController();
    const { signal } = controller;
    void callCapability<Destination[]>("chat.conversation.list", {}, { signal }).then(
      (items) => {
        if (signal.aborted) return;
        return setRooms(items.filter((item) => !item.encrypted));
      },
      (error) => {
        if (!signal.aborted) setProblem(errorText(error));
      },
    );
    return () => controller.abort();
  }, [mode, chat]);

  async function invite() {
    if (busy || !principal?.workspace) return;
    setBusy(true);
    setProblem("");
    try {
      if (mode === "call") {
        await callCapability("rtc.call.invite", { call: snapshot.call.id, user });
        setQuery("");
        setUser("");
        refresh?.();
      } else if (mode === "chat" && conversation) {
        if (retry.current?.conversation !== conversation)
          retry.current = { conversation, id: "m-" + crypto.randomUUID() };
        await callCapability("chat.message.send", {
          ...retry.current,
          expectedWorkspace: principal.workspace.id,
          expectedUser: principal.user.id,
          text: link,
        });
        retry.current = undefined;
        setConversation("");
        setSent(true);
      }
    } catch (error) {
      setProblem(errorText(error));
    } finally {
      setBusy(false);
    }
  }
  if (!mode) {
    const methods = { call: Phone, chat: MessageSquare, email: Mail };
    return (
      <div className="mp-ways">
        {(["call", "chat", "email"] as const).map((channel) => {
          if (channel === "chat" && !chat) return null;
          const Icon = methods[channel];
          return (
            <button
              type="button"
              key={channel}
              onClick={() => {
                setProblem("");
                setCopied(false);
                setMode(channel);
              }}
            >
              <Icon size={18} />
              {t(`meet.invite.${channel}`)}
              <ChevronRight size={16} />
            </button>
          );
        })}
        <button
          type="button"
          onClick={async () => {
            setProblem("");
            try {
              await navigator.clipboard.writeText(link);
              setCopied(true);
            } catch (error) {
              setCopied(false);
              setProblem(errorText(error));
            }
          }}
        >
          <Copy size={18} />
          {copied ? t("meet.home.copied") : t("meet.info.copy")}
        </button>
        {problem && <p role="alert">{problem}</p>}
      </div>
    );
  }
  return (
    <div className="mp-invite">
      <button
        type="button"
        className="mp-back"
        disabled={busy}
        aria-label={t("meet.recordingFile.back")}
        onClick={() => {
          setMode(undefined);
          setRooms(undefined);
          setProblem("");
          setSent(false);
          setConversation("");
          setUser("");
          setQuery("");
        }}
      >
        <ChevronLeft size={18} />
        {t(`meet.invite.${mode}`)}
      </button>
      {mode === "email" ? (
        children
      ) : (
        <div className="mp-external-invite">
          {mode === "call" ? (
            <div className="mp-external-row">
              <PeoplePicker
                kinds={["person"]}
                exclude={excluded}
                disabled={busy}
                label={t("meet.invite.member")}
                placeholder={t("meet.invite.member")}
                value={query}
                onValueChange={(value) => {
                  setQuery(value);
                  setUser("");
                }}
                onPick={(item) => {
                  setUser(item.id);
                  setQuery(item.name);
                }}
              />
              <button type="button" onClick={() => void invite()} disabled={busy || !user || excluded.includes(user)}>
                {t("meet.invite.ring")}
              </button>
            </div>
          ) : rooms ? (
            <>
              <SelectControl
                aria-label={t("meet.invite.destination")}
                value={conversation}
                disabled={busy}
                onChange={(event) => {
                  setSent(false);
                  setConversation(event.target.value);
                }}
              >
                <option value="">{t(rooms.length ? "meet.invite.destination" : "meet.invite.empty")}</option>
                {rooms.map((room) => (
                  <option key={room.id} value={room.id}>
                    {room.name ||
                      (room.people ?? room.avatarPeople)
                        ?.filter((p) => p.id !== principal?.user.id)
                        .map((p) => p.name)
                        .join(", ") ||
                      room.id}
                  </option>
                ))}
              </SelectControl>
              <div className="mp-external-row">
                <button type="button" onClick={() => void invite()} disabled={busy || !conversation}>
                  {t("meet.invite.sendLink")}
                </button>
              </div>
              {sent && <output>{t("meet.invite.sent")}</output>}
            </>
          ) : (
            !problem && <LoadingBar label={t("meet.invite.destination")} />
          )}
          {problem && (
            <p className="mp-problem" role="alert">
              {problem}
            </p>
          )}
        </div>
      )}
    </div>
  );
}
