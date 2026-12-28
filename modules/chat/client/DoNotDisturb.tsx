import { DEFAULT_NOTIFICATION_PAUSE_MINUTES } from "@open-workspace/chat-contracts";
import { DoNotDisturbDialog as PauseDialog } from "@open-workspace/client-core/ui/DoNotDisturb";
import { chatApi } from "./api";

export { DoNotDisturbEntry } from "@open-workspace/client-core/ui/DoNotDisturb";

/** Chat can also run without the workspace notifications module. */
export function DoNotDisturbDialog({
  until,
  durations = DEFAULT_NOTIFICATION_PAUSE_MINUTES,
  onClose,
  onSaved,
}: {
  until: number | null;
  durations?: readonly number[];
  onClose(): void;
  onSaved(until: number | null): void;
}) {
  return (
    <PauseDialog
      until={until}
      durations={durations}
      onClose={onClose}
      onSave={async (pausedUntil) => onSaved((await chatApi.preference({ pausedUntil })).pausedUntil)}
    />
  );
}
