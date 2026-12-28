import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayDate } from "@open-workspace/client-core/model";
import { errorText } from "@open-workspace/client-core/shell";
import { Badge } from "@open-workspace/client-core/ui/Badge";
import { Button } from "@open-workspace/client-core/ui/Button";
import { ExternalLink, Link } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { useCallback, useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { LearningRow } from "./LearningRows.tsx";

const labels = {
  knowledge: "models.assets.knowledge",
  memory: "models.assets.memory",
  skill: "models.assets.skill",
  flow: "models.assets.flow",
};
interface Ref {
  kind: keyof typeof labels;
  id: string;
}
interface Item extends Ref {
  name: string;
  mine: boolean;
  revision: string;
  blocked: boolean;
  organization?: boolean;
  canManage?: boolean;
  value?: {
    action: "keep" | "update" | "retire" | "promote" | "schedule";
  };
  state: "retired" | "expired" | "current" | "review";
  term?: { validUntil?: number };
  method?: { issue?: "department" | "project" | "unverified" | "policy" };
  dependencies: { source?: Ref; changed?: boolean; resultConflict?: boolean; blocked?: boolean; revision?: string }[];
}
interface Catalog {
  items: Item[];
  version: string;
}
export interface GovernedFlow {
  id: string;
  template?: string;
  expected: number;
  current?: number;
  needsReview: boolean;
}
const key = (item: Ref) => item.kind + ":" + item.id;
const ref = ({ kind, id }: Ref) => ({ kind, id });

// Resolve source names again on return from Drive. A missing source never supplies a link or a title.
export function useSourceReviews(
  enabled: boolean,
  governed: GovernedFlow[],
  opened: string,
  setOpened: (key: string) => void,
  submit: (asset: string) => ReactNode,
) {
  const t = useT();
  const locale = useLocale();
  const [data, setData] = useState<Catalog>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const generation = useRef(0);
  const refresh = useCallback(async () => {
    const seq = ++generation.current;
    try {
      const response = await callCapability<Catalog>("copilot.assets.list", { reviewOnly: true });
      if (seq === generation.current) {
        setData(response);
        setError("");
      }
    } catch (reason) {
      if (seq === generation.current) {
        setData(undefined);
        setError(errorText(reason));
      }
    }
  }, []);
  useEffect(
    () =>
      scheduleLoad(() => {
        if (!enabled) {
          setData(undefined);
          setError("");
          return;
        }
        void refresh();
        window.addEventListener("focus", refresh);
        return () => {
          generation.current++;
          window.removeEventListener("focus", refresh);
        };
      }),
    [enabled, governed, refresh],
  );

  async function confirm(item: Item, source?: Item, action: "renew" | "retire" = "renew") {
    if (!data || busy) return;
    setBusy(true);
    try {
      await callCapability("copilot.assets.review", {
        target: ref(item),
        version: data.version,
        reviewOnly: true,
        ...(source ? { source: ref(source), organization: item.organization } : { action }),
      });
      setOpened("");
      await refresh();
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setBusy(false);
    }
  }

  const items = enabled ? (data?.items ?? []) : [];
  const lookup = new Map(items.map((item) => [key(item), item]));
  const rules = new Map(governed.map((row) => [row.id, row]));
  const rows = items.flatMap((item) => {
    const rule = item.kind === "flow" ? rules.get(item.id) : undefined;
    const advice = !item.blocked && !rule?.needsReview && item.value?.action !== "keep" ? item.value : undefined;
    if (item.state === "retired" || (!item.blocked && !rule?.needsReview && !advice)) return [];
    const issue = item.method?.issue;
    const expired = item.state === "expired";
    const id = key(item);
    const category = item.kind === "flow" ? (rule || issue === "policy" ? "approval" : "weekly") : item.kind;
    const schedule = advice?.action === "schedule";
    const hint = schedule
      ? "models.state.draft"
      : advice?.action === "promote"
        ? "models.assets.promoteHint"
        : advice?.action === "retire"
          ? "models.assets.retireHint"
          : "models.assets.updateHint";
    const row = (
      <LearningRow
        key={id}
        kind={item.kind}
        title={<bdi>{item.name}</bdi>}
        subtitle={t(labels[item.kind])}
        expanded={opened === id}
        toggle={() => setOpened(opened === id ? "" : id)}
        status={
          <Badge tone={schedule ? "neutral" : advice?.action === "promote" ? "success" : "warning"}>
            {t(advice ? hint : expired ? "models.assets.expired" : "models.assets.review")}
          </Badge>
        }
      >
        {schedule && <p>{t("models.mine.flowDisabledNote")}</p>}
        {advice && !schedule && (
          <>
            <div className="md-buttons">
              {advice.action === "promote" && submit(item.id)}
              {advice.action === "update" && item.kind === "skill" && (
                <Button size="sm" icon={ExternalLink} href="#/flows/skills">
                  {t("models.assets.skill")}
                </Button>
              )}
              <Button size="sm" variant="outlined" disabled={busy} onClick={() => void confirm(item)}>
                {t("models.assets.keepUsing")}
              </Button>
              {advice.action === "retire" && (
                <Button size="sm" disabled={busy} onClick={() => void confirm(item, undefined, "retire")}>
                  {t("models.releases.assetRetire")}
                </Button>
              )}
            </div>
          </>
        )}
        {issue && issue !== "policy" && (
          <p>
            {t(
              issue === "department"
                ? "models.assets.transferred"
                : issue === "project"
                  ? "models.assets.project"
                  : "models.assets.unverified",
            )}
          </p>
        )}
        {rule?.needsReview && (
          <p>
            <bdi>{rule.template ?? t("models.state.unavailable")}</bdi> · v{rule.expected}
            {rule.current !== undefined && rule.current !== rule.expected && <> → v{rule.current}</>}
          </p>
        )}
        {item.dependencies.map((edge, index) => {
          const source = edge.source && lookup.get(key(edge.source));
          const review = edge.changed || edge.resultConflict;
          if (source && !review && !edge.blocked) return null;
          const document = source?.kind === "knowledge" && !source.id.startsWith("ontology:");
          return (
            <div className="md-source" key={source ? key(source) : index}>
              <Link size={20} aria-hidden />
              <div className="md-line-body">
                <span className="md-caption">
                  {t(
                    edge.resultConflict
                      ? "models.assets.resultConflict"
                      : edge.changed
                        ? "models.assets.changedSource"
                        : "models.assets.depends",
                  )}
                </span>
                {!source ? (
                  t("models.state.unavailable")
                ) : document ? (
                  <a href={"#/file/" + encodeURIComponent(source.id)} target="_blank" rel="noopener noreferrer">
                    <bdi>{source.name}</bdi>
                  </a>
                ) : (
                  <bdi>{source.name}</bdi>
                )}
                {document && edge.changed && /^\d{1,8}$/.test(source.revision) && (
                  <>
                    {" "}
                    · {/^\d{1,8}$/.test(edge.revision ?? "") && <>v{edge.revision} → </>}v{source.revision}
                  </>
                )}
              </div>
              {source && review && !edge.blocked && (item.mine || item.canManage) && (
                <Button size="sm" variant="outlined" disabled={busy} onClick={() => void confirm(item, source)}>
                  {t("models.assets.confirm")}
                </Button>
              )}
            </div>
          );
        })}
        {expired && item.mine && item.term?.validUntil && (
          <div className="md-buttons">
            {displayDate(item.term.validUntil, locale, { dateStyle: "medium", timeStyle: "short" })}
            <Button size="sm" disabled={busy} onClick={() => void confirm(item)}>
              {t("models.assets.restore")}
            </Button>
          </div>
        )}
        {item.kind === "flow" && (
          <div className="md-buttons">
            <Button size="sm" icon={ExternalLink} href={"#/flows/f/" + encodeURIComponent(item.id)}>
              {t("models.mine.openFlowEditor")}
            </Button>
            {schedule && (
              <Button size="sm" disabled={busy} onClick={() => void confirm(item)}>
                {t("models.feedback.dismissCandidate")}
              </Button>
            )}
          </div>
        )}
      </LearningRow>
    );
    return [{ category, row }];
  });
  return {
    rows,
    error,
  };
}
