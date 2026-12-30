import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { UserText } from "@open-workspace/client-core/text";
import { Button } from "@open-workspace/client-core/ui/Button";
import { ExternalLink, ListChecks, Mail } from "@open-workspace/client-core/ui/icons";
import { TextArea } from "@open-workspace/client-core/ui/TextArea";
import { usePendingAction } from "@open-workspace/client-core/ui/usePendingAction";
import type { AgentNotice } from "@open-workspace/copilot-contracts";
import { requestPage } from "@open-workspace/core/request";
import { useState } from "react";

export function Followup({ notice, mail }: { notice: string; mail: NonNullable<AgentNotice["followup"]> }) {
  const t = useT();
  const [text, setText] = useState(mail.reply ?? "");
  const actions = usePendingAction();
  const busy = !!actions.pending;
  const [request, setRequest] = useState("");
  const [error, setError] = useState("");
  async function propose() {
    setError("");
    try {
      const answer = await callCapability<{ request: string }>("copilot.agent.followup.reply", {
        notice,
        recipients: mail.recipients,
        text,
      });
      setRequest(answer.request);
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    }
  }
  return (
    <>
      <a
        className="cp-mail-subject"
        href={`#/mail/${encodeURIComponent(mail.mailbox)}/all/${encodeURIComponent(mail.message)}`}
      >
        <Mail size={20} aria-hidden />
        <UserText>{mail.subject || t("copilot.followup.thread")}</UserText>
      </a>
      <blockquote>
        <UserText>{mail.excerpt}</UserText>
      </blockquote>
      {mail.recipients.length > 0 && (
        <div className="cp-mail-reply">
          <p>
            <UserText>{t("copilot.followup.to", { recipients: mail.recipients.join(", ") })}</UserText>
          </p>
          <TextArea
            className="cp-draft-field"
            label={t("copilot.followup.reply")}
            rows={4}
            value={text}
            maxLength={4000}
            readOnly={busy}
            error={error}
            errorSide="top"
            revealError
            onChange={(event) => {
              setText(event.target.value);
              setRequest("");
              setError("");
            }}
          />
        </div>
      )}
      <div className="cp-card-actions">
        <Button variant="text" icon={ListChecks} href={`#/calendar/tasks/item/${encodeURIComponent(mail.item)}`}>
          {t("copilot.followup.task")}
        </Button>
        {mail.recipients.length > 0 &&
          (request ? (
            <Button variant="filled" icon={ExternalLink} href={requestPage(request)}>
              {t("copilot.work.openRequest")}
            </Button>
          ) : (
            <Button
              variant="filled"
              {...actions.button("review", !text.trim())}
              onClick={() => void actions.run("review", propose)}
            >
              {t("copilot.followup.review")}
            </Button>
          ))}
      </div>
    </>
  );
}
