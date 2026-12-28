import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { useEffect, useState } from "react";
import { LearningMark } from "./LearningRows";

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
  const number = Intl.NumberFormat(useLocale());
  const rows = result?.assetUsage;
  const hasFlows = !!(rows?.weekly || rows?.approval);
  const columns = [
    t("models.assets.flowType"),
    t("models.state.draft"),
    t("models.assets.enabled"),
    t("models.assets.first"),
    t("models.assets.days"),
    t("models.assets.weeks"),
    t("models.assets.outcome"),
  ];
  function progress(label: string, count?: number, total?: number) {
    if (count === undefined || !total) return "—";
    return (
      <div className="md-outcomes-rate">
        <bdi dir="ltr">
          {number.format(count)}
          <span> / {number.format(total)}</span>
        </bdi>
        <progress aria-label={t(label, { count, total })} value={count} max={total} />
      </div>
    );
  }
  return (
    <section className="ad-card md-learning-card md-outcomes" aria-label={t("models.assets.activityTitle")}>
      <div className="md-outcomes-head">
        <h2>{t("models.assets.activityTitle")}</h2>
        {result && (
          <span className="md-outcomes-scope">
            {t(result.reportScope === "department" ? "models.assets.departmentScope" : "models.learning.scopeOrg")}
            {!result.suppressed && (
              <>
                {" "}
                · {t("models.learning.headcount")} {number.format(result.headcount)}
              </>
            )}
          </span>
        )}
      </div>
      {failure && (
        <p className="ad-error" role="alert">
          {failure}
        </p>
      )}
      {!failure && !result && <LoadingBar label={t("models.loading")} />}
      {result?.suppressed ? (
        <p className="md-hint">{t("models.learning.fewerThanPeople", { count: result.minimumGroupSize })}</p>
      ) : (
        rows && (
          <>
            {hasFlows && (
              <table className="md-outcomes-table">
                <thead>
                  <tr>
                    {columns.map((text) => (
                      <th scope="col" key={text}>
                        {text}
                      </th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {(["weekly", "approval"] as const).map((kind) => {
                    const row = rows[kind];
                    if (!row) return null;
                    return (
                      <tr key={kind}>
                        <th scope="row">
                          <span className="md-outcomes-kind">
                            <LearningMark kind={kind} />
                            {t(kind === "weekly" ? "models.assets.recurring" : "models.assets.approval")}
                          </span>
                        </th>
                        <td data-label={columns[1]}>
                          <div>
                            {number.format(row.drafts)}
                            {!!row.idleDrafts && (
                              <div className="md-outcomes-idle">
                                {t("models.assets.idle", { count: row.idleDrafts })}
                              </div>
                            )}
                          </div>
                        </td>
                        <td data-label={columns[2]}>{number.format(row.enabled)}</td>
                        <td data-label={columns[3]}>
                          {progress("models.assets.started", row.started, row.measurable)}
                        </td>
                        <td data-label={columns[4]}>{row.reused === undefined ? "—" : number.format(row.reused)}</td>
                        <td data-label={columns[5]}>
                          {progress("models.assets.sustainedReuse", row.sustained, row.mature)}
                        </td>
                        <td data-label={columns[6]}>
                          {row.observed && row.used !== undefined
                            ? t(kind === "weekly" ? "models.assets.opened" : "models.assets.applied", {
                                count: row.used,
                                total: row.observed,
                              })
                            : "—"}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            )}
            {rows.edits ? (
              <div className="md-outcomes-edits">
                <span className="md-outcomes-kind">
                  <LearningMark kind="skill" />
                  {t("models.assets.skill")}
                </span>
                <span>{t("models.assets.editTrend", rows.edits)}</span>
              </div>
            ) : (
              !hasFlows && <p className="md-hint">{t("models.assets.noActivity")}</p>
            )}
          </>
        )
      )}
    </section>
  );
}
