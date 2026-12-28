import { appById } from "@open-workspace/client-core/apps";
import { callCapability, CapabilityRefusal } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayDate, isContainer } from "@open-workspace/client-core/model";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { ConfirmAction, errorText } from "@open-workspace/client-core/shell";
import { UserText } from "@open-workspace/client-core/text";
import { Button } from "@open-workspace/client-core/ui/Button";
import { FormattedText } from "@open-workspace/client-core/ui/FormattedText";
import { Check, CircleCheck, History, Lock, ShieldCheck, X } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { approvalReferences } from "@open-workspace/core/drive-approvals";
import type {
  DriveApprovalPolicy,
  FileApprovalStepView,
  FileApprovalView,
  FileVersionApprovalStamp,
  FileVersionEntry,
  FileVersionsAndApprovals,
} from "@open-workspace/core/drive-approvals";
import { Suspense, useCallback, useEffect, useMemo, useRef, useState } from "react";

function versionHref(fileId: string, version: FileVersionEntry) {
  const params = new URLSearchParams({
    viewSnapshot: "1",
    docVersion: String(version.versionNumber),
    revision: String(version.contentRevision),
  });
  const nativeRevision = version.note?.match(/\bcollab:(\d+)\b/)?.[1];
  if (nativeRevision) params.set("nativeRevision", nativeRevision);
  return `#/file/${encodeURIComponent(fileId)}?${params.toString()}`;
}

function InlinePerson({
  text,
  userId,
  name,
  size = 18,
}: {
  text: string;
  userId?: string;
  name?: string;
  size?: number;
}) {
  const [before, after = ""] = text.split("\u0000");
  return (
    <>
      {before}
      {userId ? <PersonChip id={userId} name={name} size={size} /> : name}
      {after}
    </>
  );
}

function StepApprovers({ step }: { step: FileApprovalStepView }) {
  const t = useT();
  const label =
    step.targetKind === "manager"
      ? t("drive.approvals.target.manager")
      : step.targetKind === "department_head"
        ? t("drive.approvals.target.departmentHead")
        : step.targetLabel;
  if (step.resolvedUsers?.length) {
    const showGroupLabel = step.targetKind !== "user" && Boolean(step.targetLabel);
    return (
      <>
        {showGroupLabel && (
          <span className="dr-approval-step-group">
            <UserText>{label}</UserText>
          </span>
        )}
        <span className="dr-approval-step-chips">
          {step.resolvedUsers.map((user) => (
            <PersonChip key={user.id} id={user.id} name={user.name} size={18} />
          ))}
        </span>
      </>
    );
  }
  if (step.targetKind !== "external" && step.resolvedUserIds?.length) {
    const showGroupLabel = step.targetKind !== "user" && Boolean(step.targetLabel);
    return (
      <>
        {showGroupLabel && (
          <span className="dr-approval-step-group">
            <UserText>{label}</UserText>
          </span>
        )}
        <span className="dr-approval-step-chips">
          {step.resolvedUserIds.map((uid) => (
            <PersonChip
              key={uid}
              id={uid}
              name={step.targetKind === "user" && step.resolvedUserIds.length === 1 ? step.targetLabel : undefined}
              size={18}
            />
          ))}
        </span>
      </>
    );
  }
  if (step.targetKind === "user" && step.targetId) {
    return <PersonChip id={step.targetId} name={step.targetLabel} size={18} />;
  }
  return <UserText>{step.targetLabel || step.targetId || ""}</UserText>;
}

export interface FileApprovalsPanelProps {
  onHistory?: (version: number) => void;
  onVersionConflict?: () => void;
  catalog?: WorkspaceFile[];
  previewFileId?: string;
  focusApprovalId?: string;
  onPreview?: (file: WorkspaceFile, files: WorkspaceFile[]) => void;
  onMaterials?: (materials: { ids: string[]; versions?: Record<string, number> }) => void;
  file: WorkspaceFile;
  canEdit: boolean;
  guest: boolean;
  policy?: DriveApprovalPolicy;
  refreshToken?: number;
  onRequestApproval: () => void;
  onChanged: () => void;
}

export function FileApprovalsPanel({
  file,
  catalog,
  focusApprovalId,
  previewFileId,
  onHistory,
  onMaterials,
  onPreview,
  onVersionConflict,
  canEdit,
  guest,
  policy,
  refreshToken,
  onRequestApproval,
  onChanged,
}: FileApprovalsPanelProps) {
  const t = useT();
  const locale = useLocale();
  const [data, setData] = useState<FileVersionsAndApprovals>();
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [status, setStatus] = useState("");
  const [unlockReason, setUnlockReason] = useState("");
  const [confirm, setConfirm] = useState<{ approval: FileApprovalView; decision: "approved" | "declined" }>();
  const [comments, setComments] = useState<Record<string, string>>({});
  const feedback = useRef<HTMLParagraphElement>(null);
  const seqRef = useRef(0);
  const mountedRef = useRef(true);

  useEffect(() => {
    if (error || status) feedback.current?.scrollIntoView({ block: "nearest" });
  }, [error, status]);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const refresh = useCallback(async () => {
    const seq = ++seqRef.current;
    if (isContainer(file.kind)) {
      setLoading(false);
      return;
    }
    try {
      const res = await callCapability<FileVersionsAndApprovals>("drive.file.versions", { id: file.id });
      if (!mountedRef.current || seq !== seqRef.current) return;
      setData(res);
    } catch (err) {
      if (!mountedRef.current || seq !== seqRef.current) return;
      setError(t(errorText(err)));
    } finally {
      if (mountedRef.current && seq === seqRef.current) setLoading(false);
    }
  }, [file.id, file.kind, t]);

  useEffect(
    () =>
      scheduleLoad(() => {
        void refresh();
      }),
    [refresh, refreshToken],
  );

  const NextApproval = appById("approvals")?.approvalNext;
  const [decidedId, setDecidedId] = useState("");
  const Materials = appById("approvals")?.approvalMaterials;
  const references = useMemo(() => {
    const result = new Map<string, ReturnType<typeof approvalReferences>>();
    for (const event of data?.history ?? []) {
      if (event.eventKind !== "requested" || !event.approvalId) continue;
      const refs = approvalReferences(event.detail);
      if (refs.attachmentIds.length || refs.relatedRequestIds.length) result.set(event.approvalId, refs);
    }
    return result;
  }, [data]);
  function materialsFor(id: string) {
    const refs = references.get(id);
    if (!Materials || !refs) return null;
    const approval = data?.approvals.find((item) => item.id === id);
    return (
      <Suspense fallback={null}>
        <Materials
          catalog={catalog}
          previewFileId={previewFileId}
          onPreview={
            onPreview &&
            ((item, files) => {
              if (approval)
                onMaterials?.({
                  ids: refs.attachmentIds,
                  versions: { ...refs.attachmentVersions, [file.id]: approval.versionNumber },
                });
              onPreview(item, files);
            })
          }
          files={refs.attachmentIds.map((fileId) => ({ fileId, versionNumber: refs.attachmentVersions[fileId] }))}
          requestIds={refs.relatedRequestIds}
        />
      </Suspense>
    );
  }

  const approvals = useMemo(() => {
    // Preserve server order within each group.
    const priority = (item: FileApprovalView) => {
      if (item.canDecide) return 0;
      return item.status === "pending" ? 1 : 2;
    };
    return (data?.approvals ?? [])
      .filter((item) => !focusApprovalId || item.id === focusApprovalId)
      .sort((a, b) => priority(a) - priority(b));
  }, [data, focusApprovalId]);
  useEffect(() => {
    if (!data || !onMaterials || (focusApprovalId && !approvals.length)) return;
    const current = approvals[0];
    const refs = current && references.get(current.id);
    onMaterials({
      ids: refs?.attachmentIds ?? [],
      versions: current ? { ...refs?.attachmentVersions, [file.id]: current.versionNumber } : undefined,
    });
  }, [approvals, data, references, onMaterials, file.id, focusApprovalId]);
  const snapshots = useMemo(() => new Map(data?.versions.map((version) => [version.id, version])), [data]);

  function versionAction(version: FileVersionEntry | undefined, label: string, history = false) {
    if (!version || file.protected) return label;
    const props = {
      className: history ? "dr-version-open-link" : undefined,
      title: t("drive.approvals.viewVersion"),
      "data-testid": history ? `drive-version-open-${version.versionNumber}` : undefined,
    };
    if (["doc", "sheet", "slide"].includes(file.kind)) {
      return (
        <a {...props} href={versionHref(file.id, version)} target="_blank" rel="noopener noreferrer">
          {label}
        </a>
      );
    }
    // Other file routes open the live resource. Only the embedded viewer can guarantee this revision.
    return onHistory ? (
      <Button {...props} size="sm" onClick={() => onHistory(version.versionNumber)}>
        {label}
      </Button>
    ) : (
      label
    );
  }

  if (isContainer(file.kind)) return null;

  const when = (time?: number) => (time ? displayDate(time, locale, { dateStyle: "medium", timeStyle: "short" }) : "—");
  const canRequest = !guest && policy?.requestAllowed !== false;
  const stampText = (stamp: FileVersionApprovalStamp) =>
    t("drive.approvals.stamp", {
      names: stamp.approverNames.join(", "),
      date: displayDate(stamp.approvedAt, locale, { dateStyle: "medium" }),
      version: stamp.versionNumber,
    });
  const stamps = new Map(
    data?.versions.flatMap((version) =>
      version.approvals.map((stamp) => [stamp.approvalId, stampText(stamp)] as const),
    ),
  );

  async function handleUnlock() {
    setBusy(true);
    setError("");
    setStatus("");
    try {
      await callCapability("drive.file.unlock", {
        id: file.id,
        ...(unlockReason.trim() ? { reason: unlockReason.trim() } : {}),
      });
      setUnlockReason("");
      setStatus(t("drive.approvals.unlockedNotice"));
      await refresh();
      onChanged();
    } catch (err) {
      setError(t(errorText(err)));
    } finally {
      setBusy(false);
    }
  }

  async function handleLock() {
    setBusy(true);
    setError("");
    setStatus("");
    try {
      await callCapability("drive.file.lock", { id: file.id });
      setStatus(t("drive.approvals.lockedNotice"));
      await refresh();
      onChanged();
    } catch (err) {
      setError(t(errorText(err)));
    } finally {
      setBusy(false);
    }
  }

  async function handleDecide(
    approvalId: string,
    decision: "approved" | "declined",
    stepId?: string,
    expectedVersion?: number,
  ) {
    setBusy(true);
    setError("");
    setStatus("");
    try {
      const comment = comments[approvalId]?.trim();
      await callCapability("drive.approval.decide", {
        id: approvalId,
        decision,
        ...(comment ? { comment } : {}),
        ...(stepId ? { stepId } : {}),
        ...(expectedVersion !== undefined ? { expectedVersion } : {}),
      });
      setComments((prev) => ({ ...prev, [approvalId]: "" }));
      setDecidedId(approvalId);
      setStatus(t(decision === "approved" ? "drive.approvals.approvedNotice" : "drive.approvals.declinedNotice"));
      await refresh();
      onChanged();
    } catch (err) {
      if (err instanceof CapabilityRefusal && err.code === "conflict") {
        setError(t("drive.approvals.changed"));
        onVersionConflict?.();
        await refresh();
      } else {
        setError(errorText(err));
      }
    } finally {
      setBusy(false);
    }
  }

  async function handleCancel(approvalId: string) {
    setBusy(true);
    setError("");
    setStatus("");
    try {
      await callCapability("drive.approval.cancel", { id: approvalId });
      setStatus(t("drive.approvals.cancelledNotice"));
      await refresh();
      onChanged();
    } catch (err) {
      setError(t(errorText(err)));
    } finally {
      setBusy(false);
    }
  }

  const lock = data?.lock;
  const lockLabel =
    lock?.lockReason === "approved"
      ? t("drive.approvals.lockReason.approved")
      : lock?.lockReason === "pending_approval"
        ? t("drive.approvals.lockReason.pending")
        : t("drive.approvals.lockReason.manual");

  const primary = approvals.find((approval) => approval.canDecide);
  function decisionBar(approval: FileApprovalView) {
    return (
      <div className="dr-approval-decide-bar">
        <strong>
          <UserText>{file.name}</UserText> ·{" "}
          {t("drive.approvals.versionTag", { version: String(approval.versionNumber) })}
        </strong>
        <input
          type="text"
          aria-label={t("drive.approvals.comment")}
          placeholder={t("drive.approvals.commentPlaceholder")}
          value={comments[approval.id] ?? ""}
          onChange={(e) => setComments((prev) => ({ ...prev, [approval.id]: e.target.value }))}
        />
        <div className="dr-approval-decide-buttons">
          <Button
            className="text-button"
            disabled={busy}
            onClick={() => setConfirm({ approval, decision: "declined" })}
          >
            <X size={14} />
            {t("drive.approvals.decline")}
          </Button>
          <Button
            variant="filled"
            className="primary"
            disabled={busy}
            onClick={() => setConfirm({ approval, decision: "approved" })}
          >
            <Check size={14} />
            {t("drive.approvals.approve")}
          </Button>
        </div>
      </div>
    );
  }

  return (
    <>
      <div className="dr-review-scroll">
        <section className="dr-approvals-panel" aria-label={t("drive.approvals.heading")}>
          <div className="dr-approvals-head">
            <h3>
              <ShieldCheck size={16} />
              {t("drive.approvals.heading")}
            </h3>
            <div className="dr-approvals-head-actions">
              {canEdit && !lock?.locked && !file.source && (
                <Button className="text-button" disabled={busy} onClick={() => void handleLock()}>
                  {t("drive.approvals.lockFile")}
                </Button>
              )}
              {canEdit && !guest && !file.source && (
                <Button
                  className="text-button"
                  disabled={busy || !canRequest}
                  title={!canRequest ? t("drive.approvals.requestDisabled") : undefined}
                  onClick={onRequestApproval}
                >
                  {t("drive.approvals.requestAction")}
                </Button>
              )}
            </div>
          </div>

          {error ? (
            <p ref={feedback} className="dr-labels-error" role="alert">
              {error}
            </p>
          ) : (
            status && (
              <p ref={feedback} className="dr-labels-status">
                <output>{status}</output>
              </p>
            )
          )}

          {status && decidedId && NextApproval && (
            <Suspense fallback={null}>
              <NextApproval excludeId={decidedId} />
            </Suspense>
          )}
          {loading && <LoadingBar label={t("drive.approvals.loading")} />}

          {lock?.locked && (
            // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- The lock banner combines owner details and approval actions. Output only permits phrasing content.
            <div className="dr-approval-lock-banner" role="status">
              <div className="dr-approval-lock-info">
                <Lock size={16} />
                <div>
                  <strong>{lockLabel}</strong>
                  {(lock.lockedBy || lock.lockedByName) && (
                    <p className="dr-approval-person-line">
                      <InlinePerson
                        text={t("drive.approvals.lockedByAt", { who: "\u0000", when: when(lock.lockedAt) })}
                        userId={lock.lockedBy}
                        name={lock.lockedByName}
                        size={18}
                      />
                    </p>
                  )}
                  {lock.note && lock.lockReason === "manual" && (
                    <p>
                      <UserText>{lock.note}</UserText>
                    </p>
                  )}
                </div>
              </div>
              {canEdit && (
                <div className="dr-approval-unlock-bar">
                  <input
                    type="text"
                    aria-label={t("drive.approvals.unlockReason")}
                    placeholder={t("drive.approvals.unlockReasonPlaceholder")}
                    value={unlockReason}
                    onChange={(e) => setUnlockReason(e.target.value)}
                  />
                  <Button variant="filled" className="primary" disabled={busy} onClick={() => void handleUnlock()}>
                    {t("drive.approvals.unlockFile")}
                  </Button>
                </div>
              )}
            </div>
          )}

          {data && approvals.length === 0 && <p className="dr-labels-empty">{t("drive.approvals.none")}</p>}

          {approvals.length > 0 && (
            <ul className="dr-approval-list">
              {approvals.map((approval) => (
                <li key={approval.id} className="dr-approval-card" data-actionable={approval.canDecide || undefined}>
                  <div className="dr-approval-card-head">
                    <span className={`dr-approval-status dr-approval-status-${approval.status}`}>
                      {t(`drive.approvals.status.${approval.status}`)}
                    </span>
                    <span className="dr-approval-meta">
                      {versionAction(
                        snapshots.get(approval.versionId),
                        t("drive.approvals.versionTag", { version: String(approval.versionNumber) }),
                      )}
                      {" · "}
                      {t(`drive.approvals.modeShort.${approval.mode}`)}
                    </span>
                  </div>
                  {appById("approvals") && (
                    <span className="dr-approval-meta">
                      {t("drive.approvals.categoryLabel", {
                        name: approval.classification?.name ?? t("drive.approvals.unclassified"),
                      })}
                    </span>
                  )}
                  {approval.requestedBy && (
                    <p className="dr-approval-requester">
                      <InlinePerson
                        text={t("drive.approvals.requestedBy", { who: "\u0000" })}
                        userId={approval.requestedBy}
                        name={approval.requestedByName}
                        size={18}
                      />
                    </p>
                  )}
                  {approval.dueAt && approval.status === "pending" && (
                    <span className="dr-approval-meta">{t("drive.approvals.due", { date: when(approval.dueAt) })}</span>
                  )}
                  {approval.resetCount > 0 && approval.status === "pending" && (
                    <p className="dr-approval-reset-note">
                      {t("drive.approvals.resetNotice", {
                        count: String(approval.resetCount),
                        version: String(approval.versionNumber),
                      })}
                    </p>
                  )}
                  {approval.message && <FormattedText value={approval.message} />}
                  {materialsFor(approval.id)}
                  {approval.approvalSummary && (
                    <p className="dr-approval-stamp">
                      <CircleCheck size={14} />
                      <span>
                        <UserText>{stamps.get(approval.id) ?? approval.approvalSummary}</UserText>
                      </span>
                    </p>
                  )}
                  {approval.steps.length > 1 && (
                    <div className="dr-approval-meta">
                      {t("drive.approvals.stageCount", {
                        done: approval.steps.filter((s) => s.decision === "approved").length,
                        total: approval.steps.length,
                      })}
                    </div>
                  )}
                  <ol className="dr-approval-steps">
                    {approval.steps.map((step) => (
                      <li key={step.id} className="dr-approval-step">
                        <span className="dr-approval-step-who">
                          {approval.mode === "sequential" ? `${step.stepOrder + 1}. ` : ""}
                          <StepApprovers step={step} />
                        </span>
                        <span className={`dr-approval-decision dr-approval-decision-${step.decision}`}>
                          {t(`drive.approvals.step.${step.decision}`)}
                        </span>
                        {[
                          ...(step.delegates ?? []),
                          ...(step.memberDecisions ?? []).filter((v) => v.onBehalfOfUserId),
                        ].map((v) => (
                          <span className="dr-approval-step-decider" key={v.userId}>
                            <PersonChip id={v.userId} size={18} /> {t("drive.approvals.onBehalf")}{" "}
                            <PersonChip id={v.onBehalfOfUserId!} size={18} />
                          </span>
                        ))}
                        {step.requireAll && step.resolvedUserIds.length > 1 && (
                          <span className="dr-approval-meta">
                            {t("drive.approvals.groupProgress", {
                              approved:
                                step.memberDecisions?.filter((vote) => vote.decision === "approved").length ?? 0,
                              total: step.resolvedUserIds.length,
                            })}
                          </span>
                        )}
                        {step.requireAll &&
                          step.memberDecisions?.map((vote) => (
                            <span key={vote.userId} className="dr-approval-step-decider">
                              <PersonChip id={vote.userId} name={vote.name} size={16} />
                              {t(`drive.approvals.step.${vote.decision}`)}
                              {vote.comment && <UserText>{vote.comment}</UserText>}
                            </span>
                          ))}
                        {!step.requireAll && step.decidedBy && step.targetKind !== "user" && (
                          <span className="dr-approval-step-decider">
                            <InlinePerson
                              text={t("drive.approvals.decidedBy", { who: "\u0000" })}
                              userId={step.decidedBy}
                              name={step.decidedByName}
                              size={16}
                            />
                          </span>
                        )}
                        {!step.requireAll && step.comment && (
                          <span className="dr-approval-step-comment">
                            “<UserText>{step.comment}</UserText>”
                          </span>
                        )}
                      </li>
                    ))}
                  </ol>

                  {approval.canDecide && approval !== primary && decisionBar(approval)}
                  {approval.canCancel && approval.status === "pending" && (
                    <div className="dr-approval-cancel-bar">
                      <Button className="text-button" disabled={busy} onClick={() => void handleCancel(approval.id)}>
                        {t("drive.approvals.cancelRequest")}
                      </Button>
                    </div>
                  )}
                </li>
              ))}
            </ul>
          )}

          {data && data.versions.length > 0 && (
            <details className="dr-versions-section">
              <summary>
                <History size={16} /> {t("drive.approvals.versionHistory")} ({data.versions.length})
              </summary>
              <ul className="dr-versions-list">
                {data.versions.map((ver) => {
                  const displayNote = ver.note ? ver.note.replace(/\bcollab:\d+\s*(?:·\s*)?/, "").trim() : "";
                  return (
                    <li key={ver.id} className="dr-version-item">
                      <div className="dr-version-head">
                        <strong>{t("drive.approvals.versionTag", { version: String(ver.versionNumber) })}</strong>
                        <span className="dr-version-meta">
                          {ver.createdBy ? (
                            <>
                              <PersonChip id={ver.createdBy} name={ver.createdByName} size={16} />
                              {" · "}
                            </>
                          ) : ver.createdByName ? (
                            `${ver.createdByName} · `
                          ) : (
                            ""
                          )}
                          {when(ver.createdAt)}
                          {displayNote ? ` · ${displayNote}` : ""}
                        </span>
                        {versionAction(ver, t("drive.approvals.viewVersion"), true)}
                      </div>
                      {ver.approvals.map((stamp) => (
                        <div key={stamp.approvalId} className="dr-approval-stamp">
                          <CircleCheck size={14} />
                          <span>
                            <UserText>{stamps.get(stamp.approvalId)}</UserText>
                          </span>
                        </div>
                      ))}
                    </li>
                  );
                })}
              </ul>
            </details>
          )}
        </section>
      </div>
      {primary && <footer className="dr-review-footer">{decisionBar(primary)}</footer>}
      {confirm && (
        <ConfirmAction
          title={t(confirm.decision === "approved" ? "drive.review.approveTitle" : "drive.review.declineTitle")}
          action={t(confirm.decision === "approved" ? "drive.review.confirmApprove" : "drive.review.confirmDecline")}
          onClose={() => setConfirm(undefined)}
          onConfirm={() => {
            const { approval, decision } = confirm;
            setConfirm(undefined);
            void handleDecide(approval.id, decision, approval.actionableStepIds?.[0], approval.versionNumber);
          }}
        >
          <p className="dr-confirm-subject">
            <UserText>{file.name}</UserText> ·{" "}
            {t("drive.approvals.versionTag", { version: String(confirm.approval.versionNumber) })}
          </p>
          {comments[confirm.approval.id] && (
            <p>
              <UserText>{comments[confirm.approval.id]}</UserText>
            </p>
          )}
        </ConfirmAction>
      )}
    </>
  );
}
