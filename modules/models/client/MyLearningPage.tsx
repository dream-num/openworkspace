import { useSession } from "@open-workspace/client-core/account";
import { capability as feedbackCap, useFeedbackCapabilityReady } from "@open-workspace/client-core/ai-feedback";
import type { AppPageProps } from "@open-workspace/client-core/apps";
import { callCapability, capabilityLabel } from "@open-workspace/client-core/capabilities";
import { ProductBar } from "@open-workspace/client-core/home/bar";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayDate } from "@open-workspace/client-core/model";
import { errorText } from "@open-workspace/client-core/shell";
import { Badge } from "@open-workspace/client-core/ui/Badge";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { Dialog } from "@open-workspace/client-core/ui/Dialog";
import { ChevronRight } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { TextField } from "@open-workspace/client-core/ui/TextField";
import type { FeedbackRecord, FeedbackUserPreferences } from "@open-workspace/core/ai-feedback";
import type { TopicSuggestions } from "@open-workspace/core/knowledge";
import { DEFAULT_LEARNING_EMPLOYEE_NOTICE, proposalLocalTime } from "@open-workspace/core/learning";
import type { LearningCapturePolicy, LearningErasureRecord } from "@open-workspace/core/learning";
import type { LearningProposalRecord } from "@open-workspace/core/process-ops";
import { useCallback, useEffect, useRef, useState } from "react";
import type { FormEvent, ReactNode } from "react";
import { ApprovalPreview } from "./ApprovalPreview.tsx";
import { LearningRow } from "./LearningRows.tsx";
import { useSourceReviews } from "./SourceReview.tsx";
import type { GovernedFlow } from "./SourceReview.tsx";
import { nextWeeklyRun } from "./weekly-preview.ts";
import "./models.css";

interface MineResponse {
  notice: string;
  departmentId?: string;
  departmentName?: string;
  structureCaptureEnabled: boolean;
  contentCaptureEnabled: boolean;
  contentEnabledApps: string[];
  applicablePolicies: LearningCapturePolicy[];
  optOut: { structureOptOut: boolean; contentOptOut: boolean; reason?: string };
  erased: boolean;
  ownSummary: {
    totalCaptures: number;
    structureOnlyCaptures: number;
    contentCaptures: number;
    byApp: Record<string, number>;
    byOutcome: Record<string, number>;
  };
  pendingProposals: LearningProposalRecord[];
  governedFlows?: GovernedFlow[];
  savedMethods?: { id: string; assetId?: string; title: string; capabilityIds: string[] }[];
}

interface DecideResponse {
  proposal?: LearningProposalRecord;
  createdSkillId?: string;
  publishedSkillId?: string;
  draftedSkill?: { id?: string; name?: string; description?: string; scope?: string; published?: boolean };
  flowId?: string;
}
const capability = feedbackCap;
interface Preference {
  id: string;
  preference: string;
}
async function privateSuggestions() {
  const response = await callCapability<{ notices: Preference[] }>("copilot.agent.conversation.get", {
    includeNotices: true,
  });
  return response.notices.filter((row) => !!row.preference);
}
const groupLabels = {
  knowledge: "models.assets.knowledge",
  memory: "models.assets.memory",
  skill: "models.assets.skill",
  weekly: "models.assets.recurring",
  approval: "models.assets.approval",
} as const;
const noFlows: GovernedFlow[] = [];

export default function MyLearningPage({ app }: AppPageProps) {
  return <LearningContent app={app} />;
}

export function Recommendation({
  reference,
  category,
  actions,
}: {
  reference: string;
  category: string;
  actions?: ReactNode;
}) {
  return <LearningContent reference={reference} category={category} actions={actions} />;
}

function LearningContent({
  app,
  reference,
  category,
  actions,
}: {
  actions?: ReactNode;
  app?: AppPageProps["app"];
  reference?: string;
  category?: string;
}) {
  const t = useT();
  const who = useSession();
  const modelsConfigured = Boolean(who?.modelsConfigured);
  const locale = useLocale();
  const [data, setData] = useState<MineResponse>();
  const [preferences, setPreferences] = useState<Preference[]>([]);
  const [topics, setTopics] = useState<TopicSuggestions["suggestions"]>([]);
  const [opened, setOpened] = useState(category === "flow" ? (reference ?? "") : "");
  const [structureOptOut, setStructureOptOut] = useState(false);
  const [contentOptOut, setContentOptOut] = useState(false);
  const [confirmErasure, setConfirmErasure] = useState(false);
  const [erasureReason, setErasureReason] = useState("");
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState("");
  const [statusNote, setStatusNote] = useState("");
  const [acceptedOutcome, setAcceptedOutcome] = useState<DecideResponse | null>(null);
  const [hideBadgesOwnView, setHideBadgesOwnView] = useState(false);
  const feedbackAvailable = useFeedbackCapabilityReady(capability("copilot.feedback.list"));
  const assetsAvailable = useFeedbackCapabilityReady(capability("copilot.assets.list"));
  const noticesAvailable = useFeedbackCapabilityReady(capability("copilot.agent.conversation.get"));
  const topicsAvailable = useFeedbackCapabilityReady(capability("knowledge.ontology.suggestions"));
  const [feedbackRequestsEnabled, setFeedbackRequestsEnabled] = useState(true);
  const [myFeedback, setMyFeedback] = useState<FeedbackRecord[]>([]);
  const mountedRef = useRef(true);
  const loadSeqRef = useRef(0);
  const feedbackSeqRef = useRef(0);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      loadSeqRef.current += 1;
      feedbackSeqRef.current += 1;
    };
  }, []);

  const loadPreferences = useCallback(async () => {
    const prefRes = await callCapability<{ preferences?: { hideBadgesOwnView?: boolean } }>(
      "models.disclosure.preferences.get",
      {},
    ).catch(() => undefined);
    if (mountedRef.current && prefRes?.preferences)
      setHideBadgesOwnView(Boolean(prefRes.preferences.hideBadgesOwnView));
  }, []);

  const load = useCallback(async () => {
    const seq = ++loadSeqRef.current;
    try {
      const [res, notes, terms] = await Promise.all([
        callCapability<MineResponse>(
          "models.learning.mine",
          category === "flow" ? { proposalId: reference } : { includeOffers: category === "skill" },
        ),
        category === "memory" && noticesAvailable ? privateSuggestions().catch(() => []) : [],
        category === "knowledge" && topicsAvailable
          ? callCapability<TopicSuggestions>("knowledge.ontology.suggestions", {}).catch(() => undefined)
          : undefined,
        app && loadPreferences(),
      ]);
      if (!mountedRef.current || loadSeqRef.current !== seq) return;
      setData(res);
      setPreferences(res.structureCaptureEnabled ? notes.filter((note) => note.id === reference) : []);
      setTopics(terms?.suggestions ?? []);
      setStructureOptOut(Boolean(res.optOut?.structureOptOut));
      setContentOptOut(Boolean(res.optOut?.contentOptOut));
      setFailure("");
    } catch (err) {
      if (mountedRef.current && loadSeqRef.current === seq) setFailure(errorText(err));
    }
  }, [loadPreferences, noticesAvailable, topicsAvailable, app, category, reference]);

  useEffect(
    () =>
      scheduleLoad(() => {
        const seq = ++feedbackSeqRef.current;
        if (!app || !modelsConfigured || !feedbackAvailable) {
          setMyFeedback([]);
          return;
        }
        void Promise.all([
          callCapability<FeedbackUserPreferences>("copilot.feedback.preferences.get", {}).catch(() => undefined),
          callCapability<{ items: FeedbackRecord[] }>("copilot.feedback.list", { limit: 100 }).catch(() => ({
            items: [] as FeedbackRecord[],
          })),
        ]).then(([fbPrefs, fbList]) => {
          if (!mountedRef.current || feedbackSeqRef.current !== seq) return;
          if (fbPrefs) setFeedbackRequestsEnabled(Boolean(fbPrefs.requestsEnabled));
          setMyFeedback(fbList.items ?? []);
        });
      }),
    [modelsConfigured, feedbackAvailable, app],
  );

  async function toggleFeedbackRequests(next: boolean) {
    setFeedbackRequestsEnabled(next);
    setBusy(true);
    setFailure("");
    setStatusNote("");
    try {
      const res = await callCapability<FeedbackUserPreferences>("copilot.feedback.preferences.set", {
        requestsEnabled: next,
      });
      setFeedbackRequestsEnabled(Boolean(res.requestsEnabled));
      setStatusNote(t("models.mine.feedbackPrefsSaved"));
    } catch (err) {
      setFeedbackRequestsEnabled(!next);
      setFailure(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  async function deleteFeedbackItem(id: string) {
    setBusy(true);
    setFailure("");
    setStatusNote("");
    try {
      await callCapability("copilot.feedback.delete", { id });
      setMyFeedback((prev) => prev.filter((item) => item.id !== id));
      setStatusNote(t("models.mine.feedbackDeleted"));
    } catch (err) {
      setFailure(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  async function toggleOwnViewBadges(next: boolean) {
    setHideBadgesOwnView(next);
    setBusy(true);
    setFailure("");
    setStatusNote("");
    try {
      const res = await callCapability<{ preferences: { hideBadgesOwnView: boolean } }>(
        "models.disclosure.preferences.set",
        {
          hideBadgesOwnView: next,
        },
      );
      setHideBadgesOwnView(res.preferences.hideBadgesOwnView);
      setStatusNote(t("models.disclosure.ownViewSaved"));
    } catch (err) {
      setHideBadgesOwnView(!next);
      setFailure(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  useEffect(
    () =>
      scheduleLoad(() => {
        if (who === undefined) return;
        if (modelsConfigured) void load();
        else void loadPreferences();
      }),
    [who, modelsConfigured, load, loadPreferences],
  );

  async function saveOptOut(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setFailure("");
    setStatusNote("");
    try {
      await callCapability("models.learning.optout.set", { structureOptOut, contentOptOut });
      setStatusNote(t("models.mine.optOutSaved"));
      await load();
    } catch (err) {
      setFailure(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  async function requestErasure() {
    setBusy(true);
    setFailure("");
    setStatusNote("");
    try {
      const res = await callCapability<LearningErasureRecord>(
        "models.learning.erasure.request",
        erasureReason.trim() ? { reason: erasureReason.trim() } : {},
      );
      setErasureReason("");
      setStatusNote(
        t("models.mine.erasureRequested", {
          purged: res.capturesPurged,
          affected: res.affectedReleases.length,
        }),
      );
      await load();
    } catch (err) {
      setFailure(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  async function nominate(id: string, departmentId?: string) {
    setBusy(true);
    setFailure("");
    setStatusNote("");
    try {
      let departmentGroupId: string | undefined;
      if (departmentId) {
        const directory = await callCapability<{ departments: { id: string; directGroupId?: string }[] }>(
          "organization.department.list",
          {},
        );
        departmentGroupId = directory.departments.find((d) => d.id === departmentId)?.directGroupId;
        if (!departmentGroupId) {
          setFailure(t("models.mine.noDepartment"));
          return;
        }
      }
      await callCapability("models.learning.proposals.decide", { id, decision: "nominate", departmentGroupId });
      setStatusNote(t("models.mine.submitted"));
    } catch (err) {
      setFailure(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  async function remember(note: Preference) {
    setBusy(true);
    setFailure("");
    setStatusNote("");
    try {
      const current = await privateSuggestions();
      if (current.some((item) => item.id === note.id && item.preference === note.preference)) {
        await callCapability("copilot.memory.save", { text: note.preference });
        setStatusNote(t("models.assets.remembered"));
      } else setFailure(t("models.assets.outdated"));
      await load();
    } catch (err) {
      setFailure(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  const pending = data?.pendingProposals ?? [];
  const companions = new Set(pending.map((p) => p.draftPayload.companionSkillId));
  const proposals = {
    skill: pending.filter((p) => category === "skill" && p.kind === "skill" && !companions.has(p.id)),
    weekly: pending.filter(
      (p) => category === "flow" && p.id === reference && p.kind === "flow" && !p.draftPayload.approvalRoute,
    ),
    approval: pending.filter(
      (p) => category === "flow" && p.id === reference && p.kind === "flow" && p.draftPayload.approvalRoute,
    ),
  };
  const submit = (method?: { id: string }) =>
    method && (
      <>
        {data?.departmentId && (
          <Button size="sm" disabled={busy} onClick={() => void nominate(method.id, data.departmentId)}>
            {t("models.mine.departmentReview", { name: data.departmentName ?? data.departmentId })}
          </Button>
        )}
        <Button size="sm" variant="tonal" disabled={busy} onClick={() => void nominate(method.id)}>
          {t("models.mine.organizationReview")}
        </Button>
      </>
    );
  const reviews = useSourceReviews(
    category === "assets" && !!data && modelsConfigured && assetsAvailable,
    data?.governedFlows ?? noFlows,
    opened,
    setOpened,
    (asset) => submit(data?.savedMethods?.find((item) => item.assetId === asset)),
  );
  function proposalName(proposal: LearningProposalRecord) {
    const { templateName, label, objectTypes } = proposal.draftPayload;
    if (typeof templateName === "string" && templateName) return templateName;
    if (typeof label === "string" && label) return label;
    if (Array.isArray(objectTypes) && objectTypes.length) return objectTypes.join(" · ");
    return proposal.title;
  }

  function skillPreview(proposal: LearningProposalRecord) {
    const preview = proposal.draftPayload.methodPreview as
      | {
          effort?: { distinctActions: number; potentialReduction: number };
          comparison?: { repeatedTasks: number; estimatedFewerRequests: number };
          days: string[];
          outcomes?: { accepted: number; approved: number; edited: number };
        }
      | undefined;
    if (!preview?.days?.length) return;
    const date = Intl.DateTimeFormat(locale, { dateStyle: "medium", timeZone: "UTC" });
    const method = t("models.assets.method", {
      days: preview.days.map((day) => date.format(Date.parse(day))).join(", "),
    });
    if (!preview.outcomes) return method;
    const { accepted, approved, edited } = preview.outcomes;
    const usage = t("models.assets.methodResults", { count: accepted + approved + edited, edited });
    const effort = preview.effort;
    const comparison = preview.comparison;
    const savings = comparison?.estimatedFewerRequests
      ? t("models.assets.estimate", {
          count: comparison.repeatedTasks,
          saved: comparison.estimatedFewerRequests,
        })
      : "";
    return (
      <>
        <p>{method}</p>
        <p>{usage}</p>
        {(!!effort?.potentialReduction || !!savings) && (
          <details className="md-evidence">
            <summary>
              <ChevronRight size={18} aria-hidden />
              {t("models.features.details")}
            </summary>
            {effort?.potentialReduction ? (
              <p>{t("models.assets.combined", { count: effort.distinctActions })}</p>
            ) : null}
            {savings && <p>{savings}</p>}
          </details>
        )}
      </>
    );
  }

  function trigger(proposal: LearningProposalRecord) {
    const payload = proposal.draftPayload;
    if (payload.approvalRoute) return t("models.mine.manual");
    const day = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"].indexOf(
      String(payload.weekday),
    );
    if (day < 0) return;
    const schedule = Intl.DateTimeFormat(locale, { weekday: "long", timeZone: "UTC" }).format(
      Date.UTC(1970, 0, 4 + day),
    );
    const hour = payload.timeUndetermined ? "" : proposalLocalTime(payload);
    const zone = String(payload.timeZone ?? "UTC");
    const next = hour && nextWeeklyRun(day, hour, zone);
    const zoneName =
      next && zone !== "UTC"
        ? Intl.DateTimeFormat(locale, { timeZone: zone, timeZoneName: "long" })
            .formatToParts(Date.parse(next))
            .find((part) => part.type === "timeZoneName")?.value
        : undefined;
    return (
      <>
        {hour ? t("models.mine.weekly", { schedule, time: hour, zone: zoneName ?? zone }) : t("models.mine.varying")}
        {next && (
          <strong className="md-first-run">
            {t("models.mine.firstRun", {
              date: Intl.DateTimeFormat(locale, { dateStyle: "medium", timeZone: zone }).format(Date.parse(next)),
            })}
          </strong>
        )}
      </>
    );
  }

  async function decide(id: string, decision: "accept" | "decline") {
    setBusy(true);
    setFailure("");
    setStatusNote("");
    try {
      const res = await callCapability<DecideResponse>("models.learning.proposals.decide", {
        id,
        decision,
      });
      setOpened("");
      setAcceptedOutcome(decision === "decline" ? null : res);
      setStatusNote(
        decision === "decline" ? t("models.learning.proposalDeclined") : t("models.learning.proposalAccepted"),
      );
      await load();
    } catch (err) {
      setFailure(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  if (!app)
    return (
      <div className="md-collection">
        {failure && (
          <p className="ad-error" role="alert">
            {failure}
          </p>
        )}
        {statusNote && (
          <p className="md-notice">
            <output>{statusNote}</output>
          </p>
        )}

        {modelsConfigured && !data && !failure && <LoadingBar label={t("models.loading")} />}

        {data && (
          <>
            {reviews.error && (
              <p className="ad-error" role="alert">
                {reviews.error}
              </p>
            )}

            {!statusNote &&
              category !== "assets" &&
              !preferences.length &&
              !topics.length &&
              !Object.values(proposals).some((items) => items.length) && (
                <p className="md-blank">
                  {t(category === "memory" ? "models.assets.outdated" : "models.assets.replaced")}
                </p>
              )}
            <ul className="md-lines">
              {reviews.rows.map(({ row }) => row)}
              {category === "knowledge" && topics.length > 1 && (
                <LearningRow
                  kind="knowledge"
                  title={t("models.assets.knowledge") + " · " + Intl.NumberFormat(locale).format(topics.length)}
                  subtitle={
                    <bdi>
                      {topics
                        .slice(0, 2)
                        .map((term) => term.label)
                        .join(" · ")}
                      {topics.length > 2 && "…"}
                    </bdi>
                  }
                  expanded={opened === "knowledge-topics"}
                  toggle={() => setOpened(opened === "knowledge-topics" ? "" : "knowledge-topics")}
                >
                  <Button size="sm" href="#/admin/knowledge">
                    {t("models.assets.reviewKnowledge")}
                  </Button>
                  <ul>
                    {topics.map((term) => (
                      <li key={term.label}>
                        <bdi>{term.label}</bdi>
                        {" · "}
                        {t("models.assets.evidence", { count: term.count })}
                      </li>
                    ))}
                  </ul>
                </LearningRow>
              )}
              {category === "knowledge" &&
                topics.length === 1 &&
                topics.map((term) => (
                  <LearningRow
                    key={term.label}
                    kind="knowledge"
                    title={<bdi>{term.label}</bdi>}
                    subtitle={t("models.assets.knowledge") + " · " + t("models.assets.evidence", { count: term.count })}
                    status={
                      <Button size="sm" href="#/admin/knowledge">
                        {t("models.assets.reviewKnowledge")}
                      </Button>
                    }
                  />
                ))}
              {category === "memory" &&
                preferences.map((note) => (
                  <LearningRow
                    key={note.id}
                    kind="memory"
                    title={<bdi>{note.preference}</bdi>}
                    subtitle={t("models.assets.memory")}
                    status={
                      <Button size="sm" disabled={busy} onClick={() => void remember(note)}>
                        {t("models.assets.remember")}
                      </Button>
                    }
                  />
                ))}
              {(["skill", "weekly", "approval"] as const).map((kind) =>
                proposals[kind].map((prop) => {
                  const payload = prop.draftPayload;
                  const sources = (payload.sourcePreviews ??
                    (payload.sourcePreview ? [payload.sourcePreview] : [])) as {
                    id: string;
                    name: string;
                    revision: string;
                  }[];

                  const schedule = kind === "weekly" ? trigger(prop) : undefined;
                  const preview = payload.schedulePreview as
                    | { actionsPerRun: number; observedWeeks: number }
                    | undefined;
                  const unavailable = payload.needsReview === true || (kind === "approval" && !payload.preview);
                  return (
                    <LearningRow
                      kind={kind}
                      key={prop.id}
                      title={
                        <bdi>
                          {kind === "skill" && sources.length > 1
                            ? sources.map((s) => s.name).join(" · ")
                            : proposalName(prop)}
                        </bdi>
                      }
                      subtitle={
                        schedule ??
                        t(groupLabels[kind]) + " · " + t("models.assets.evidence", { count: prop.evidenceCount })
                      }
                      status={unavailable && <Badge tone="warning">{t("models.assets.review")}</Badge>}
                      expanded={opened === prop.id}
                      toggle={() => setOpened(opened === prop.id ? "" : prop.id)}
                    >
                      {kind === "approval" ? (
                        <ApprovalPreview payload={payload} />
                      ) : (
                        <>
                          {prop.kind === "flow" ? (
                            <p className="md-caption">
                              {preview
                                ? t("models.assets.weeklyChecks", {
                                    count: preview.actionsPerRun,
                                    weeks: preview.observedWeeks,
                                  })
                                : schedule
                                  ? t("models.assets.evidence", { count: prop.evidenceCount })
                                  : prop.description}
                            </p>
                          ) : (
                            (skillPreview(prop) ?? prop.description)
                          )}
                          {prop.kind === "skill" && sources.length > 1 && <p>{t("models.assets.sourceUse")}</p>}
                          {sources.map((source) => (
                            <p key={source.id}>
                              {t("models.assets.depends")} ·{" "}
                              <a
                                href={"#/file/" + encodeURIComponent(source.id)}
                                target="_blank"
                                rel="noopener noreferrer"
                              >
                                <bdi>{source.name}</bdi>
                              </a>
                              {/^\d{1,8}$/.test(source.revision) && <> · v{source.revision}</>}
                            </p>
                          ))}
                          {Array.isArray(payload.capabilityIds) && (
                            <div className="md-caption">
                              <bdi>{payload.capabilityIds.map((id) => capabilityLabel(t, id)).join(" → ")}</bdi>
                            </div>
                          )}
                          {Array.isArray(payload.paths) &&
                            payload.paths.map((path, index) => (
                              <p key={index}>
                                <bdi>{path}</bdi>
                              </p>
                            ))}
                        </>
                      )}

                      {kind === "skill" && (
                        <div className="md-buttons md-decisions">
                          <Button disabled={busy} onClick={() => void decide(prop.id, "decline")}>
                            {t("models.learning.proposalDecline")}
                          </Button>
                          <Button
                            variant="filled"
                            disabled={busy || unavailable}
                            onClick={() => void decide(prop.id, "accept")}
                          >
                            {t("models.mine.accept")}
                          </Button>
                        </div>
                      )}
                    </LearningRow>
                  );
                }),
              )}
            </ul>

            {[...proposals.weekly, ...proposals.approval].some(
              (p) => p.draftPayload.needsReview !== true && (!p.draftPayload.approvalRoute || p.draftPayload.preview),
            ) && actions}
            {acceptedOutcome && (
              <div className="md-result" data-accepted-proposal="true">
                {(acceptedOutcome.createdSkillId || acceptedOutcome.draftedSkill) && (
                  <>
                    <h3>{t("models.mine.skillCreated")}</h3>
                    <p>
                      <strong>{acceptedOutcome.draftedSkill?.name ?? acceptedOutcome.proposal?.title ?? ""}</strong>
                    </p>
                    <p>
                      {acceptedOutcome.publishedSkillId
                        ? t("models.mine.skillPublishedNote")
                        : t("models.mine.skillPersonalNote")}
                    </p>
                  </>
                )}
              </div>
            )}
          </>
        )}
      </div>
    );
  return (
    <>
      <ProductBar app={app} />
      <main className="ac-page md-mine-page" aria-label={t("models.mine.title")}>
        <h1>{t("models.mine.title")}</h1>
        <p className="ac-lead">{t("models.mine.lead")}</p>
        {who !== undefined && !modelsConfigured && (
          <section className="ad-card md-learning-card" data-testid="my-learning-no-model">
            <h2>{t("models.mine.noModelTitle")}</h2>
            <p className="md-hint">
              <output>{t("models.mine.noModelBody")}</output>
            </p>
          </section>
        )}
        {failure && (
          <p className="ad-error" role="alert">
            {failure}
          </p>
        )}
        {statusNote && (
          <p className="md-notice">
            <output>{statusNote}</output>
          </p>
        )}

        {modelsConfigured && !data && !failure && <LoadingBar label={t("models.loading")} />}
        {modelsConfigured && data && (
          <>
            {!!data.savedMethods?.length && (
              <section className="ad-card md-learning-card md-collection" aria-label={t("models.mine.shareMethods")}>
                <h2>{t("models.mine.shareMethods")}</h2>
                <p className="md-sub">{t("models.mine.shareNote")}</p>
                <ul className="md-lines">
                  {data.savedMethods.map((method) => (
                    <LearningRow
                      key={method.id}
                      kind="skill"
                      title={<bdi>{method.title}</bdi>}
                      subtitle={
                        <bdi title={method.capabilityIds.join(" → ")}>
                          {method.capabilityIds.map((id) => capabilityLabel(t, id)).join(" → ")}
                        </bdi>
                      }
                      status={<div className="md-buttons">{submit(method)}</div>}
                    />
                  ))}
                </ul>
              </section>
            )}

            <section className="ad-card md-learning-card" aria-label={t("models.mine.switchesTitle")}>
              <h2>{t("models.mine.switchesTitle")}</h2>
              <p className="md-hint">
                {data.notice === DEFAULT_LEARNING_EMPLOYEE_NOTICE ? t("workspace.learning.notice") : data.notice}
              </p>
              {data.departmentName && (
                <p>
                  <strong>{t("models.mine.department", { name: data.departmentName })}</strong>
                </p>
              )}
              <div className="md-chips">
                <span className="md-chip">
                  {t("models.mine.structureState", {
                    state: data.structureCaptureEnabled ? t("models.learning.on") : t("models.learning.off"),
                  })}
                </span>
                <span className="md-chip">
                  {t("models.mine.contentState", {
                    state: data.contentCaptureEnabled ? t("models.learning.on") : t("models.learning.off"),
                  })}
                </span>
                {data.erased && <span className="md-badge-override">{t("models.mine.erasedActive")}</span>}
              </div>
              <div>
                <h3>{t("models.mine.contentEnabledApps")}</h3>
                {data.contentEnabledApps.length > 0 ? (
                  <div className="md-chips" data-content-apps="true">
                    {data.contentEnabledApps.map((appId) => (
                      <span key={appId} className="md-chip">
                        <code>{appId}</code>
                      </span>
                    ))}
                  </div>
                ) : (
                  <p className="md-hint">{t("models.mine.noContentApps")}</p>
                )}
              </div>
              {(data.applicablePolicies ?? []).length > 0 && (
                <>
                  <h3>{t("models.mine.applicablePoliciesTitle")}</h3>
                  <table className="ad-table md-table" data-applicable-policies="true">
                    <thead>
                      <tr>
                        <th>{t("models.learning.scope")}</th>
                        <th>{t("models.learning.app")}</th>
                        <th>{t("models.learning.structureCaptureShort")}</th>
                        <th>{t("models.learning.contentCaptureShort")}</th>
                      </tr>
                    </thead>
                    <tbody>
                      {(data.applicablePolicies ?? []).map((p) => (
                        <tr key={`${p.scopeType}:${p.scopeId}:${p.app}`}>
                          <td>
                            {p.scopeType === "organization"
                              ? t("models.learning.scopeOrg")
                              : data.departmentId === p.scopeId && data.departmentName
                                ? data.departmentName
                                : p.scopeId}
                          </td>
                          <td>
                            <code>{p.app}</code>
                          </td>
                          <td>{p.structureCapture ? t("models.learning.on") : t("models.learning.off")}</td>
                          <td>{p.contentCapture ? t("models.learning.on") : t("models.learning.off")}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </>
              )}
            </section>

            <section className="ad-card md-learning-card" aria-label={t("models.mine.optOutTitle")}>
              <h2>{t("models.mine.optOutTitle")}</h2>
              <form className="md-learning-form" onSubmit={(e) => void saveOptOut(e)}>
                <label className="md-check">
                  <Checkbox checked={structureOptOut} onChange={(e) => setStructureOptOut(e.target.checked)} />
                  <span>{t("models.mine.optOutStructure")}</span>
                </label>
                <label className="md-check">
                  <Checkbox checked={contentOptOut} onChange={(e) => setContentOptOut(e.target.checked)} />
                  <span>{t("models.mine.optOutContent")}</span>
                </label>
                <div className="ad-actions">
                  <Button type="submit" variant="filled" disabled={busy}>
                    {t("models.mine.saveOptOut")}
                  </Button>
                </div>
              </form>
            </section>

            <section className="ad-card md-learning-card" aria-label={t("models.mine.erasureTitle")}>
              <h2>{t("models.mine.erasureTitle")}</h2>
              <p className="md-hint">{t("models.mine.erasureLead")}</p>
              {data.erased && (
                <p className="md-notice">
                  <output>{t("models.mine.erasedActive")}</output>
                </p>
              )}
              <form
                className="md-learning-form"
                onSubmit={(event) => {
                  event.preventDefault();
                  setConfirmErasure(true);
                }}
              >
                <TextField
                  label={t("models.mine.erasureReason")}
                  value={erasureReason}
                  onChange={(e) => setErasureReason(e.target.value)}
                  placeholder={t("models.mine.erasureReasonPlaceholder")}
                />
                <div className="ad-actions">
                  <Button type="submit" variant="outlined" disabled={busy}>
                    {t("models.mine.requestErasure")}
                  </Button>
                </div>
              </form>
            </section>

            <section className="ad-card md-learning-card" aria-label={t("models.mine.summaryTitle")}>
              <h2>{t("models.mine.summaryTitle")}</h2>
              <p>
                {t("models.mine.summaryCounts", {
                  total: data.ownSummary.totalCaptures,
                  structure: data.ownSummary.structureOnlyCaptures,
                  content: data.ownSummary.contentCaptures,
                })}
              </p>
              <div className="md-chips">
                {Object.entries(data.ownSummary.byApp).map(([appName, count]) => (
                  <span key={appName} className="md-chip">
                    {appName}: {count}
                  </span>
                ))}
              </div>
            </section>
          </>
        )}

        {who !== undefined && (
          <section
            className="ad-card md-learning-card"
            aria-label={t("models.disclosure.ownViewTitle")}
            data-testid="ai-disclosure-own-view-card"
          >
            <h2>{t("models.disclosure.ownViewTitle")}</h2>
            <p className="md-sub">{t("models.disclosure.ownViewLead")}</p>
            <label htmlFor="md-hide-badges" className="md-disclosure-toggle">
              <Checkbox
                id="md-hide-badges"
                data-testid="ai-disclosure-hide-own-view"
                checked={hideBadgesOwnView}
                disabled={busy}
                onChange={(e) => void toggleOwnViewBadges(e.target.checked)}
              />
              <span>
                <strong>{t("models.disclosure.ownViewToggle")}</strong>
                <small>{t("models.disclosure.ownViewBoundary")}</small>
              </span>
            </label>
          </section>
        )}

        {modelsConfigured && feedbackAvailable && (
          <>
            <section
              className="ad-card md-learning-card"
              aria-label={t("models.mine.feedbackPrefsTitle")}
              data-testid="my-feedback-prefs-card"
            >
              <h2>{t("models.mine.feedbackPrefsTitle")}</h2>
              <p className="md-sub">{t("models.mine.feedbackPrefsLead")}</p>
              <label htmlFor="md-feedback-requests" className="md-disclosure-toggle">
                <Checkbox
                  id="md-feedback-requests"
                  data-testid="my-feedback-requests-toggle"
                  checked={feedbackRequestsEnabled}
                  disabled={busy}
                  onChange={(e) => void toggleFeedbackRequests(e.target.checked)}
                />
                <span>
                  <strong>{t("models.mine.feedbackRequestsToggle")}</strong>
                  <small>{t("models.mine.feedbackRequestsHint")}</small>
                </span>
              </label>
            </section>

            <section
              className="ad-card md-learning-card"
              aria-label={t("models.mine.feedbackListTitle")}
              data-testid="my-feedback-list"
            >
              <h2>{t("models.mine.feedbackListTitle")}</h2>
              <p className="md-hint">{t("models.mine.feedbackListLead")}</p>
              {myFeedback.length === 0 ? (
                <p className="ad-message">{t("models.mine.feedbackEmpty")}</p>
              ) : (
                <table className="ad-table md-table">
                  <thead>
                    <tr>
                      <th>{t("models.disclosure.auditColTime")}</th>
                      <th>{t("models.mine.feedbackColOutput")}</th>
                      <th>{t("models.mine.feedbackColVerdict")}</th>
                      <th>{t("models.mine.feedbackColReasons")}</th>
                      <th>{t("models.mine.feedbackColNote")}</th>
                      <th>{t("models.actions")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {myFeedback.map((item) => (
                      <tr key={item.id} data-feedback-id={item.id}>
                        <td>{displayDate(item.createdAt, locale, { dateStyle: "medium", timeStyle: "short" })}</td>
                        <td>{t(`models.feedback.outputKind.${item.outputKind}`)}</td>
                        <td>
                          <span className="ad-status">
                            {item.verdict ? t(`models.feedback.verdict.${item.verdict}`) : "—"}
                          </span>
                        </td>
                        <td>
                          {item.reasons.length > 0 ? (
                            <div className="md-chips">
                              {item.reasons.map((reason) => (
                                <span key={reason} className="md-chip">
                                  {t(`workspace.feedback.reason.${reason}`)}
                                </span>
                              ))}
                            </div>
                          ) : (
                            "—"
                          )}
                        </td>
                        <td>{item.note || "—"}</td>
                        <td className="md-row-actions">
                          <Button
                            type="button"
                            variant="outlined"
                            disabled={busy}
                            data-testid="my-feedback-delete"
                            onClick={() => void deleteFeedbackItem(item.id)}
                          >
                            {t("models.mine.feedbackDelete")}
                          </Button>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </section>
          </>
        )}
        {confirmErasure && (
          <Dialog
            open
            className="ac-confirm"
            onOpenChange={setConfirmErasure}
            title={t("workspace.learning.eraseTitle")}
            actions={
              <>
                <Button onClick={() => setConfirmErasure(false)}>{t("workspace.cancel")}</Button>
                <Button
                  variant="danger"
                  onClick={() => {
                    setConfirmErasure(false);
                    void requestErasure();
                  }}
                >
                  {t("workspace.learning.erase")}
                </Button>
              </>
            }
          >
            {t("workspace.learning.eraseBody")}
          </Dialog>
        )}
      </main>
    </>
  );
}
