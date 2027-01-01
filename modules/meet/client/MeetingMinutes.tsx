import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { useLiveRevision } from "@open-workspace/client-core/live";
import { useFormatLocale } from "@open-workspace/client-core/localization";
import { displayDate } from "@open-workspace/client-core/model";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { errorText, Modal } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { FileText } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { TextField } from "@open-workspace/client-core/ui/TextField";
import type { MeetingAccess, MeetingBrief, MeetingMinutesLink } from "@open-workspace/core/call-after-meeting";
import { useEffect, useId, useState } from "react";
import { MeetingScope } from "./MeetingAccess";
import "./meet.css";
import { minutesInOccurrence } from "./when";

type Target =
  | { meeting: string; start?: string; end?: string; call?: never }
  | { call: string; meeting?: never; start?: never; end?: never };

const events = [
  "workspace.request.*",
  "authorization.access.changed",
  "minutes.summary.ready",
  "minutes.summary.edited",
];

export default function MeetingMinutes({ meeting, call, start, end }: Target) {
  const t = useT();
  const locale = useFormatLocale();
  const [links, setLinks] = useState<MeetingMinutesLink[]>([]);
  const [opened, setOpened] = useState<string>();
  const revision = useLiveRevision(events, (event) => {
    if (event.type === "minutes.summary.ready") return links.length === 0;
    const data = event.data as { resource?: string | { id?: string }; id?: string };
    const resource = typeof data.resource === "string" ? data.resource : data.resource?.id;
    return links.some(
      (link) =>
        link.summary === resource || link.summary === event.subject || (link.request && link.request === data.id),
    );
  });

  useEffect(
    () =>
      scheduleLoad(() => {
        let active = true;
        let timer: ReturnType<typeof setTimeout> | undefined;
        let tries = 0;
        async function load() {
          const result = await callCapability<{ summaries?: MeetingMinutesLink[] }>(
            "meet.minutes.status",
            call ? { call } : { meeting },
          ).catch(() => undefined);
          if (!active) return;
          const entries = result?.summaries ?? [];
          setLinks(entries);
          // Closing the room can precede filing the document. Retry only on the immediate end screen.
          if (call && result && !entries.length && tries++ < 5) timer = setTimeout(() => void load(), 15000);
        }
        void load();
        return () => {
          active = false;
          clearTimeout(timer);
        };
      }),
    [meeting, call, revision],
  );

  const shown =
    start && end ? links.filter((link) => minutesInOccurrence(link, Date.parse(start), Date.parse(end))) : links;
  return (
    <>
      {shown.map((link) => {
        const { access, request, summary, startedAt } = link;
        const when =
          shown.length > 1 ? " · " + displayDate(startedAt, locale, { dateStyle: "short", timeStyle: "short" }) : "";
        const title = t("meet.minutes.title") + when;
        if (access === "replay")
          return (
            <Button
              key={summary}
              variant="tonal"
              icon={FileText}
              href={"#/meet/minutes/" + encodeURIComponent(summary)}
            >
              {title}
            </Button>
          );
        if (!access && request)
          return (
            <Button key={summary} variant="text" icon={FileText} href={"#/requests/" + encodeURIComponent(request)}>
              {title} · {t("drive.askAccess.follow")}
            </Button>
          );
        return (
          <MinutesEntry
            key={summary}
            title={title}
            link={link}
            open={opened === summary}
            onClose={() => setOpened(undefined)}
            onOpen={() => setOpened(summary)}
            onRequest={(id) => {
              setLinks((current) =>
                current.map((row) =>
                  row.summary === summary && row.access !== "replay" ? { ...row, request: id } : row,
                ),
              );
              setOpened(undefined);
            }}
          />
        );
      })}
    </>
  );
}

function MinutesEntry({
  title,
  link,
  open,
  onOpen,
  onClose,
  onRequest,
}: {
  title: string;
  link: MeetingMinutesLink;
  open: boolean;
  onOpen(): void;
  onClose(): void;
  onRequest(id: string): void;
}) {
  const t = useT();
  const heading = useId();
  const read = link.access === "minutes";
  const label = read ? title : title + " · " + t("drive.askAccess.ask");
  return (
    <>
      <Button variant={read ? "tonal" : "outlined"} icon={FileText} onClick={onOpen}>
        {label}
      </Button>
      {open && (
        <Modal className="mr-share-dialog" labelledBy={heading} onClose={onClose}>
          <h2 id={heading}>{label}</h2>
          <MinutesContents link={link} onClose={onClose} onRequest={onRequest} />
        </Modal>
      )}
    </>
  );
}

function MinutesContents({
  link,
  onClose,
  onRequest,
}: {
  link: MeetingMinutesLink;
  onClose(): void;
  onRequest(id: string): void;
}) {
  const t = useT();
  const read = link.access === "minutes";
  const [brief, setBrief] = useState<MeetingBrief>();
  const [scope, setScope] = useState<MeetingAccess>("replay");
  const [message, setMessage] = useState("");
  const [problem, setProblem] = useState<string>();
  const [pending, setPending] = useState(false);
  const [upgrade, setUpgrade] = useState(false);
  useEffect(
    () =>
      scheduleLoad(() => {
        if (!read) return;
        let live = true;
        void callCapability<MeetingBrief>("minutes.brief.get", { summary: link.summary }).then(
          (value) => {
            if (live) setBrief(value);
          },
          (error) => {
            if (live) setProblem(errorText(error));
          },
        );
        return () => {
          live = false;
        };
      }),
    [read, link.summary],
  );

  async function ask() {
    if (pending) return;
    setPending(true);
    setProblem(undefined);
    try {
      const { request } = await callCapability<{ request: string }>("meet.minutes.request", {
        summary: link.summary,
        scope: read ? "replay" : scope,
        ...(message.trim() && { message: message.trim() }),
      });
      onRequest(request);
    } catch (error) {
      setProblem(errorText(error));
    } finally {
      setPending(false);
    }
  }

  if (read && !upgrade)
    return (
      <>
        {brief ? <BriefContent brief={brief} /> : problem ? <p role="alert">{problem}</p> : <LoadingBar />}
        <div className="mr-share-buttons">
          {link.request ? (
            <Button href={"#/requests/" + encodeURIComponent(link.request)}>{t("drive.askAccess.follow")}</Button>
          ) : (
            brief && (
              <Button onClick={() => setUpgrade(true)}>
                {t(link.transcriptOnly ? "meet.minutes.askTranscript" : "meet.minutes.askReplay")}
              </Button>
            )
          )}
          <Button variant="tonal" onClick={onClose}>
            {t("meet.close")}
          </Button>
        </div>
      </>
    );
  return (
    <>
      {read ? (
        <p>{t(link.transcriptOnly ? "meet.minutes.withTranscript" : "meet.minutes.withReplay")}</p>
      ) : (
        <MeetingScope transcriptOnly={link.transcriptOnly} value={scope} disabled={pending} onChange={setScope} />
      )}
      <TextField
        label={t("drive.askAccess.message")}
        maxLength={500}
        value={message}
        disabled={pending}
        onChange={(event) => setMessage(event.target.value)}
      />
      {problem && <p role="alert">{problem}</p>}
      <div className="mr-share-buttons">
        <Button onClick={read ? () => setUpgrade(false) : onClose} disabled={pending}>
          {t("meet.minutes.cancel")}
        </Button>
        <Button variant="filled" disabled={pending} onClick={() => void ask()}>
          {t("drive.askAccess.ask")}
        </Button>
      </div>
    </>
  );
}

export function BriefContent({ brief }: { brief: MeetingBrief }) {
  const t = useT();
  return (
    <article className="mr-brief">
      {brief.overview && <p>{brief.overview}</p>}
      {brief.items.map(({ text, kind, assigneeId, dueDate }, index) => {
        const split = kind === "action" ? -1 : text.indexOf("\n\n");
        const firstAction = kind === "action" && brief.items[index - 1]?.kind !== "action";
        return (
          <section key={index}>
            {firstAction && <h3>{t("meet.minutes.actions")}</h3>}
            {split > 0 && <h3>{text.slice(0, split)}</h3>}
            <p>{split > 0 ? text.slice(split + 2) : text}</p>
            {assigneeId && <PersonChip id={assigneeId} />}
            {dueDate && <time dateTime={dueDate}>{dueDate}</time>}
          </section>
        );
      })}
    </article>
  );
}
