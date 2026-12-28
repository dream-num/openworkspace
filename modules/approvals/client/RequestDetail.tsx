import { AgentEntryMark } from "@open-workspace/client-core/AgentEntryMark";
import { CapabilityRefusal } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayDate } from "@open-workspace/client-core/model";
import { PeoplePicker } from "@open-workspace/client-core/people/PeoplePicker";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { ConfirmAction, errorText } from "@open-workspace/client-core/shell";
import {
  Bell,
  Check,
  ChevronDown,
  ChevronLeft,
  MessageSquare,
  RotateCcw,
  Send,
  UserPlus,
  X,
} from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { usePendingAction } from "@open-workspace/client-core/ui/usePendingAction";
import { hasExplicitAiDisclosureText } from "@open-workspace/core/ai-disclosure";
import type { ApprovalCover, ApprovalAttachment, ApprovalRequestDetail } from "@open-workspace/core/approvals";
import { useEffect, useRef, useState } from "react";
import { approvalsApi } from "./api";
import type { ApprovalSummaryResult } from "./api";
import ApprovalMaterials from "./ApprovalMaterials";
import { LeaveCover } from "./CoverFields";
import { FormFieldsInput } from "./FormFieldsInput";
import NextApproval from "./NextApproval";
import { requestAmount, RequestFields } from "./RequestFields";
import { StageProgress } from "./StageProgress";
import { useApprovalRevision } from "./useApprovalRevision";

interface RequestDetailProps {
  id: string;
  onBack: () => void;
  onChanged: () => void;
}

function formatTime(ts: number, locale: string) {
  return displayDate(ts, locale, { dateStyle: "medium", timeStyle: "short" });
}

function OnBehalfOf({ userId, name, template }: { userId?: string; name: string; template: string }) {
  const [before, after = ""] = template.split("\u0000");
  if (!userId)
    return (
      <>
        {before}
        {name}
        {after}
      </>
    );
  return (
    <>
      {before}
      <PersonChip id={userId} name={name} size={18} />
      {after}
    </>
  );
}

export function RequestDetail({ id, onBack, onChanged }: RequestDetailProps) {
  const t = useT();
  const locale = useLocale();
  const [detail, setDetail] = useState<ApprovalRequestDetail | null>(null);
  const [loading, setLoading] = useState(true);
  const summaryAction = usePendingAction();
  const [editing, setEditing] = useState(false);
  const busy = editing || !!summaryAction.pending;
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

  const feedback = useRef<HTMLParagraphElement>(null);
  useEffect(() => {
    if (error || notice) feedback.current?.scrollIntoView({ block: "nearest" });
  }, [error, notice]);
  const chain = useRef<HTMLElement>(null);
  const [showChain, setShowChain] = useState(false);
  const [moreActions, setMoreActions] = useState(false);
  const [confirm, setConfirm] = useState<"approved" | "declined">();
  const [decided, setDecided] = useState(false);
  const [decisionComment, setDecisionComment] = useState("");
  const [returnOpen, setReturnOpen] = useState(false);
  const [returnComment, setReturnComment] = useState("");
  const [resubmitOpen, setResubmitOpen] = useState(false);
  const [resubmitTitle, setResubmitTitle] = useState("");
  const [resubmitValues, setResubmitValues] = useState<Record<string, unknown>>({});
  const [files, setFiles] = useState<ApprovalAttachment[]>([]);
  const [relatedRequestIds, setRelatedRequestIds] = useState<string[]>([]);
  const [resubmitNote, setResubmitNote] = useState("");
  const [addApproverOpen, setAddApproverOpen] = useState(false);
  const [addApproverPick, setAddApproverPick] = useState<{ id: string; name: string } | null>(null);
  const [addApproverPos, setAddApproverPos] = useState<"current_step" | "after_current">("after_current");
  const [addApproverLabel, setAddApproverLabel] = useState("");
  const [commentText, setCommentText] = useState("");
  const [cover, setCover] = useState<ApprovalCover>();
  const [summary, setSummary] = useState<ApprovalSummaryResult | null>(null);

  async function load() {
    setLoading(true);
    setError("");
    try {
      const next = await approvalsApi.getRequest(id);
      setDetail(next);
      setCover(next.leaveCover);
      setResubmitTitle(next.title);
      setResubmitValues(next.formValues);
      setFiles(next.attachments);
      setRelatedRequestIds(next.relatedRequestIds ?? []);
    } catch (cause) {
      setError(errorText(cause));
      setDetail(null);
    } finally {
      setLoading(false);
    }
  }

  useEffect(
    () =>
      scheduleLoad(() => {
        setSummary(null);
        setReturnOpen(false);
        setResubmitOpen(false);
        setAddApproverOpen(false);
        setShowChain(false);
        void load();
      }),
    [id],
  );

  // Keep an open confirmation bound to the step the reviewer saw. Resubscribing
  // after editing also catches changes made while the form was open.
  const watching =
    (detail?.status === "pending" || detail?.status === "returned") &&
    !busy &&
    !confirm &&
    !returnOpen &&
    !resubmitOpen &&
    !addApproverOpen;
  const revision = useApprovalRevision(watching, id);
  const checked = useRef(0);
  useEffect(() => {
    if (!watching || !detail) return;
    let stopped = false;
    let fetching = false;
    async function update() {
      if (fetching || document.hidden) return;
      fetching = true;
      try {
        const next = await approvalsApi.getRequest(id);
        if (stopped) return;
        if (
          next.status !== detail?.status ||
          next.updatedAt !== detail?.updatedAt ||
          next.canDecide !== detail?.canDecide ||
          JSON.stringify(next.steps) !== JSON.stringify(detail?.steps)
        ) {
          setDetail(next);
          setSummary(null);
          setNotice("");
          if (next.canDecide) setDecided(false);
          if (next.canResubmit) {
            setResubmitValues(next.formValues);
            setResubmitTitle(next.title);
            setCover(next.leaveCover);
            setFiles(next.attachments);
            setRelatedRequestIds(next.relatedRequestIds ?? []);
          }
        }
      } catch (cause) {
        if (
          !stopped &&
          cause instanceof CapabilityRefusal &&
          (cause.code === "not_found" || cause.code === "forbidden")
        ) {
          setDetail(null);
          setError(errorText(cause));
        }
      } finally {
        fetching = false;
      }
    }
    if (revision !== checked.current) {
      checked.current = revision;
      void update();
    }
    const timer = detail.status === "pending" && !detail.canDecide ? window.setInterval(update, 15000) : undefined;
    window.addEventListener("focus", update);
    document.addEventListener("visibilitychange", update);
    return () => {
      stopped = true;
      window.clearInterval(timer);
      window.removeEventListener("focus", update);
      document.removeEventListener("visibilitychange", update);
    };
  }, [id, detail, watching, revision]);

  const activeStep = detail?.steps.find((step) => step.status === "active");

  async function decisionFailed(cause: unknown) {
    if (cause instanceof CapabilityRefusal && (cause.code === "conflict" || cause.code === "forbidden")) {
      setSummary(null);
      setReturnOpen(false);
      setAddApproverOpen(false);
      setAddApproverPick(null);
      setDecisionComment("");
      setReturnComment("");
      await load();
      onChanged();
      setError(t("approvals.notice.changed"));
    } else {
      setError(errorText(cause));
    }
  }

  async function decide(decision: "approved" | "declined") {
    if (!detail || !activeStep) return;
    setEditing(true);
    setError("");
    setNotice("");
    try {
      const updated = await approvalsApi.decideRequest({
        id: detail.id,
        stepId: activeStep.id,
        decision,
        ...(decisionComment.trim() ? { comment: decisionComment.trim() } : {}),
      });
      setDetail(updated);
      setSummary(null);
      setDecisionComment("");
      setDecided(true);
      setNotice(decision === "approved" ? t("approvals.notice.approved") : t("approvals.notice.declined"));
      onChanged();
    } catch (cause) {
      await decisionFailed(cause);
    } finally {
      setEditing(false);
    }
  }

  async function submitReturn() {
    if (!detail || !activeStep || !returnComment.trim()) return;
    setEditing(true);
    setError("");
    setNotice("");
    try {
      const updated = await approvalsApi.returnRequest({
        id: detail.id,
        stepId: activeStep.id,
        comment: returnComment.trim(),
      });
      setDetail(updated);
      setSummary(null);
      setReturnComment("");
      setReturnOpen(false);
      setDecided(true);
      setNotice(t("approvals.notice.returned"));
      onChanged();
    } catch (cause) {
      await decisionFailed(cause);
    } finally {
      setEditing(false);
    }
  }

  async function submitResubmit() {
    if (!detail) return;
    setEditing(true);
    setError("");
    setNotice("");
    try {
      const updated = await approvalsApi.resubmitRequest({
        id: detail.id,
        title: resubmitTitle.trim() || detail.title,
        formValues: resubmitValues,
        leaveCover: cover,
        attachments: files.map((file) => (file.versionNumber ? file : { fileId: file.fileId })),
        relatedRequestIds,
        ...(resubmitNote.trim() ? { note: resubmitNote.trim() } : {}),
      });
      setDetail(updated);
      setSummary(null);
      setResubmitOpen(false);
      setResubmitNote("");
      setNotice(t("approvals.notice.resubmitted"));
      onChanged();
    } catch (cause) {
      setError(errorText(cause));
    } finally {
      setEditing(false);
    }
  }

  async function withdraw() {
    if (!detail) return;
    setEditing(true);
    setError("");
    setNotice("");
    try {
      const updated = await approvalsApi.withdrawRequest({ id: detail.id });
      setDetail(updated);
      setSummary(null);
      setNotice(t("approvals.notice.withdrawn"));
      onChanged();
    } catch (cause) {
      setError(errorText(cause));
    } finally {
      setEditing(false);
    }
  }

  async function submitAddApprover() {
    if (!detail || !addApproverPick) return;
    setEditing(true);
    setError("");
    setNotice("");
    try {
      const updated = await approvalsApi.addApprover({
        id: detail.id,
        userId: addApproverPick.id,
        position: activeStep?.requiresAuthority ? "after_current" : addApproverPos,
        ...(addApproverLabel.trim() ? { label: addApproverLabel.trim() } : {}),
      });
      setDetail(updated);
      setSummary(null);
      setAddApproverPick(null);
      setAddApproverLabel("");
      setAddApproverOpen(false);
      setNotice(t("approvals.notice.approverAdded"));
      onChanged();
    } catch (cause) {
      setError(errorText(cause));
    } finally {
      setEditing(false);
    }
  }

  async function postComment() {
    if (!detail || !commentText.trim()) return;
    setEditing(true);
    setError("");
    try {
      const created = await approvalsApi.commentRequest({ id: detail.id, body: commentText.trim() });
      setDetail({ ...detail, comments: [...detail.comments, created] });
      setCommentText("");
    } catch (cause) {
      setError(errorText(cause));
    } finally {
      setEditing(false);
    }
  }

  async function runSummarize() {
    if (!detail) return;
    setError("");
    try {
      const res = await approvalsApi.summarizeRequest({ id: detail.id, draftComment: true });
      setSummary(res);
    } catch (cause) {
      setError(errorText(cause));
    }
  }

  async function sendReminder() {
    if (!detail) return;
    setEditing(true);
    setError("");
    setNotice("");
    try {
      const res = await approvalsApi.remindRequest({ id: detail.id });
      setNotice(t("approvals.notice.reminded", { count: res.remindedUserIds.length }));
      await load();
    } catch (cause) {
      setError(errorText(cause));
    } finally {
      setEditing(false);
    }
  }

  if (loading) return <LoadingBar label={t("approvals.loading")} />;
  if (!detail) {
    return (
      <div>
        <button type="button" className="ap-btn-inline" onClick={onBack}>
          <ChevronLeft size={16} />
          {t("approvals.action.back")}
        </button>
        {error && (
          <p ref={feedback} role="alert" className="ap-error">
            {error}
          </p>
        )}
      </div>
    );
  }

  const amount = requestAmount(detail);
  const lastReturned = detail.steps.reduce((order, s) => (s.status === "returned" ? s.stepOrder : order), -1);
  const currentStages = detail.steps.filter((s) => s.stepOrder > lastReturned && s.status !== "skipped");
  const stageNumber = currentStages.findIndex((s) => s.status === "active") + 1;
  const [requesterBefore, requesterAfter = ""] = t("approvals.detail.requester", { name: "\u0000" }).split("\u0000");
  const onBehalfTemplate = t("approvals.onBehalfOf", { name: "\u0000" });

  return (
    <div className="ap-form" style={{ gap: 16 }}>
      <div className="ap-panel-head" style={{ marginBottom: 4 }}>
        <div className="ap-row">
          <button type="button" className="ap-btn-inline" onClick={onBack}>
            <ChevronLeft size={16} />
            {t("approvals.action.back")}
          </button>
          <h1>{detail.title}</h1>
        </div>
        <div className="ap-chip-row">
          <span className={`ap-pill ap-pill-status-${detail.status}`}>{t(`approvals.status.${detail.status}`)}</span>
          {detail.templateVersion && (
            <span className="ap-pill">{t("approvals.versionBadge", { version: detail.templateVersion })}</span>
          )}
          {detail.resubmissionCount > 0 && (
            <span className="ap-pill">
              {t("approvals.detail.resubmittedCount", { count: detail.resubmissionCount })}
            </span>
          )}
        </div>
      </div>

      <div className="ap-card-meta">
        <span className="ap-btn-inline">
          {requesterBefore}
          <PersonChip id={detail.requesterId} name={detail.requesterName} size={22} />
          {requesterAfter}
        </span>
        <span>
          {t("approvals.categoryLabel", { name: detail.classification?.name ?? t("approvals.unclassified") })}
        </span>
        {detail.templateName && <span>{t("approvals.detail.template", { name: detail.templateName })}</span>}
        <span>{formatTime(detail.createdAt, locale)}</span>
      </div>
      <div className="ap-mobile-tabs">
        <button type="button" aria-pressed={!showChain} onClick={() => setShowChain(false)}>
          {t("approvals.detail.formHeading")}
        </button>
        <button
          type="button"
          aria-pressed={showChain}
          onClick={() => {
            setMoreActions(false);
            setShowChain(true);
            requestAnimationFrame(() => chain.current?.focus({ preventScroll: true }));
          }}
        >
          {t("approvals.detail.chainHeading")}
        </button>
      </div>

      {error && (
        <p ref={feedback} role="alert" className="ap-error">
          {error}
        </p>
      )}
      {notice && (
        <p ref={feedback} className="ap-notice">
          <output>{notice}</output>
        </p>
      )}

      {decided && <NextApproval excludeId={detail.id} />}
      {confirm && (
        <ConfirmAction
          title={t(confirm === "approved" ? "approvals.decision.approveTitle" : "approvals.decision.declineTitle")}
          action={t(confirm === "approved" ? "approvals.decision.confirmApprove" : "approvals.decision.confirmDecline")}
          onClose={() => setConfirm(undefined)}
          onConfirm={() => {
            setConfirm(undefined);
            void decide(confirm);
          }}
        >
          <p>
            <strong>{detail.title}</strong>
            {amount && " · " + amount}
          </p>
          {detail.resubmissionCount > 0 && (
            <p>{t("approvals.detail.resubmittedCount", { count: detail.resubmissionCount })}</p>
          )}
          <p>
            {t("approvals.detail.requester", { name: detail.requesterName })} · {formatTime(detail.createdAt, locale)}
          </p>
          {confirm === "declined" && detail.canReturn && <p>{t("approvals.decision.final")}</p>}
          <label className="ap-field">
            <span>{t("approvals.detail.decisionComment")}</span>
            <textarea
              value={decisionComment}
              placeholder={t("approvals.detail.decisionCommentPlaceholder")}
              onChange={(event) => setDecisionComment(event.target.value)}
            />
          </label>
        </ConfirmAction>
      )}
      <div className="ap-detail-grid" data-chain={showChain}>
        <div className="ap-form" style={{ gap: 16 }}>
          {/* Secretary Summary Panel */}
          {summary && (
            <section className="ap-secretary">
              <div className="ap-row" style={{ justifyContent: "space-between" }}>
                <h3 className="ap-btn-inline" style={{ margin: 0 }}>
                  <AgentEntryMark size={16} />
                  {t("approvals.secretary.title")}
                  <span className="ap-pill" data-testid="approvals-ai-badge">
                    {t("approvals.aiDisclosure.badge")}
                  </span>
                </h3>
                <button type="button" aria-label={t("approvals.action.close")} onClick={() => setSummary(null)}>
                  <X size={14} />
                </button>
              </div>
              <p style={{ margin: 0 }}>{summary.summary}</p>
              {summary.risks.length > 0 && (
                <div>
                  <strong>{t("approvals.secretary.risks")}</strong>
                  <ul>
                    {summary.risks.map((item, i) => (
                      <li key={i}>{item}</li>
                    ))}
                  </ul>
                </div>
              )}
              {summary.policyChecks.length > 0 && (
                <div>
                  <strong>{t("approvals.secretary.checks")}</strong>
                  <ul>
                    {summary.policyChecks.map((item, i) => (
                      <li key={i}>{item}</li>
                    ))}
                  </ul>
                </div>
              )}
              {summary.suggestedComment && (
                <div className="ap-row">
                  <small className="ap-muted">{summary.suggestedComment}</small>
                  {detail.canDecide && (
                    <button
                      type="button"
                      className="ap-secondary"
                      onClick={() => setDecisionComment(summary.suggestedComment ?? "")}
                    >
                      {t("approvals.secretary.useComment")}
                    </button>
                  )}
                </div>
              )}
              <small className="ap-muted">{summary.decisionNotice}</small>
            </section>
          )}

          {/* Resubmit Editor */}
          {resubmitOpen && detail.canResubmit && detail.formSchema && (
            <section className="ap-section-box">
              <h3>{t("approvals.detail.resubmitHeading")}</h3>
              <label className="ap-field">
                <span>{t("approvals.new.customTitle")}</span>
                <input
                  type="text"
                  value={resubmitTitle}
                  onChange={(e) => setResubmitTitle(e.target.value)}
                  disabled={busy}
                />
              </label>
              <FormFieldsInput
                templateSlug={detail.templateSlug}
                schema={detail.formSchema}
                values={resubmitValues}
                onChange={setResubmitValues}
                disabled={busy}
              />
              {detail.formSchema.leaveDates && <LeaveCover value={cover} onChange={setCover} busy={busy} />}
              <ApprovalMaterials
                files={files}
                requestIds={relatedRequestIds}
                disabled={busy}
                excludeRequestId={detail.id}
                onChange={(attachments, ids) => {
                  setFiles(attachments);
                  setRelatedRequestIds(ids);
                }}
              />
              <label className="ap-field">
                <span>{t("approvals.detail.resubmitNote")}</span>
                <input
                  type="text"
                  value={resubmitNote}
                  placeholder={t("approvals.detail.resubmitNotePlaceholder")}
                  onChange={(e) => setResubmitNote(e.target.value)}
                  disabled={busy}
                />
              </label>
              <div className="ap-row">
                <button type="button" className="ap-primary" disabled={busy} onClick={submitResubmit}>
                  {t("approvals.action.resubmit")}
                </button>
                <button type="button" onClick={() => setResubmitOpen(false)}>
                  {t("approvals.action.cancel")}
                </button>
              </div>
            </section>
          )}

          {/* Submitted Form Values */}
          <section className="ap-section-box ap-submitted">
            <h3>{t("approvals.detail.formHeading")}</h3>
            {detail.leaveCover && (
              <div className="ap-row">
                <span>{t("approvals.cover.title")}</span>
                <PersonChip id={detail.leaveCover.delegateUserId} size={22} />
              </div>
            )}
            <RequestFields detail={detail} />
            <ApprovalMaterials files={detail.attachments} requestIds={detail.relatedRequestIds ?? []} />

            {detail.copyTo.length > 0 && (
              <div>
                <small className="ap-muted">{t("approvals.preview.copyToList")}</small>
                <div className="ap-chip-row" style={{ marginTop: 4 }}>
                  {detail.copyTo.map((person) => (
                    <span
                      key={person.userId}
                      className="ap-pill"
                      style={{ paddingBlock: 2, paddingInline: "3px 10px" }}
                    >
                      <PersonChip id={person.userId} name={person.name} size={20} />
                    </span>
                  ))}
                </div>
              </div>
            )}
          </section>

          <details className="ap-section-box ap-discussion">
            <summary>
              <MessageSquare size={16} />
              {t("approvals.detail.discussion")} ({detail.comments.length})
            </summary>
            <div className="ap-comments">
              {detail.comments.length === 0 && <p className="ap-muted">{t("approvals.detail.noComments")}</p>}
              {detail.comments.map((c) => (
                <div key={c.id} className="ap-comment">
                  <div className="ap-comment-head" style={{ alignItems: "center" }}>
                    <strong className="ap-btn-inline">
                      {c.kind !== "system" && c.authorId ? (
                        <PersonChip id={c.authorId} name={c.authorName} size={20} />
                      ) : (
                        c.authorName
                      )}
                      {hasExplicitAiDisclosureText(c.body) && (
                        <>
                          {" "}
                          <span className="ap-pill" data-testid="approvals-comment-ai-badge">
                            {t("approvals.aiDisclosure.badge")}
                          </span>
                        </>
                      )}
                    </strong>
                    <span>{formatTime(c.createdAt, locale)}</span>
                  </div>
                  <p>{c.body}</p>
                </div>
              ))}
            </div>
            {detail.canComment && (
              <div className="ap-row ap-comment-compose">
                <input
                  type="text"
                  value={commentText}
                  aria-label={t("approvals.detail.commentPlaceholder")}
                  placeholder={t("approvals.detail.commentPlaceholder")}
                  disabled={busy}
                  onChange={(e) => setCommentText(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && !e.nativeEvent.isComposing && commentText.trim()) void postComment();
                  }}
                />
                <button
                  type="button"
                  className="ap-primary ap-btn-inline"
                  disabled={busy || !commentText.trim()}
                  onClick={postComment}
                >
                  <Send size={16} />
                  {t("approvals.action.postComment")}
                </button>
              </div>
            )}
          </details>
        </div>

        {/* Right Column: Approval Chain History */}
        <aside ref={chain} className="ap-section-box" tabIndex={-1}>
          <h3>{t("approvals.detail.chainHeading")}</h3>
          {stageNumber > 0 && activeStep && (
            <StageProgress
              current={stageNumber}
              total={currentStages.length}
              approved={activeStep.decisions.filter((d) => d.decision === "approved").length}
              required={activeStep.mode === "all" ? activeStep.assignedUsers.length : 1}
            />
          )}
          <div className="ap-steps">
            {detail.steps.map((step) => (
              <div key={step.id} className={`ap-step ${step.status === "active" ? "ap-step-active" : ""}`}>
                <div className="ap-step-head">
                  <strong>
                    {step.stepOrder + 1}. {step.label}
                  </strong>
                  <span className={`ap-pill ap-pill-status-${step.status}`}>
                    {t(`approvals.stepStatus.${step.status}`)}
                  </span>
                </div>
                <div className="ap-chip-row">
                  {step.assignedUsers.length > 1 && (
                    <span className="ap-pill">
                      {step.mode === "all" ? t("approvals.mode.all") : t("approvals.mode.any_one")}
                    </span>
                  )}
                  {step.mode === "all" && step.assignedUsers.length > 1 && (
                    <span className="ap-muted">
                      {t("approvals.progress.votes", {
                        approved: step.decisions.filter((d) => d.decision === "approved").length,
                        required: step.assignedUsers.length,
                      })}
                    </span>
                  )}
                  {step.assignedUsers
                    .filter((u) => !step.decisions.some((d) => d.userId === u.userId))
                    .map((u) => (
                      <span
                        key={u.userId}
                        className={`ap-pill ${u.onBehalfOfName ? "ap-pill-delegate" : ""}`}
                        style={{ paddingBlock: 2, paddingInline: "3px 10px" }}
                      >
                        <PersonChip id={u.userId} name={u.name} size={20} />
                        {u.roleName ? ` (${u.roleName})` : ""}
                        {u.onBehalfOfName && (
                          <span className="ap-proxy">
                            <OnBehalfOf
                              userId={u.onBehalfOfUserId}
                              name={u.onBehalfOfName}
                              template={onBehalfTemplate}
                            />
                          </span>
                        )}
                      </span>
                    ))}
                </div>
                {step.dueAt && step.status === "active" && (
                  <small className="ap-muted">
                    {t("approvals.detail.dueAt", { date: formatTime(step.dueAt, locale) })}
                  </small>
                )}
                {step.decisions.map((d, idx) => (
                  <div key={idx} className="ap-comment">
                    <div className="ap-comment-head" style={{ alignItems: "center" }}>
                      <strong className="ap-btn-inline">
                        <PersonChip id={d.userId} name={d.userName ?? d.userId} size={20} />
                        {d.onBehalfOfName ? (
                          <>
                            {" ("}
                            <OnBehalfOf
                              userId={d.onBehalfOfUserId}
                              name={d.onBehalfOfName}
                              template={onBehalfTemplate}
                            />
                            {")"}
                          </>
                        ) : null}
                      </strong>
                      <span>{formatTime(d.decidedAt, locale)}</span>
                    </div>
                    <div className="ap-chip-row">
                      <span className={`ap-pill ap-pill-status-${d.decision}`}>
                        {t(`approvals.status.${d.decision}`)}
                      </span>
                      {d.decidedByAgent && (
                        <span className="ap-pill ap-pill-delegate" data-testid="approvals-agent-decision-badge">
                          {t("approvals.detail.decidedByAgent", { name: d.decidedByAgent.name })}
                        </span>
                      )}
                    </div>
                    {d.comment && <p>{d.comment}</p>}
                  </div>
                ))}
                {step.notes && step.notes.length > 0 && (
                  <details className="ap-muted">
                    <summary>{t("approvals.progress.notes")}</summary>
                    <p>{step.notes.join(" · ")}</p>
                  </details>
                )}
              </div>
            ))}
          </div>
        </aside>
      </div>
      {/* Action bar for approver / submitter */}
      {(detail.canDecide ||
        detail.canResubmit ||
        detail.canWithdraw ||
        detail.canAddApprover ||
        detail.status === "pending") && (
        <section className="ap-section-box ap-review-actions" data-pinned={detail.canDecide || undefined}>
          <div className="ap-row ap-decision-actions">
            {detail.canDecide && (
              <button
                type="button"
                className="ap-more-actions"
                aria-expanded={moreActions}
                onClick={() => setMoreActions((open) => !open)}
              >
                {t(moreActions ? "approvals.action.less" : "approvals.action.more")}
                <ChevronDown size={18} aria-hidden />
              </button>
            )}
            {detail.canResubmit && (
              <button
                type="button"
                className="ap-primary ap-btn-inline"
                disabled={busy}
                onClick={() => setResubmitOpen((v) => !v)}
              >
                <RotateCcw size={16} />
                {t("approvals.action.editResubmit")}
              </button>
            )}
            {detail.canDecide && (
              <>
                <button
                  type="button"
                  className="ap-decline ap-btn-inline"
                  disabled={busy}
                  onClick={() => setConfirm("declined")}
                >
                  <X size={16} />
                  {t("approvals.action.decline")}
                </button>
                <button
                  type="button"
                  className="ap-primary ap-btn-inline"
                  disabled={busy}
                  onClick={() => setConfirm("approved")}
                >
                  <Check size={16} />
                  {t("approvals.action.approve")}
                </button>
              </>
            )}
          </div>
          <div className="ap-row ap-extra-actions" data-expanded={!detail.canDecide || moreActions}>
            {detail.canReturn && (
              <button
                type="button"
                className="ap-secondary ap-btn-inline ap-return"
                disabled={busy}
                onClick={() => {
                  setReturnOpen(!returnOpen);
                  setMoreActions(false);
                }}
              >
                <RotateCcw size={16} />
                {t("approvals.action.return")}
              </button>
            )}
            {detail.canAddApprover && (
              <button
                type="button"
                className="ap-secondary ap-btn-inline"
                disabled={busy}
                onClick={() => setAddApproverOpen((v) => !v)}
              >
                <UserPlus size={16} />
                {t("approvals.action.addApprover")}
              </button>
            )}
            {detail.status === "pending" && (
              <button type="button" className="ap-secondary ap-btn-inline" disabled={busy} onClick={sendReminder}>
                <Bell size={16} />
                {t("approvals.action.remind")}
              </button>
            )}
            {detail.canWithdraw && (
              <button type="button" className="ap-secondary" disabled={busy} onClick={withdraw}>
                {t("approvals.action.withdraw")}
              </button>
            )}
            <button
              type="button"
              className="ap-secondary ap-btn-inline"
              {...summaryAction.click("summarize", runSummarize, editing)}
            >
              <AgentEntryMark size={16} />
              {t("approvals.action.summarize")}
            </button>
          </div>

          {returnOpen && (
            <div className="ap-section-box">
              <label className="ap-field">
                <span>{t("approvals.detail.returnFeedback")}</span>
                <textarea
                  value={returnComment}
                  placeholder={t("approvals.detail.returnPlaceholder")}
                  disabled={busy}
                  onChange={(e) => setReturnComment(e.target.value)}
                />
              </label>
              <div className="ap-row">
                <button
                  type="button"
                  className="ap-primary"
                  disabled={busy || !returnComment.trim()}
                  onClick={submitReturn}
                >
                  {t("approvals.action.confirmReturn")}
                </button>
                <button type="button" onClick={() => setReturnOpen(false)}>
                  {t("approvals.action.cancel")}
                </button>
              </div>
            </div>
          )}

          {addApproverOpen && (
            <div className="ap-section-box">
              <div className="ap-field">
                <span>{t("approvals.detail.pickApprover")}</span>
                <PeoplePicker
                  label={t("approvals.detail.pickApprover")}
                  placeholder={t("approvals.detail.pickApproverPlaceholder")}
                  kinds={["person"]}
                  onPick={(entry) => setAddApproverPick({ id: entry.id, name: entry.name })}
                />
                {addApproverPick && (
                  <span className="ap-pill" style={{ paddingBlock: 2, paddingInline: "3px 10px" }}>
                    <PersonChip id={addApproverPick.id} name={addApproverPick.name} size={20} />
                  </span>
                )}
              </div>
              <div className="ap-row">
                {activeStep?.requiresAuthority ? (
                  <span>{t("approvals.detail.positionAfter")}</span>
                ) : (
                  <label className="ap-field" style={{ flex: 1 }}>
                    <span>{t("approvals.detail.addPosition")}</span>
                    <SelectControl
                      value={addApproverPos}
                      onChange={(e) => setAddApproverPos(e.target.value as "current_step" | "after_current")}
                    >
                      <option value="after_current">{t("approvals.detail.positionAfter")}</option>
                      <option value="current_step">{t("approvals.detail.positionCurrent")}</option>
                    </SelectControl>
                  </label>
                )}
                <label className="ap-field" style={{ flex: 1 }}>
                  <span>{t("approvals.detail.stepLabel")}</span>
                  <input type="text" value={addApproverLabel} onChange={(e) => setAddApproverLabel(e.target.value)} />
                </label>
              </div>
              <div className="ap-row">
                <button
                  type="button"
                  className="ap-primary"
                  disabled={busy || !addApproverPick}
                  onClick={submitAddApprover}
                >
                  {t("approvals.action.addApprover")}
                </button>
                <button type="button" onClick={() => setAddApproverOpen(false)}>
                  {t("approvals.action.cancel")}
                </button>
              </div>
            </div>
          )}
        </section>
      )}
    </div>
  );
}
