import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { useEffect, useState } from "react";

interface Usage {
  reportScope: "organization" | "department";
  headcount: number;
  suppressed: boolean;
  minimumGroupSize: number;
  assetUsage: {
    weekly?: FlowCounts;
    approval?: FlowCounts;
    edits?: { compared: number; reduced: number; increased: number };
  };
}
interface FlowCounts {
  drafts: number;
  idleDrafts?: number;
  enabled: number;
  started?: number;
  measurable?: number;
  reused?: number;
  sustained?: number;
  mature?: number;
  used?: number;
  observed?: number;
}

export function AssetUsage() {
  const t = useT();
  const [result, setResult] = useState<Usage>();
  const [failure, setFailure] = useState("");
  useEffect(
    () =>
      scheduleLoad(() => {
        let active = true;
        void callCapability<Usage>("models.learning.stats", { assetUsageOnly: true })
          .then((data) => {
            if (active) setResult(data);
          })
          .catch((error) => {
            if (active) setFailure(errorText(error));
          });
        return () => {
          active = false;
        };
      }),
    [],
  );
  return (
    <section className="ad-card md-learning-card" aria-label={t("models.assets.activityTitle")}>
      <h2>{t("models.assets.activityTitle")}</h2>
      {failure && (
        <p className="ad-error" role="alert">
          {failure}
        </p>
      )}
      {!failure && !result && <LoadingBar label={t("models.loading")} />}
      {result && (
        <>
          <p className="md-sub">
            {t(result.reportScope === "department" ? "models.assets.departmentScope" : "models.learning.scopeOrg")}
            {!result.suppressed && (
              <>
                {" "}
                {"\u00b7"} {t("models.learning.headcount")} {result.headcount}
              </>
            )}
          </p>
          {result.suppressed ? (
            <p className="md-hint">{t("models.learning.fewerThanPeople", { count: result.minimumGroupSize })}</p>
          ) : (
            <table className="ad-table md-table">
              <tbody>
                {(["weekly", "approval"] as const).map((kind) => {
                  const row = result.assetUsage[kind];
                  if (!row) return null;
                  return (
                    <tr key={kind}>
                      <th scope="row">{t(kind === "weekly" ? "models.assets.recurring" : "models.assets.approval")}</th>
                      <td>
                        {t("models.assets.flowInventory", { drafts: row.drafts, enabled: row.enabled })}
                        {!!row.idleDrafts && (
                          <div className="md-hint">{t("models.assets.idle", { count: row.idleDrafts })}</div>
                        )}
                      </td>
                      <td>
                        {!!row.measurable && row.started !== undefined && (
                          <div>{t("models.assets.started", { count: row.started, total: row.measurable })}</div>
                        )}
                        {row.reused !== undefined && <div>{t("models.assets.reused", { count: row.reused })}</div>}
                        {!!row.mature && row.sustained !== undefined && (
                          <div>{t("models.assets.sustainedReuse", { count: row.sustained, total: row.mature })}</div>
                        )}
                        {!!row.observed && (
                          <div>
                            {t(kind === "weekly" ? "models.assets.opened" : "models.assets.applied", {
                              count: row.used ?? 0,
                              total: row.observed,
                            })}
                          </div>
                        )}
                      </td>
                    </tr>
                  );
                })}
                {result.assetUsage.edits && (
                  <tr>
                    <th scope="row">{t("models.assets.skill")}</th>
                    <td colSpan={2}>{t("models.assets.editTrend", result.assetUsage.edits)}</td>
                  </tr>
                )}
              </tbody>
            </table>
          )}
        </>
      )}
    </section>
  );
}
