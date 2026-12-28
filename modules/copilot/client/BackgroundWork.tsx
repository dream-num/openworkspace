import { useSession } from "@open-workspace/client-core/account";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { Button } from "@open-workspace/client-core/ui/Button";
import { ChevronRight, ListChecks, ProgressActivity, StopCircle } from "@open-workspace/client-core/ui/icons";
import { usePendingAction } from "@open-workspace/client-core/ui/usePendingAction";
import { useState } from "react";
import { useWorkStatus } from "./work-store";

/** Keep one way to the task page above the conversation. A running task takes the shortcut's place. */
export function BackgroundWork({ onOpen }: { onOpen(): void }) {
  const t = useT();
  const workspace = useSession()?.principal?.workspace;
  const work = useWorkStatus();
  const { status } = work;
  if (!workspace || workspace.role === "guest" || !status) return null;
  if (status.current.length) return <WorkSummary {...work} onOpen={onOpen} />;
  if (!status.proactive.on && !status.waiting) return null;
  return (
    <Button
      className="ag-shortcut"
      icon={ListChecks}
      href={status.waiting ? "#/copilot/approvals" : "#/copilot/tasks"}
      onClick={onOpen}
    >
      {t(status.waiting ? "copilot.nav.approvals" : "copilot.nav.tasks")}
      {status.waiting > 0 && <span className="ag-count">{t("copilot.nav.waiting", { count: status.waiting })}</span>}
      <ChevronRight size={18} className="ow-mirror" aria-hidden />
    </Button>
  );
}

export function WorkSummary({
  status,
  load,
  href = "#/copilot/tasks",
  onOpen,
}: ReturnType<typeof useWorkStatus> & { href?: string; onOpen?(): void }) {
  const t = useT();
  const actions = usePendingAction();
  const [error, setError] = useState("");
  if (!status || !status.current.length) return null;
  const stop = async () => {
    setError("");
    try {
      await callCapability("copilot.agent.stop");
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    }
    await load();
  };
  return (
    <div className="ag-background" role="status">
      <ProgressActivity size={18} className="cp-spin" />
      <a className="ag-background-text" href={href} onClick={onOpen}>
        {t("copilot.work.background", { name: status.agent.name, work: status.current[0].prompt })}
      </a>
      <button
        type="button"
        className="cp-icon"
        aria-label={t("copilot.work.stop")}
        title={t("copilot.work.stopEffect")}
        {...actions.button("stop")}
        onClick={() => void actions.run("stop", stop)}
      >
        <StopCircle size={20} />
      </button>
      {error && <span role="alert">{error}</span>}
    </div>
  );
}
