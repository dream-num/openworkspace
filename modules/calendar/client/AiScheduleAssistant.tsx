import { AgentEntryMark } from "@open-workspace/client-core/AgentEntryMark";
import { useT } from "@open-workspace/client-core/i18n";
import { useFormatLocale } from "@open-workspace/client-core/localization";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { usePendingAction } from "@open-workspace/client-core/ui/usePendingAction";
import type { PlainDate, TimeZoneId } from "@open-workspace/core/localization";
import { useState } from "react";
import { calendarApi } from "./api";
import type { AiScheduleResult, AiScheduleSuggestion } from "./api";

export function AiScheduleAssistant({
  attendees,
  date,
  timeZone,
  durationMinutes,
  preferredStart,
  excludeEventId,
  onApply,
}: {
  attendees: string[];
  date: PlainDate;
  timeZone: TimeZoneId;
  durationMinutes: number;
  preferredStart?: string;
  excludeEventId?: string;
  onApply: (suggestion: AiScheduleSuggestion, draftTitle?: string) => void;
}) {
  const t = useT();
  const locale = useFormatLocale();
  const [prompt, setPrompt] = useState("");
  const [needRoom, setNeedRoom] = useState(false);
  const actions = usePendingAction();
  const busy = !!actions.pending;
  const [result, setResult] = useState<AiScheduleResult>();
  const [error, setError] = useState<string>();

  const ask = async () => {
    setError(undefined);
    setResult(undefined);
    try {
      const answer = await calendarApi.aiSchedule({
        ...(prompt.trim() ? { prompt: prompt.trim() } : {}),
        ...(attendees.length ? { attendees } : {}),
        date,
        days: 3,
        timeZone,
        durationMinutes: Math.max(15, Math.min(480, durationMinutes || 30)),
        ...(preferredStart ? { preferredStart } : {}),
        maxSuggestions: 3,
        needRoom,
        ...(excludeEventId ? { excludeEventId } : {}),
      });
      setResult(answer);
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    }
  };

  const fmt = new Intl.DateTimeFormat(locale, {
    timeZone,
    month: "short",
    day: "numeric",
    hour: "numeric",
    minute: "2-digit",
    timeZoneName: "short",
  });

  return (
    <div className="cal-ai-box" data-testid="ai-schedule-assistant">
      <div className="cal-ai-head">
        <AgentEntryMark size={16} />
        <span>{t("calendar.ai.title")}</span>
      </div>
      <div className="cal-ai-controls">
        <input
          type="text"
          aria-label={t("calendar.ai.promptLabel")}
          placeholder={t("calendar.ai.promptPlaceholder")}
          value={prompt}
          disabled={busy}
          onChange={(e) => setPrompt(e.target.value)}
        />
        <label className="cal-check">
          <Checkbox checked={needRoom} disabled={busy} onChange={(e) => setNeedRoom(e.target.checked)} />
          <span>{t("calendar.ai.needRoom")}</span>
        </label>
        <button
          type="button"
          className="cal-tonal"
          {...actions.button("suggest", false, t("calendar.checkingTime"))}
          onClick={() => void actions.run("suggest", ask)}
        >
          {t("calendar.ai.findSlots")}
        </button>
      </div>
      {error && (
        <p className="cal-problem" role="alert">
          {error}
        </p>
      )}
      {result?.state === "noCommonTime" && (
        <p className="cal-muted">
          <output>{t("calendar.noJointOpening")}</output>
        </p>
      )}
      {result?.state === "unavailable" && (
        <p className="cal-muted">
          <output>{t("calendar.noAvailability")}</output>
        </p>
      )}
      {result?.state === "suggested" && result.suggestions.length > 0 && (
        <ul className="cal-ai-suggestions" aria-label={t("calendar.ai.suggestions")}>
          {result.suggestions.map((slot) => (
            <li key={slot.start} className="cal-ai-slot">
              <div className="cal-ai-slot-info">
                <strong>
                  {fmt.format(new Date(slot.start))} – {fmt.format(new Date(slot.end))}
                </strong>
                <span>{slot.reason}</span>
                {slot.room && (
                  <span className="cal-muted">
                    {t("calendar.ai.roomRecommended", { name: slot.room.name, building: slot.room.buildingName ?? "" })}
                  </span>
                )}
              </div>
              <button type="button" className="cal-text-button" onClick={() => onApply(slot, result.draft?.title)}>
                {t("calendar.ai.useSlot")}
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
