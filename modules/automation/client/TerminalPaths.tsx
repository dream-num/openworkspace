import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { Badge } from "@open-workspace/client-core/ui/Badge";
import { Button } from "@open-workspace/client-core/ui/Button";
import { usePendingAction } from "@open-workspace/client-core/ui/usePendingAction";
import type { ApprovalRoutePreview } from "@open-workspace/core/approvals";
import { useState } from "react";
import type { TerminalPath } from "./terminal-paths";

export function pathTitle(path: TerminalPath, t: ReturnType<typeof useT>) {
  return path.approval?.conditions.join(" ∧ ") ?? path.when ?? t("flows.condition.fallback");
}

export function stageSummary(path: TerminalPath, t: ReturnType<typeof useT>) {
  if (path.review) return t("flows.paths.review");
  return (
    path.approval?.stages
      .map((s) =>
        s.mode === "all"
          ? s.count
            ? t("flows.paths.parallel", { count: s.count })
            : t("flows.paths.all")
          : t("flows.paths.any"),
      )
      .join(" → ") ?? path.target.name
  );
}

function Example({ approval }: { approval: NonNullable<TerminalPath["approval"]> }) {
  const t = useT();
  const pending = usePendingAction();
  const [result, setResult] = useState<ApprovalRoutePreview | "changed" | "failed">();
  const { templateId, formValues } = approval;
  const preview = () =>
    pending.run("preview", async () => {
      setResult(undefined);
      try {
        const route = await callCapability<ApprovalRoutePreview>("approvals.request.preview", {
          templateId,
          formValues,
        });
        setResult(approval.matches(route) ? route : "changed");
      } catch {
        setResult("failed");
      }
    });
  return (
    <>
      <p>
        {t("flows.paths.example", {
          values: Object.entries(formValues)
            .map(([key, value]) => key + " = " + value)
            .join(", "),
        })}
      </p>
      <Button variant="tonal" size="sm" {...pending.button("preview")} onClick={preview}>
        {t("flows.paths.preview")}
      </Button>
      {result && (
        <output>
          {typeof result === "string" ? (
            result === "changed" ? (
              t("flows.paths.changed")
            ) : (
              t("flows.paths.failed")
            )
          ) : (
            <>
              <ol className="fl-reviewers">
                {result.steps.map((step) => (
                  <li key={step.stepOrder}>
                    <strong>{step.label}</strong>
                    {step.approvers.map((p) => (
                      <PersonChip key={p.userId} id={p.userId} name={p.name} />
                    ))}
                  </li>
                ))}
              </ol>
              {result.copyTo.length > 0 && (
                <div className="fl-reviewers">
                  {t("flows.paths.copy", { names: "" })}
                  {result.copyTo.map((p) => (
                    <PersonChip key={p.userId} id={p.userId} name={p.name} />
                  ))}
                </div>
              )}
              {result.warnings.map((warning, i) => (
                <p key={i}>{warning}</p>
              ))}
            </>
          )}
        </output>
      )}
    </>
  );
}

export function TerminalPathList({ paths }: { paths: TerminalPath[] }) {
  const t = useT();
  return (
    <div className="fl-terminal-list">
      <p>{t("flows.condition.first", { count: paths.length })}</p>
      {paths.some((path) => path.approval) && <p>{t("flows.paths.effect")}</p>}
      {paths.map((path, index) => (
        <section key={path.name}>
          <div className="fl-path-title">
            <Badge tone={path.review ? "warning" : "primary"}>{index + 1}</Badge>
            <strong>{pathTitle(path, t)}</strong>
          </div>
          <p>{stageSummary(path, t)}</p>
          {path.approval && (
            <Example key={JSON.stringify([path.approval.templateId, path.when])} approval={path.approval} />
          )}
          {path.when && (
            <details>
              <summary>{t("flows.paths.guard")}</summary>
              <code>{path.when}</code>
            </details>
          )}
        </section>
      ))}
    </div>
  );
}
