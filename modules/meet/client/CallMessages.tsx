import { callCapability } from "@open-workspace/client-core/capabilities";
import { DriveLinkCards } from "@open-workspace/client-core/files/DriveLinkCards";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayDateFormatter } from "@open-workspace/client-core/model";
import { download, errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Download } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { useEffect, useState } from "react";
import type { RefCallback } from "react";
import { AgentMark } from "./AgentTile";
import { saidName } from "./said-name";

export interface Message {
  files?: string[];
  id: string;
  author: { id: string; name: string };
  byAgent?: boolean;
  text: string;
  at: number;
}

export function MessageItems({ messages }: { messages: Message[] }) {
  const t = useT();
  const time = displayDateFormatter(useLocale(), { hour: "numeric", minute: "2-digit" });
  return messages.map((message) => (
    <li key={message.id} data-by-agent={message.byAgent ? "true" : undefined}>
      <strong>
        {saidName(message.author.name, t)}
        {message.byAgent && (
          <>
            {" "}
            <AgentMark />
          </>
        )}
      </strong>
      <time>{time(message.at)}</time>
      <p>{message.text}</p>
      <DriveLinkCards text={message.text} files={message.files} />
    </li>
  ));
}

/** Ask for this session when opened. Sharing a recording grants no access to the call's chat. */
export default function CallMessages({ call, archiveRef }: { call: string; archiveRef?: RefCallback<HTMLDivElement> }) {
  const t = useT();
  const locale = useLocale();
  const [exporting, setExporting] = useState(false);
  const [messages, setMessages] = useState<Message[]>();
  const [files, setFiles] = useState<string[]>([]);
  const [problem, setProblem] = useState<string>();
  useEffect(() => {
    const controller = new AbortController();
    async function read() {
      try {
        const answer = await callCapability<{ messages: Message[] }>(
          "meet.message.list",
          { call },
          { signal: controller.signal },
        );
        if (!controller.signal.aborted) setMessages(answer.messages);
      } catch (error) {
        if (!controller.signal.aborted) setProblem(errorText(error));
      }
    }
    async function readFiles() {
      try {
        const answer = await callCapability<{ files: string[] }>(
          "meet.file.list",
          { call },
          { signal: controller.signal },
        );
        if (!controller.signal.aborted) setFiles(answer.files);
      } catch {
        // The messages still carry links to their own attachments.
      }
    }
    void read();
    void readFiles();
    return () => controller.abort();
  }, [call]);
  async function exportChat() {
    if (exporting) return;
    setExporting(true);
    try {
      // The attendee may have lost access since the history was opened.
      const current = await callCapability<{ messages: Message[] }>("meet.message.list", { call });
      const time = displayDateFormatter(locale, { dateStyle: "medium", timeStyle: "medium" });
      const entries = current.messages.map((message) => {
        const name = saidName(message.author.name, t);
        const agent = message.byAgent ? " (" + t("meet.hosting.mark") + ")" : "";
        const attachments = message.files?.length ? "[" + t("meet.callFiles") + " · " + message.files.length + "]" : "";
        return ["[" + time(message.at) + "] " + name + agent, message.text, attachments].filter(Boolean).join("\n");
      });
      download(new Blob([entries.join("\n\n")], { type: "text/plain;charset=utf-8" }), "meeting-chat.txt");
    } catch (error) {
      setProblem(errorText(error));
    } finally {
      setExporting(false);
    }
  }
  if (problem) return <p role="alert">{problem}</p>;
  if (!messages) return <LoadingBar />;
  if (!messages.length && !files.length) return <p>{t("workspace.picker.empty")}</p>;
  const history = (
    <>
      {messages.length > 0 && (
        <Button icon={Download} disabled={exporting} onClick={() => void exportChat()}>
          {t("meet.chat.export")}
        </Button>
      )}
      {files.length > 0 && (
        <section>
          <h3>{t("meet.callFiles")}</h3>
          <DriveLinkCards files={files} />
        </section>
      )}
      <ol className="mm-list">
        <MessageItems messages={messages} />
      </ol>
    </>
  );
  return archiveRef ? (
    <div className="mr-chat-history" ref={archiveRef}>
      {history}
    </div>
  ) : (
    history
  );
}
