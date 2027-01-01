import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { useLiveRevision } from "@open-workspace/client-core/live";
import { useFormatLocale } from "@open-workspace/client-core/localization";
import { displayDate } from "@open-workspace/client-core/model";
import { errorText } from "@open-workspace/client-core/shell";
import { filesChanged } from "@open-workspace/client-core/storage";
import { Button } from "@open-workspace/client-core/ui/Button";
import { FileText } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import type { MeetingMinutesLink } from "@open-workspace/core/call-after-meeting";
import { useEffect, useState } from "react";
import { minutesInOccurrence } from "./when";

type Target =
  | { meeting: string; start?: string; end?: string; call?: never }
  | { call: string; meeting?: never; start?: never; end?: never };

const events = ["workspace.request.*", "files.file.*", "minutes.summary.ready"];

export default function MeetingMinutes({ meeting, call, start, end }: Target) {
  const t = useT();
  const locale = useFormatLocale();
  const [links, setLinks] = useState<MeetingMinutesLink[]>([]);
  const [pending, setPending] = useState<string>();
  const [problem, setProblem] = useState<string>();
  const revision = useLiveRevision(events, (event) => {
    if (event.type === "minutes.summary.ready") return links.length === 0;
    const data = event.data as { resource?: { id?: string }; id?: string };
    const relevant = links.some(
      (link) =>
        link.file &&
        (link.file === data.resource?.id || link.file === event.subject || (link.request && link.request === data.id)),
    );
    // The request decision may arrive before Drive updates the open tab’s catalog.
    if (relevant && event.type === "workspace.request.approved") filesChanged();
    return relevant;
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

  async function ask(file: string) {
    if (pending) return;
    setPending(file);
    setProblem(undefined);
    try {
      const request = await callCapability<{ id: string }>("drive.access.request", { id: file, role: "viewer" });
      setLinks((current) =>
        current.map((link) => (link.file === file && !link.readable ? { ...link, request: request.id } : link)),
      );
    } catch (error) {
      setProblem(errorText(error));
    } finally {
      setPending(undefined);
    }
  }

  const shown =
    start && end ? links.filter((link) => minutesInOccurrence(link, Date.parse(start), Date.parse(end))) : links;
  return (
    <>
      {shown.map(({ file, readable, request, summary, startedAt }) => {
        const when =
          shown.length > 1 ? " · " + displayDate(startedAt, locale, { dateStyle: "short", timeStyle: "short" }) : "";
        const title = t("meet.minutes.title") + when;
        const key = file ?? summary;
        if (summary || (file && readable)) {
          const href = summary
            ? "#/meet/minutes/" + encodeURIComponent(summary) + "/0"
            : "#/file/" + encodeURIComponent(file!);
          return (
            <Button key={key} variant="tonal" icon={FileText} href={href} onClick={file ? filesChanged : undefined}>
              {title}
            </Button>
          );
        }
        if (request)
          return (
            <Button key={key} variant="text" icon={FileText} href={"#/requests/" + encodeURIComponent(request)}>
              {title} · {t("drive.askAccess.follow")}
            </Button>
          );
        return (
          file && (
            <Button key={key} variant="outlined" icon={FileText} disabled={!!pending} onClick={() => void ask(file)}>
              {title} · {t("drive.askAccess.ask")}
            </Button>
          )
        );
      })}
      {problem && <span role="alert">{problem}</span>}
    </>
  );
}
