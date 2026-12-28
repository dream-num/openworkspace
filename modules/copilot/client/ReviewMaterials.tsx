import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { displayFormats } from "@open-workspace/client-core/localization";
import { UserText } from "@open-workspace/client-core/text";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Dialog } from "@open-workspace/client-core/ui/Dialog";
import { ChevronRight } from "@open-workspace/client-core/ui/icons";
import type { AgentConversation, AgentNotice, ProjectSlot } from "@open-workspace/copilot-contracts";
import { minutesDocumentCommand } from "@open-workspace/core/call-artifacts";
import { useState } from "react";
import { AttachmentIcon } from "./AttachmentCards";
import { capability, useOffered } from "./availability";
import { OutputFile } from "./OutputFile";
import { reviewMaterials } from "./review-materials";
import type { ReviewDraft } from "./review-materials";

type Projects = NonNullable<AgentNotice["projects"]>;
type Minutes = NonNullable<AgentNotice["minutes"]>;

export function suggestedTime(block: NonNullable<ProjectSlot["block"]>, showZone = true) {
  const formats = displayFormats();
  const start =
    formats?.localDateTime(block.start, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" }) ??
    block.start;
  const end = formats?.plainTime(block.end.slice(11)) ?? block.end.slice(11, 16);
  return showZone ? `${start} – ${end} (${block.timeZone})` : `${start} – ${end}`;
}

const date = (value: string) =>
  displayFormats()?.plainDate(value, { year: "numeric", month: "short", day: "numeric" }) ?? value;

export function orderedProjects(projects: Projects, agenda: ProjectSlot[]) {
  const byId = new Map(projects.map((project) => [project.id, project]));
  const order = new Set([...agenda.map((row) => row.projectId), ...byId.keys()]);
  return [...order].flatMap((id) => byId.get(id) ?? []);
}

function Material({
  draft,
  create,
  file,
}: {
  draft?: ReviewDraft;
  create?: (key: string) => Promise<string | undefined>;
  file?: string;
}) {
  const t = useT();
  const [key] = useState(() => crypto.randomUUID());
  const [open, setOpen] = useState(false);
  const [discarded, discard] = useState(false);
  const [saved, setSaved] = useState<string>();
  const [state, setState] = useState<"idle" | "saving" | "changed" | "failed">("idle");
  const id = file ?? saved;
  if (id) return <OutputFile id={id} />;
  async function save() {
    if (!create || state === "saving") return;
    setState("saving");
    try {
      const result = await create(key);
      setSaved(result);
      setState(result ? "idle" : "changed");
    } catch {
      setState("failed");
    }
  }
  const action = create && (
    <Button variant="tonal" disabled={state === "saving"} onClick={() => void save()}>
      {t(state === "saving" ? "copilot.material.saving" : "copilot.material.save")}
    </Button>
  );
  const error =
    state === "changed" || state === "failed" ? (
      <p role="alert">{t(state === "changed" ? "copilot.material.changed" : "copilot.material.failed")}</p>
    ) : null;
  if (!draft)
    return (
      <>
        {action}
        {error}
      </>
    );
  if (discarded)
    return (
      <div>
        <span>
          <output>{t("copilot.next.discarded")}</output>
        </span>
        <Button onClick={() => discard(false)}>
          {t("copilot.next.restore")} · {draft.name}
        </Button>
      </div>
    );
  const count =
    draft.kind === "sheet"
      ? t("copilot.material.rows", { count: draft.rows.length - 1 })
      : t("copilot.material.slides", { count: draft.slides.length });
  return (
    <>
      <Button className="cp-material-open" variant="outlined" aria-haspopup="dialog" onClick={() => setOpen(true)}>
        <span className="cp-output-heading">
          <AttachmentIcon file={draft} size={24} />
          <span className="cp-output-title">
            <strong>{draft.name}</strong>
            <small>{count}</small>
          </span>
          <ChevronRight size={18} aria-hidden />
        </span>
      </Button>
      {error && !open && error}
      <Dialog
        className="cp-material-dialog"
        open={open}
        onOpenChange={setOpen}
        closeLabel={t("copilot.close")}
        title={draft.name}
        actions={
          <>
            <Button
              disabled={state === "saving"}
              onClick={() => {
                setOpen(false);
                discard(true);
              }}
            >
              {t("copilot.next.discard")}
            </Button>
            {action}
          </>
        }
      >
        {open && <Preview draft={draft} />}
        {error}
      </Dialog>
    </>
  );
}

export function Preview({ draft }: { draft: ReviewDraft }) {
  const t = useT();
  if (draft.kind === "sheet")
    return (
      <div className="cp-text">
        {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- The overflow area must be reachable for keyboard scrolling. */}
        <div className="cp-answer-table" tabIndex={0}>
          <table>
            <thead>
              <tr>
                {draft.rows[0].map((header, i) => (
                  <th key={i} scope="col">
                    {header}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {draft.rows.slice(1).map((row, i) => (
                <tr key={i}>
                  {row.map((cell, column) => (
                    <td key={column}>
                      {column === row.length - 1 ? (
                        <a href={cell}>
                          <UserText>{row[0]}</UserText>
                        </a>
                      ) : (
                        <UserText>{cell}</UserText>
                      )}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
    );
  return (
    <div className="cp-material-slides">
      {draft.slides.map((slide, index) => (
        <article className="cp-slide-preview" key={index}>
          <h3>
            <small>
              {index + 1} / {draft.slides.length}
            </small>
            <UserText>{slide.title}</UserText>
          </h3>
          <ul>
            {slide.body.split("\n").map((line, i) => (
              <li key={i}>
                <UserText>{line}</UserText>
              </li>
            ))}
          </ul>
          <details className="cp-plan-note">
            <summary>{t("copilot.slideDraft.notes")}</summary>
            <UserText>{slide.notes}</UserText>
          </details>
        </article>
      ))}
    </div>
  );
}

export function ReviewMaterials({
  projects,
  agenda,
  refresh,
}: {
  projects: Projects;
  agenda: ProjectSlot[];
  refresh(): Promise<void>;
}) {
  const t = useT();
  const office = useOffered(capability("office.document.create"));
  const drafts = reviewMaterials(projects, agenda, t, suggestedTime, date);
  if (!drafts.length) return null;
  async function save(draft: ReviewDraft, key: string) {
    const view = await callCapability<AgentConversation>("copilot.agent.conversation.get");
    const slots = view.notices.flatMap((n) => n.agenda ?? []);
    const selected = orderedProjects(
      view.notices.flatMap((n) => n.projects ?? []),
      slots,
    );
    const current = reviewMaterials(selected, slots, t, suggestedTime, date).find((row) => row.kind === draft.kind);
    if (!current || JSON.stringify(current) !== JSON.stringify(draft)) {
      await refresh();
      return;
    }
    const made = await callCapability<{ id: string }>("office.document.create", current, { idempotencyKey: key });
    return made.id;
  }
  return (
    <div className="cp-materials">
      <strong>{t("copilot.material.prepared")}</strong>
      <div className="cp-material-files">
        {drafts.map((draft) => (
          <Material
            key={JSON.stringify(draft)}
            draft={draft}
            create={office === true ? (key) => save(draft, key) : undefined}
          />
        ))}
      </div>
    </div>
  );
}

export function MinutesReview({ minutes }: { minutes: Minutes }) {
  const t = useT();
  const section = (label: string, points?: string[]) =>
    !!points?.length && (
      <section>
        <p className="cp-recap-heading">{label}</p>
        <ul>
          {points.map((point, index) => (
            <li key={index}>
              <UserText>{point}</UserText>
            </li>
          ))}
        </ul>
      </section>
    );
  const request = minutes.create;
  return (
    <div className="cp-materials cp-meeting-recap">
      {section(t("copilot.material.topics"), minutes.topics)}
      {section(t("copilot.private.recapDecisions"), minutes.points)}
      {section(t("copilot.material.disagreements"), minutes.disagreements)}
      {section(t("copilot.private.recapQuestions"), minutes.questions)}
      {section(t("copilot.material.proposed"), minutes.proposed)}
      {section(t("copilot.material.unassigned"), minutes.unassigned)}
      {!!minutes.todos?.length && (
        <section>
          <strong>{t("copilot.private.recapActions")}</strong>
          <ul>
            {minutes.todos.map((todo) => (
              <li key={todo.id}>
                <a href={"#/calendar/tasks/item/" + encodeURIComponent(todo.id)}>
                  <UserText>{todo.title}</UserText>
                </a>
                {todo.pending && <small> · {t("copilot.material.pending")}</small>}
                {todo.due && <small> · {date(todo.due)}</small>}
              </li>
            ))}
          </ul>
        </section>
      )}
      <Material
        key={request?.expectedRevision}
        file={minutes.file}
        create={
          request
            ? async (key) =>
                (await callCapability<{ file: string }>(minutesDocumentCommand.id, request, { idempotencyKey: key }))
                  .file
            : undefined
        }
      />
      <a href={"#/file/" + encodeURIComponent(minutes.recording)}>{t("copilot.private.meetingRecord")}</a>
    </div>
  );
}
