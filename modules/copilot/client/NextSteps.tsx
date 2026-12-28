import { currentSession, sessionScope, useSession } from "@open-workspace/client-core/account";
import { appById } from "@open-workspace/client-core/apps";
import type { ApprovalFormProps, ScheduleSurfaceProps } from "@open-workspace/client-core/apps";
import { callCapability, capabilityAvailability } from "@open-workspace/client-core/capabilities";
import { translateParts, useT } from "@open-workspace/client-core/i18n";
import { displayFormats, displayTimeZone } from "@open-workspace/client-core/localization";
import { PeoplePicker } from "@open-workspace/client-core/people/PeoplePicker";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { useOfferedApp } from "@open-workspace/client-core/shell";
import { fileAsNow } from "@open-workspace/client-core/storage";
import { UserText } from "@open-workspace/client-core/text";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Dialog } from "@open-workspace/client-core/ui/Dialog";
import {
  CalendarDays,
  ClipboardList,
  Ellipsis,
  Presentation,
  Sheet,
  FileText,
  FolderPlus,
  Globe,
  ListChecks,
  Mail,
  MessagesSquare,
  Pencil,
  ShieldCheck,
  Workflow,
} from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { Menu } from "@open-workspace/client-core/ui/Menu";
import type { MenuEntry } from "@open-workspace/client-core/ui/Menu";
import { Select } from "@open-workspace/client-core/ui/Select";
import { TextArea } from "@open-workspace/client-core/ui/TextArea";
import { TextField } from "@open-workspace/client-core/ui/TextField";
import { usePendingAction } from "@open-workspace/client-core/ui/usePendingAction";
import type { AgentConversation, ScheduledActionList } from "@open-workspace/copilot-contracts";
import type { Principal } from "@open-workspace/core/api";
import { PROJECT_CAPABILITIES } from "@open-workspace/core/projects";
import type { ProjectRecord } from "@open-workspace/core/projects";
import { createTimeService } from "@open-workspace/intl/time";
import { Suspense, useEffect, useState } from "react";
import {
  contactFor,
  currentSource,
  dashboard,
  focusOf,
  linkedFiles,
  reviewFacts,
  stepOperations,
  steps,
  suggestions,
} from "./next-steps";
import type { Person, Step, StepSource } from "./next-steps";
import { OutputFile } from "./OutputFile";
import { reviewMaterials } from "./review-materials";
import { Preview, suggestedTime } from "./ReviewMaterials";
import { cronFor } from "./schedule-time";

type PreparedFile = { file: string; name: string; text: string };
export type ReviewResult =
  | {
      href: string;
      pending?: string;
      submittedText?: string;
      send?: { mailbox: string; id: string; remainingMs: number };
    }
  | PreparedFile;
type Result = ReviewResult;
export type DirectReview = {
  step: Step;
  prior?: PreparedFile;
  close(): void;
  saved(key: Step, result: ReviewResult, more: boolean): void;
};
type Context = { project?: ProjectRecord };
type Mailbox = { address: string; rights: { sendAs: boolean }; abilities?: { ability: string; available: boolean }[] };

export const stepIcons = {
  sheet: Sheet,
  slide: Presentation,
  task: ListChecks,
  meeting: CalendarDays,
  chat: MessagesSquare,
  mail: Mail,
  report: FileText,
  contract: FileText,
  update: Pencil,
  approval: ShieldCheck,
  project: FolderPlus,
  flow: Workflow,
  site: Globe,
  form: ClipboardList,
};
const groups: Step[][] = [
  ["task", "meeting", "chat", "mail", "approval"],
  ["report", "sheet", "slide", "contract", "update", "form"],
  ["project", "flow", "site"],
];

async function readContext(source: StepSource, signal: AbortSignal) {
  const project = source.project
    ? await callCapability<ProjectRecord>(
        PROJECT_CAPABILITIES.goalGet,
        { projectId: source.project.id, scheduleZone: displayTimeZone() },
        { signal },
      )
    : undefined;
  return { project };
}

/** Suggestions are scoped to one current notice. The worker never picks guests, sends a message or publishes a file. */
export function NextSteps({
  source: live,
  refresh,
  review,
  secondary,
  direct,
}: {
  direct?: DirectReview;
  secondary?: boolean;
  source: StepSource;
  refresh(): Promise<void>;
  review?(): void;
}) {
  const t = useT();
  const session = useSession();
  const scope = sessionScope(session);
  const [snapshot, capture] = useState<StepSource>();
  const source = snapshot ?? live;
  const [current, choose] = useState<Step | undefined>(direct?.step);
  const [guided, setGuided] = useState(!!direct);
  const [available, setAvailable] = useState<Step[]>();
  const [failed, setFailed] = useState(false);
  const chat = useOfferedApp("chat");
  const mail = useOfferedApp("mail");
  useEffect(() => {
    let active = true;
    const operations = [...new Set(Object.values(stepOperations))];
    void Promise.all(
      operations.map(async (id) => ((await capabilityAvailability(id))?.state === "ready" ? id : undefined)),
    )
      .then((ids) => {
        if (active) setAvailable(steps.filter((key) => ids.includes(stepOperations[key])));
      })
      .catch(() => {
        if (active) setFailed(true);
      });
    return () => {
      active = false;
    };
  }, [scope]);
  const [context, setContext] = useState<Context>();

  const [results, setResults] = useState<Partial<Record<Step, Result>>>({});
  const open = !!current;
  const projectId = source.project?.id;
  useEffect(
    () =>
      scheduleLoad(() => {
        if (!open) return;
        const controller = new AbortController();
        setFailed(false);
        void readContext(source, controller.signal).then(
          (result) => {
            if (!controller.signal.aborted) setContext(result);
          },
          () => {
            if (!controller.signal.aborted) setFailed(true);
          },
        );
        return () => controller.abort();
      }),
    [open, projectId, source.id, scope],
  );
  const start = (key: Step, follow = false) => {
    capture(live);
    setGuided(follow);
    choose(key);
  };
  const close = () => {
    direct?.close();
    capture(undefined);
    choose(undefined);
    setContext(undefined);
  };
  const allowed = (key: Step) => {
    if (!available?.includes(key)) return false;
    if (key === "chat") return Boolean(chat?.prepareChatDraft);
    if (key === "mail") return Boolean(mail);
    return Boolean(source.project) || !["sheet", "slide", "update"].includes(key);
  };
  const plan = suggestions(source);
  const first = plan.find((key) => !results[key]);
  const index = current && guided ? plan.indexOf(current) : -1;
  const prior = index > 0 ? (results[plan[index - 1]] ?? direct?.prior) : undefined;
  const completed = current && results[current];
  const label = (key: Step) => t(`copilot.next.${key}`);
  const draft = (key: Step) => t(`copilot.next.draft.${key}`);
  function done(key: Step, result: Result) {
    setResults((previous) => ({ ...previous, [key]: result }));
    const next = index >= 0 && plan[index + 1];
    const advance = next && allowed(next) && !results[next];
    direct?.saved(key, result, !!advance);
    if (advance) choose(next);
  }
  async function verify() {
    if (sessionScope(currentSession()) !== scope) throw new Error(t("copilot.material.changed"));
    const view = await callCapability<AgentConversation>("copilot.agent.conversation.get");
    if (!currentSource(source, view.notices) || sessionScope(currentSession()) !== scope) {
      await refresh();
      throw new Error(t("copilot.material.changed"));
    }
    if (context?.project) {
      const fresh = await callCapability<ProjectRecord>(PROJECT_CAPABILITIES.goalGet, {
        projectId: context.project.id,
        scheduleZone: displayTimeZone(),
      });
      if (fresh.state !== "active" || fresh.version !== context.project.version)
        throw new Error(t("copilot.material.changed"));
      if (source.project && (current === "chat" || current === "mail")) {
        const self = session?.principal?.user.id ?? "";
        if (
          JSON.stringify(contactFor(source.project, fresh, self)) !==
          JSON.stringify(contactFor(source.project, context.project, self))
        )
          throw new Error(t("copilot.material.changed"));
      }
    }
  }
  const title = source.project?.title ?? source.meetingRecap?.title ?? source.title;
  const entries: MenuEntry[] = [];
  for (const group of groups) {
    const choices = group.filter(allowed);
    if (!choices.length) continue;
    if (entries.length) entries.push({ id: "before-" + group[0], separator: true });
    for (const key of choices)
      entries.push({ id: key, icon: stepIcons[key], label: label(key), onSelect: () => start(key) });
  }
  if (review)
    entries.push({ id: "review", icon: ListChecks, label: t("copilot.projectAlert.review"), onSelect: review });
  const primary = first && allowed(first) ? first : undefined;
  const next = primary && plan[plan.indexOf(primary) + 1];
  const principal = session?.principal;
  const loadFailed = failed || (session !== undefined && !principal);
  const loading = !available || !context || session === undefined;
  const unavailable =
    current && (!allowed(current) || (current === "update" && context && !linkedFiles(context.project).length));
  return (
    <>
      {!direct && (
        <div className="cp-next-row">
          {primary && (
            <Button
              variant={secondary ? "text" : "tonal"}
              size="sm"
              aria-haspopup="dialog"
              onClick={() => start(primary, true)}
            >
              {t("copilot.next.review", { action: draft(primary) })}
            </Button>
          )}
          {next && allowed(next) && (
            <span className="cp-plan-note">{t("copilot.next.after", { action: draft(next) })}</span>
          )}
          {!first && plan.length > 0 && (
            <Button size="sm" onClick={() => start(plan[plan.length - 1])}>
              {t("copilot.next.done", { action: draft(plan[plan.length - 1]) })}
            </Button>
          )}
          {!!entries.length && (
            <Menu
              className="cp-next-menu"
              trigger={<Ellipsis size={20} />}
              triggerLabel={t("copilot.next.more")}
              triggerClassName="ow-ui-icon-btn cp-next-overflow"
              entries={entries}
            />
          )}
        </div>
      )}
      {current && (loading || loadFailed || completed || unavailable) && (
        <Dialog
          open
          onOpenChange={(value) => {
            if (!value) close();
          }}
          title={title}
          closeLabel={t("copilot.close")}
          className="cp-next"
        >
          {loadFailed ? (
            <p role="alert">{t("copilot.next.loadFailed")}</p>
          ) : loading ? (
            <LoadingBar placement="dialog" label={t("copilot.loading")} />
          ) : completed ? (
            "file" in completed ? (
              <OutputFile id={completed.file} />
            ) : (
              <Button href={completed.href} variant="tonal">
                {t(current === "update" ? "copilot.next.reviewChange" : "copilot.next.open")}
              </Button>
            )
          ) : (
            <p>
              <output>{t("copilot.next.unavailable", { action: label(current) })}</output>
            </p>
          )}
        </Dialog>
      )}
      {current && principal && context && available && !unavailable && !completed && !failed && (
        <ReviewStep
          key={`${scope}:${current}`}
          principal={principal}
          step={current}
          source={source}
          project={context.project}
          verify={verify}
          progress={
            index >= 0 && plan.length > 1
              ? t("copilot.next.progressStep", { index: index + 1, count: plan.length })
              : undefined
          }
          prior={prior && "file" in prior ? prior : undefined}
          guided={guided}
          inPlace={!!direct}
          close={close}
          done={(result) => done(current, result)}
        />
      )}
    </>
  );
}

function ReviewStep({
  principal,
  step,
  source,
  project,
  close,
  verify,
  done,
  prior,
  progress,
  guided,
  inPlace,
}: {
  principal: Principal;
  step: Step;
  source: StepSource;
  project?: ProjectRecord;
  close(): void;
  verify(): Promise<void>;
  done(result: Result): void;
  prior?: PreparedFile;
  progress?: string;
  guided: boolean;
  inPlace: boolean;
}) {
  const t = useT();
  const self = principal.user.id;
  const zone = displayTimeZone();
  const focus = focusOf(source);
  const topic = project?.title ?? source.meetingRecap?.title ?? source.title;
  const facts = reviewFacts(source, (item) =>
    t(`copilot.projectAlert.${item.kind}`, {
      title: item.title,
      date: displayFormats()?.plainDate(item.date, { year: "numeric", month: "short", day: "numeric" }) ?? item.date,
    }),
  );
  const owner = project && source.project ? contactFor(source.project, project, self) : undefined;
  const [people, setPeople] = useState<Person[]>(owner ? [owner] : []);
  const [key] = useState(() => crypto.randomUUID());
  const [title, setTitle] = useState(() =>
    step === "task"
      ? source.project || source.todo
        ? t("copilot.next.follow", { focus })
        : focus
      : step === "sheet"
        ? t("copilot.material.tracker")
        : step === "slide"
          ? t("copilot.material.brief")
          : step === "mail" && prior
            ? prior.name
            : step === "flow"
              ? t("copilot.next.flowTitle", { focus: source.project?.routine ?? focus })
              : step === "report"
                ? t("copilot.next.progress", { topic })
                : step === "mail"
                  ? t("copilot.next.mailTitle", { topic, focus })
                  : step === "meeting"
                    ? t("copilot.next.meetingTitle", { topic, focus })
                    : t("copilot.next.title", { topic, action: t(`copilot.next.${step}`) }),
  );
  const [body, setBody] = useState(() => {
    if (prior && (step === "chat" || step === "mail")) return t("copilot.next.handoff", { topic, content: prior.text });
    if (step === "chat" || step === "mail") return t("copilot.next.message", { topic, focus });
    if (step === "flow") return t("copilot.next.instruction", { topic, focus: source.project?.routine ?? focus });
    if (step === "contract") return t("copilot.next.outline", { topic, focus });
    if (step === "form") return t("copilot.next.questions", { focus });
    if (step === "report") {
      const follow = owner ? [t("copilot.next.reportOwner", { name: owner.name, focus })] : [];
      for (const item of source.project?.items ?? []) {
        if (item.prerequisite)
          follow.push(t("copilot.next.reportDependency", { before: item.prerequisite.title, after: item.title }));
        if (item.openTask)
          follow.push(t("copilot.next.reportGate", { task: item.openTask.title, milestone: item.title }));
        if (item.overlapWith)
          follow.push(t("copilot.next.reportClash", { task: item.title, other: item.overlapWith.title }));
      }
      if (!follow.length) follow.push(t("copilot.next.reportFirst", { focus }));
      return [t("copilot.next.reportStatus"), ...facts, "", t("copilot.next.reportFollow"), ...new Set(follow)].join(
        "\n",
      );
    }
    return prior?.text ?? facts.join("\n");
  });
  const filesToUpdate = linkedFiles(project);
  const [file, selectFile] = useState(filesToUpdate.length === 1 ? filesToUpdate[0].resource.id : "");
  const material =
    (step === "sheet" || step === "slide") && source.project
      ? reviewMaterials(
          [source.project],
          [],
          t,
          suggestedTime,
          (date) => displayFormats()?.plainDate(date) ?? date,
          step,
        ).find((item) => item.kind === step)
      : undefined;
  if (prior && material?.kind === "slide" && material.slides.length) {
    const cover = material.slides[0];
    cover.notes = [cover.notes, t("copilot.next.basedOn", { name: prior.name })].filter(Boolean).join("\n");
  }
  const [address, setAddress] = useState(owner?.email ?? "");
  const [mailboxes, setMailboxes] = useState<Mailbox[]>();
  const [mailbox, setMailbox] = useState("");
  const [frequency, setFrequency] = useState<"weekdays" | "daily" | "custom">("weekdays");
  const [time, setTime] = useState("09:00");
  const [custom, setCustom] = useState("");
  const cron = frequency === "custom" ? custom.trim() : time && cronFor(frequency, time, "1", "1");
  const [templates, setTemplates] = useState<ApprovalFormProps["templates"]>();
  const [native, showNative] = useState(false);
  const [error, setError] = useState("");
  const actions = usePendingAction();
  const busy = !!actions.pending;
  const contact = step === "chat" || step === "mail";
  const Calendar = appById("calendar")?.Schedule;
  const Approval = appById("approvals")?.approvalForm;
  const files = step === "contract" || step === "report";
  useEffect(() => {
    const controller = new AbortController();
    const signal = controller.signal;
    async function load() {
      if (step === "mail") {
        const answer = await callCapability<{ mailboxes: Mailbox[] }>("mail.mailbox.list", {}, { signal });
        const choices = answer.mailboxes.filter(
          (row) => row.rights.sendAs && row.abilities?.some((entry) => entry.ability === "drafts" && entry.available),
        );
        if (!signal.aborted) {
          setMailboxes(choices);
          if (choices.length === 1) setMailbox(choices[0].address);
        }
      }
      if (step === "approval") {
        const answer = await callCapability<{ templates: ApprovalFormProps["templates"] }>(
          "approvals.template.list",
          { status: "published" },
          { signal },
        );
        if (!signal.aborted) setTemplates(answer.templates);
      }
    }
    void load().catch(() => {
      if (!signal.aborted) setError(t("copilot.next.loadFailed"));
    });
    return () => controller.abort();
  }, [step]);

  const confirm = async (send = false) => {
    setError("");
    try {
      await verify();
      const save = <T,>(id: string, data: object) => callCapability<T>(id, data, { idempotencyKey: key });
      const op = stepOperations[step];
      const name = title.trim();
      const text = body.trim();
      if (step === "meeting" || step === "approval") {
        showNative(true);
      } else if (step === "chat") {
        const prepare = appById("chat")?.prepareChatDraft;
        if (!prepare || !principal.workspace || !people.length) throw new Error(t("copilot.next.loadFailed"));
        const room = await save<{ id: string }>(op, {
          kind: people.length === 1 ? "direct" : "group",
          people: people.map((row) => row.id),
          id: key,
        });
        const route = await prepare({
          workspace: principal.workspace.id,
          user: self,
          conversation: room.id,
          text,
          revision: key,
        });
        if (!route) throw new Error(t("copilot.next.chatFailed"));
        done({ href: "#" + route });
      } else if (step === "mail" && send) {
        const held = await callCapability<{ send: string; remainingMs: number }>(
          "mail.message.send",
          {
            mailbox,
            send: key,
            to: [address.trim()],
            cc: [],
            bcc: [],
            subject: name,
            text,
            attachments: [],
            undo: true,
          },
          { idempotencyKey: key },
        );
        done({
          href: "#/mail/" + encodeURIComponent(mailbox),
          send: { id: held.send, remainingMs: held.remainingMs, mailbox },
        });
      } else if (step === "mail") {
        await save(op, {
          mailbox,
          to: [address.trim()],
          cc: [],
          bcc: [],
          subject: name,
          text,
          attachments: [],
          keep: [],
        });
        done({ href: "#/mail/" + encodeURIComponent(mailbox) + "/drafts" });
      } else if (step === "task") {
        const task = await save<{ id: string }>(op, { title: name, notes: text });
        done({ href: "#/calendar/tasks/item/" + encodeURIComponent(task.id) });
      } else if (step === "update" && project) {
        const selected = await fileAsNow(file);
        if (!selected || selected.trashedAt || !["doc", "smartdoc", "sheet", "slide"].includes(selected.kind))
          throw new Error(t("copilot.next.noBranch"));
        const staged = await save<{ pendingChangeId?: string }>(op, {
          notice: source.id,
          projectId: project.id,
          expectedVersion: project.version,
          file,
          format: selected.kind === "smartdoc" ? "doc" : selected.kind,
          text,
        });
        done({ href: "#/copilot/approvals", pending: staged.pendingChangeId, submittedText: text });
      } else if (step === "project") {
        const made = await save<{ id: string }>(op, { title: name, summary: text });
        done({ href: "#/projects/p/" + encodeURIComponent(made.id) });
      } else if (step === "form") {
        const questions = text
          .split("\n")
          .filter((row) => row.trim())
          .map((title, order) => ({
            id: "q" + (order + 1),
            title,
            type: "short_answer",
            sectionId: "sec-1",
            order,
            required: false,
          }));
        const made = await save<{ id: string }>(op, { title: name, questions });
        done({ href: "#/forms/" + encodeURIComponent(made.id) });
      } else if (step === "site") {
        const content = dashboard(
          name,
          text.split("\n").filter((row) => row.trim()),
        );
        const made = await save<{ id: string }>(op, { name, files: [{ path: "index.html", content }] });
        done({ href: "#/sites/" + encodeURIComponent(made.id) });
      } else if (step === "flow") {
        const existing = await callCapability<ScheduledActionList>("copilot.schedule.list");
        const prompt = project ? [t("copilot.next.scope", { id: project.id }), text].join("\n") : text;
        const same = existing.actions.find(
          (row) => row.name === name && row.cron === cron && row.timeZone === zone && row.prompt === prompt,
        );
        const made =
          same ??
          (await save<{ id: string }>(op, {
            name,
            prompt,
            cron,
            timeZone: zone,
            enabled: false,
            tools: project ? [PROJECT_CAPABILITIES.goalGet] : [],
          }));
        done({ href: "#/flows/f/" + encodeURIComponent(made.id) });
      } else if (material) {
        const made = await save<{ id: string }>(op, { ...material, name });
        done({ file: made.id, name, text: facts.join("\n") });
      } else if (files) {
        const made = await save<{ id: string }>(op, { name, text, kind: step === "report" ? "smartdoc" : "doc" });
        done({ file: made.id, name, text });
      }
    } catch (failure) {
      setError(
        step === "update"
          ? t("copilot.next.noBranch")
          : failure instanceof Error
            ? failure.message
            : t("copilot.material.failed"),
      );
    }
  };

  const loading = <LoadingBar placement="dialog" label={t("copilot.loading")} />;
  if ((guided || native) && step === "approval" && Approval && templates?.length) {
    return (
      <Suspense fallback={loading}>
        <Approval
          templates={templates}
          initialTitle={prior?.name ?? title}
          onClose={close}
          supplement={
            prior
              ? () => (
                  <p>
                    {t("copilot.next.savedSource", { name: prior.name })}{" "}
                    <a href={"#/file/" + encodeURIComponent(prior.file)} target="_blank" rel="noopener noreferrer">
                      {t("copilot.next.open")}
                    </a>
                  </p>
                )
              : undefined
          }
          onSubmit={async (input) => {
            await verify();
            const result = project
              ? (
                  await callCapability<{ binding: { resource: { id: string } } }>(
                    PROJECT_CAPABILITIES.goalApprovalStart,
                    { projectId: project.id, ...input },
                    { idempotencyKey: key },
                  )
                ).binding.resource
              : await callCapability<{ id: string }>("approvals.request.create", input, { idempotencyKey: key });
            done({ href: "#/approvals/" + encodeURIComponent(result.id) });
          }}
        />
      </Suspense>
    );
  }
  if ((guided || native) && step === "meeting" && Calendar) {
    const request: ScheduleSurfaceProps["request"] = { kind: "create", title, meeting: true };
    const members = (project?.participants ?? [])
      .filter((row) => row.userId !== self)
      .map((row) => ({ id: row.userId, name: row.name || row.email || row.userId }));
    return (
      <Suspense fallback={loading}>
        <Calendar
          scope={project?.scheduleId ?? ""}
          request={request}
          people={members}
          date={createTimeService().today(zone)}
          writable
          itemIds={new Set()}
          eventIds={new Set()}
          calendarIds={new Set()}
          featured={new Set()}
          openItem={() => {}}
          onClose={close}
          onChanged={() => done({ href: "#/calendar" })}
        />
      </Suspense>
    );
  }

  const waiting = (step === "mail" && !mailboxes) || (step === "approval" && !templates);
  const unavailable =
    (step === "approval" && (!Approval || templates?.length === 0)) ||
    (step === "meeting" && !Calendar) ||
    (step === "mail" && mailboxes?.length === 0) ||
    (step === "chat" && !appById("chat")?.prepareChatDraft);
  const disabled =
    ((step === "sheet" || step === "slide") && !material) ||
    !!waiting ||
    !!unavailable ||
    !title.trim() ||
    !body.trim() ||
    (step === "chat" && !people.length) ||
    (step === "update" && (!file || body.length > 8000)) ||
    (step === "mail" && (!mailbox || !/^[^@,;\s]+@[^@,;\s]+$/.test(address.trim()))) ||
    (step === "flow" && !cron.trim());
  const label = t(`copilot.next.${step}`);
  return (
    <Dialog
      open
      onOpenChange={(next) => {
        if (!next && !busy) close();
      }}
      title={label}
      closeLabel={t("copilot.close")}
      className="cp-next"
      actions={
        <>
          <Button disabled={busy} onClick={close}>
            {t("workspace.cancel")}
          </Button>
          <Button
            variant={inPlace && step === "mail" ? "text" : "filled"}
            {...actions.click("save", () => confirm(), disabled)}
          >
            {t(`copilot.next.confirm.${step}`)}
          </Button>
          {inPlace && step === "mail" && (
            <Button variant="filled" {...actions.click("send", () => confirm(true), disabled)}>
              {t("copilot.reminder.send")}
            </Button>
          )}
        </>
      }
    >
      <div className="cp-next-fields">
        {progress && <strong className="cp-plan-note">{progress}</strong>}
        <p>
          <UserText>{focus}</UserText>
        </p>
        {prior && (
          <p className="cp-plan-note">
            {translateParts("copilot.next.basedOn", {
              name: (
                <a
                  key="file"
                  href={`#/file/${encodeURIComponent(prior.file)}`}
                  target="_blank"
                  rel="noopener noreferrer"
                >
                  <UserText>{prior.name}</UserText>
                </a>
              ),
            })}
          </p>
        )}
        {step === "update" && (
          <Select
            label={t("copilot.next.file")}
            value={file}
            disabled={busy}
            onChange={(event) => selectFile(event.target.value)}
          >
            <option value="">{t("copilot.next.selectFile")}</option>
            {linkedFiles(project).map((row) => (
              <option key={row.id} value={row.resource.id}>
                {row.title ?? row.resource.id}
              </option>
            ))}
          </Select>
        )}
        {step !== "chat" && step !== "update" && (
          <TextField
            label={t("copilot.next.subject")}
            value={title}
            disabled={busy}
            onChange={(event) => setTitle(event.target.value)}
          />
        )}
        {contact && (!inPlace || step !== "mail") && (
          <>
            {owner && (
              <p>
                {translateParts("copilot.next.owner", {
                  name: <PersonChip key={owner.id} id={owner.id} name={owner.name} size={20} />,
                })}
              </p>
            )}
            {step === "chat" &&
              people.map((row) => (
                <div key={row.id} className="cp-card-actions">
                  <PersonChip id={row.id} />
                  <Button
                    size="sm"
                    disabled={busy}
                    onClick={() => setPeople(people.filter((item) => item.id !== row.id))}
                  >
                    {t("copilot.next.remove", { name: row.name })}
                  </Button>
                </div>
              ))}
            <PeoplePicker
              kinds={["person"]}
              label={t("copilot.next.people")}
              placeholder={t("copilot.next.people")}
              exclude={[self, ...(step === "chat" ? people.map((row) => row.id) : [])]}
              disabled={busy}
              onPick={(row) =>
                step === "chat" ? setPeople([...people, { id: row.id, name: row.name }]) : setAddress(row.email ?? "")
              }
            />
          </>
        )}
        {step === "mail" && (
          <>
            <Select
              label={t("copilot.next.from")}
              disabled={busy}
              value={mailbox}
              onChange={(event) => setMailbox(event.target.value)}
            >
              <option value="">{t("copilot.next.account")}</option>
              {mailboxes?.map((box) => (
                <option key={box.address} value={box.address}>
                  {box.address}
                </option>
              ))}
            </Select>
            <TextField
              label={t("copilot.next.to")}
              type="email"
              disabled={busy}
              value={address}
              onChange={(event) => setAddress(event.target.value)}
            />
          </>
        )}
        {step === "flow" && (
          <>
            <Select
              label={t("copilot.scheduled.recurrence")}
              disabled={busy}
              value={frequency}
              onChange={(event) => setFrequency(event.target.value as typeof frequency)}
            >
              <option value="weekdays">{t("copilot.scheduled.preset.weekdays")}</option>
              <option value="daily">{t("copilot.scheduled.preset.daily")}</option>
              <option value="custom">{t("copilot.scheduled.preset.custom")}</option>
            </Select>
            {frequency === "custom" ? (
              <TextField
                label={t("copilot.next.cron", { zone })}
                value={custom}
                disabled={busy}
                onChange={(event) => setCustom(event.target.value)}
              />
            ) : (
              <TextField
                label={t("copilot.next.time", { zone })}
                type="time"
                value={time}
                disabled={busy}
                onChange={(event) => setTime(event.target.value)}
              />
            )}
          </>
        )}
        {material ? (
          <Preview draft={material} />
        ) : (
          step !== "meeting" &&
          step !== "approval" && (
            <TextArea
              label={t("copilot.next.preview")}
              rows={step === "report" || (inPlace && step === "mail") ? 10 : 6}
              value={body}
              disabled={busy}
              onChange={(event) => setBody(event.target.value)}
            />
          )
        )}
        <p className="cp-plan-note">
          {inPlace && step === "mail" ? t("copilot.reminder.mailHint") : t(`copilot.next.hint.${step}`)}
        </p>
        {waiting && !error && loading}
        {unavailable && (
          <p>
            <output>
              {step === "mail" ? t("copilot.next.needsMailbox") : t("copilot.next.unavailable", { action: label })}
            </output>
          </p>
        )}
        {error && <p role="alert">{error}</p>}
      </div>
    </Dialog>
  );
}
