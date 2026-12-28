import { currentSession, sessionScope, useSession } from "@open-workspace/client-core/account";
import type { NotificationReviewProps } from "@open-workspace/client-core/apps";
import { showAttentionSnackbar } from "@open-workspace/client-core/attention";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { useLiveEvents } from "@open-workspace/client-core/live";
import { fileAsNow } from "@open-workspace/client-core/storage";
import { UserText } from "@open-workspace/client-core/text";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Dialog } from "@open-workspace/client-core/ui/Dialog";
import { CalendarDays, ChevronRight, ListChecks } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { conversationChanged, copilotSessionRemoved } from "@open-workspace/copilot-contracts";
import type { AgentConversation } from "@open-workspace/copilot-contracts";
import { pendingChangeCapabilities } from "@open-workspace/core/pending-changes";
import type { PendingChangeView } from "@open-workspace/core/pending-changes";
import { useEffect, useState } from "react";
import { MeetingPreview } from "./MeetingPreview";
import { focusOf } from "./next-steps";
import { NextSteps, stepIcons } from "./NextSteps";
import type { DirectReview } from "./NextSteps";
import { ProjectAgenda } from "./NoticeCard";
import { PendingChangesPanel, usePendingChanges } from "./PendingChangesPanel";
import { receipt, receiptKey, recordReceipt, reminderItems } from "./reminder-items";
import type { ReminderItem } from "./reminder-items";
import { ReminderSummary } from "./ReminderSummary";
import { MinutesReview, suggestedTime } from "./ReviewMaterials";
import "./copilot.css";

// Multiple bell entries share a single in-flight read, never a previous user's result.
const reads = new Map<string, Promise<AgentConversation>>();
function read(scope: string) {
  let request = reads.get(scope);
  if (!request) {
    request = callCapability<AgentConversation>("copilot.agent.conversation.get").finally(() => reads.delete(scope));
    reads.set(scope, request);
  }
  return request;
}

type Close = (completed?: boolean) => void;

export default function Reminder({ reference, placement, open, later, onEmpty }: NotificationReviewProps) {
  const scope = sessionScope(useSession());
  const t = useT();
  const [items, setItems] = useState<ReminderItem[]>();
  const [failed, fail] = useState(false);
  const [attempt, retry] = useState(0);
  const reload = () => retry((value) => value + 1);
  useLiveEvents([conversationChanged, copilotSessionRemoved], reload, reload);
  useEffect(
    () =>
      scheduleLoad(() => {
        if (!scope) return;
        let live = true;
        fail(false);
        void read(scope).then(
          async (view) => {
            if (!live) return;
            const rows = reminderItems(view.notices, reference);
            // A person may have closed this review and finished in a separate Office tab.
            await Promise.all(
              rows.map(async (row) => {
                const key = receiptKey(scope, row);
                const { pending } = receipt(key);
                if (!pending) return;
                const result = await callCapability<{ item: PendingChangeView }>(pendingChangeCapabilities.get, {
                  id: pending,
                }).catch(() => undefined);
                if (!live || sessionScope(currentSession()) !== scope || receipt(key).pending !== pending) return;
                const status = result?.item.status;
                if (status === "confirmed" || status === "discarded" || status === "expired")
                  recordReceipt(key, { finished: true });
              }),
            );
            if (live) setItems(rows);
          },
          () => {
            if (live) fail(true);
          },
        );
        return () => {
          live = false;
        };
      }),
    [scope, reference, attempt],
  );
  const rows = scope ? items?.filter((row) => !receipt(receiptKey(scope, row)).finished) : undefined;
  const empty = !failed && rows?.length === 0 && placement === "card";
  useEffect(() => {
    if (empty) onEmpty?.();
  }, [empty, onEmpty]);
  if (empty && onEmpty) return null;
  if (failed) return <Button onClick={reload}>{t("copilot.reminder.retry")}</Button>;
  if (!scope || !rows) return <LoadingBar label={t("copilot.loading")} />;
  const card = placement === "card";
  return (
    <div className={card ? "cp-reminder" : "cp-reminder cp-reminder-list"}>
      {!rows.length && (
        <span>
          <output>{t("copilot.reminder.caughtUp")}</output>
        </span>
      )}
      {(card ? rows.slice(0, 1) : rows).map((row) => {
        const { source, slot, plan } = row;
        const key = receiptKey(scope, row);
        const saved = receipt(key);
        const step = saved.step ? plan[plan.indexOf(saved.step) + 1] : plan[0];
        const heading = source.project?.title ?? source.meetingRecap?.title ?? source.todo?.title ?? source.title;
        const label = saved.pending
          ? t("copilot.next.reviewChange")
          : step
            ? t("copilot.next.review", { action: t(`copilot.next.draft.${step}`) })
            : slot
              ? t("copilot.reminder.checkTime")
              : t("copilot.reminder.details");
        const launch = () => open((close) => <Review key={key} row={row} heading={heading} id={key} close={close} />);
        if (!card) {
          const Icon = step ? stepIcons[step] : slot ? CalendarDays : ListChecks;
          const title = slot?.title ?? heading;
          const subject = row.preparation?.points[0]?.text ?? focusOf(source);
          const detail = slot?.block
            ? t("copilot.reminder.time", { task: heading, time: suggestedTime(slot.block, false) })
            : subject !== title
              ? subject
              : "";
          const summary = slot
            ? detail
            : detail
              ? t("copilot.reminder.context.step", { action: label, task: detail })
              : label;
          return (
            <Button
              className="cp-reminder-row"
              key={key}
              aria-haspopup="dialog"
              aria-label={t("copilot.reminder.row", { action: label, title, detail })}
              data-testid="notice-review"
              onClick={launch}
            >
              <span className="cp-reminder-icon">
                <Icon size={20} aria-hidden />
              </span>
              <span className="cp-reminder-copy">
                <strong>
                  <UserText>{title}</UserText>
                </strong>
                <small>
                  <UserText>{summary}</UserText>
                </small>
              </span>
              <ChevronRight size={18} aria-hidden />
            </Button>
          );
        }
        return (
          <div key={key} className="cp-reminder-item">
            <ReminderSummary row={row} heading={heading} pending={!!saved.pending} />
            <div className="cp-reminder-actions">
              {later}
              <Button variant="tonal" aria-haspopup="dialog" data-testid="notice-review" onClick={launch}>
                {label}
              </Button>
            </div>
          </div>
        );
      })}
      {!card && (
        <a className="cp-reminder-history" href="#/chat/agent">
          {t("copilot.reminder.history")}
        </a>
      )}
    </div>
  );
}

function Review({ row, heading, id, close }: { row: ReminderItem; heading: string; id: string; close: Close }) {
  const t = useT();
  const [initial] = useState(() => receipt(id));
  const [pending, setPending] = useState(initial.pending);
  const [submittedText, setSubmittedText] = useState<string>();
  const [prior, setPrior] = useState<DirectReview["prior"]>();
  const [failed, fail] = useState(false);
  const step = initial.step ? row.plan[row.plan.indexOf(initial.step) + 1] : row.plan[0];
  const { source, slot, preparation } = row;
  useEffect(() => {
    const file = initial.file;
    if (!file || pending) return;
    let live = true;
    const scope = sessionScope(currentSession());
    async function resume(file: string) {
      const info = await fileAsNow(file);
      if (!info || info.trashedAt || sessionScope(currentSession()) !== scope) throw new Error();
      const text =
        info.kind === "smartdoc" || info.kind === "doc"
          ? await callCapability<string>("office.doc.read", { id: file })
          : "";
      if (live && scope === sessionScope(currentSession())) setPrior({ file, name: info.name, text });
    }
    void resume(file).catch(() => {
      if (live) fail(true);
    });
    return () => {
      live = false;
    };
  }, [initial, pending]);

  function finish() {
    recordReceipt(id, { finished: true });
    close(true);
  }
  const saved: DirectReview["saved"] = (action, result, more) => {
    if ("pending" in result && result.pending) {
      recordReceipt(id, { pending: result.pending });
      setSubmittedText(result.submittedText);
      setPending(result.pending);
      return;
    }
    if (more) {
      recordReceipt(id, { step: action, ...("file" in result && { file: result.file }) });
      return;
    }
    finish();
    if ("send" in result && result.send) {
      const { mailbox, id: send, remainingMs } = result.send;
      showAttentionSnackbar(
        {
          text: t("copilot.reminder.queued"),
          undoLabel: t("copilot.reminder.undo"),
          onUndo: async () => {
            const response = await callCapability<{ cancelled: boolean }>("mail.outbox.undo", { mailbox, send });
            if (response.cancelled) recordReceipt(id, initial);
            showAttentionSnackbar({
              text: t(response.cancelled ? "copilot.reminder.undone" : "copilot.reminder.tooLate"),
            });
          },
        },
        remainingMs,
      );
    } else {
      showAttentionSnackbar({ text: t("copilot.reminder.saved", { action: t(`copilot.next.draft.${action}`) }) });
    }
  };

  if (!pending && !failed && step && (!initial.file || prior)) {
    return <NextSteps source={source} refresh={async () => {}} direct={{ step, prior, saved, close }} />;
  }
  return (
    <Dialog
      open
      title={heading}
      closeLabel={t("copilot.close")}
      className="cp-next"
      onOpenChange={(open) => {
        if (!open) close();
      }}
    >
      {pending ? (
        <ReviewChange
          pending={pending}
          submittedText={submittedText}
          settled={(state) => {
            finish();
            showAttentionSnackbar({
              text: t(state === "confirmed" ? "copilot.pending.confirmedNotice" : "copilot.pending.discardedNotice"),
            });
          }}
        />
      ) : failed ? (
        <p role="alert">{t("copilot.material.changed")}</p>
      ) : initial.file && !prior ? (
        <LoadingBar label={t("copilot.loading")} />
      ) : slot && source.project ? (
        <ProjectAgenda agenda={[slot]} refresh={async () => {}} onScheduled={finish} />
      ) : preparation ? (
        <MeetingPreview preview={preparation} />
      ) : source.minutes ? (
        <MinutesReview minutes={source.minutes} />
      ) : source.meetingRecap ? (
        <Button href={source.meetingRecap.link}>{t("copilot.private.recapOpenMinutes")}</Button>
      ) : source.todo ? (
        <Button href={"#/calendar/tasks/item/" + encodeURIComponent(source.todo.id)}>{source.todo.title}</Button>
      ) : (
        source.project && (
          <Button href={"#/projects/p/" + encodeURIComponent(source.project.id) + "?section=progress"}>
            {t("copilot.reminder.project")}
          </Button>
        )
      )}
    </Dialog>
  );
}

function ReviewChange({
  pending,
  settled,
  submittedText,
}: {
  pending: string;
  submittedText?: string;
  settled(state: "confirmed" | "discarded"): void;
}) {
  const t = useT();
  const changes = usePendingChanges([]);
  if (changes.loaded === undefined) return <LoadingBar label={t("copilot.loading")} />;
  const items = changes.items.filter((item) => item.id === pending);
  if (!items.length) return <Button href="#/copilot/approvals">{t("copilot.next.reviewChange")}</Button>;
  return (
    <PendingChangesPanel
      compact
      submittedText={submittedText}
      settled={settled}
      changes={{ ...changes, items, directEdits: [] }}
    />
  );
}
