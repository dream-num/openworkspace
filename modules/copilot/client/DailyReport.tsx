import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { displayTimeZone } from "@open-workspace/client-core/localization";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { RecipientPicker } from "@open-workspace/client-core/people/RecipientPicker";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Dialog } from "@open-workspace/client-core/ui/Dialog";
import { MessageSquareText } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { Select } from "@open-workspace/client-core/ui/Select";
import { TextField } from "@open-workspace/client-core/ui/TextField";
import { usePendingAction } from "@open-workspace/client-core/ui/usePendingAction";
import { dailyReportFrequencies, dailyReportSources } from "@open-workspace/copilot-contracts";
import type { DailyReportFrequency, DailyReportSource, DailyReportView } from "@open-workspace/copilot-contracts";
import { isTimeZone } from "@open-workspace/intl/context";
import { calendarDays, intlZoneRules } from "@open-workspace/intl/time";
import { useEffect, useId, useRef, useState } from "react";

export function DailyReport() {
  const t = useT();
  const id = useId();
  const [current, setCurrent] = useState<DailyReportView>();
  const [attempt, setAttempt] = useState(0);
  const [mode, setMode] = useState<"view" | "edit" | "review">("view");
  const [recipient, setRecipient] = useState<{ id: string; name: string; picture?: string }>();
  const [source, setSource] = useState<DailyReportSource>("completedTasks"),
    [time, setTime] = useState("18:00");
  const [frequency, setFrequency] = useState<DailyReportFrequency>("daily");
  const [zone, setZone] = useState(displayTimeZone),
    [through, setThrough] = useState("");
  const [zones] = useState(() => intlZoneRules.zones());
  const zoneInput = useRef<HTMLInputElement>(null);
  const actions = usePendingAction();
  const [error, setError] = useState("");
  useEffect(() => {
    let active = true;
    void callCapability<DailyReportView>("copilot.dailyreport.get").then(
      (view) => {
        if (active) setCurrent(view);
      },
      (problem) => {
        if (active) setError(problem instanceof Error ? problem.message : String(problem));
      },
    );
    return () => {
      active = false;
    };
  }, [attempt]);
  if (!current)
    return error ? (
      <div className="ag-setting" role="alert">
        <p className="cp-error">{error}</p>
        <Button
          onClick={() => {
            setError("");
            setAttempt(attempt + 1);
          }}
        >
          {t("workspace.tryAgain")}
        </Button>
      </div>
    ) : (
      <LoadingBar label={t("copilot.daily.title")} />
    );
  const rule = current.rule;
  const sourceName = (value: DailyReportSource) =>
    t(value === "calendar" ? "copilot.daily.calendar" : "copilot.daily.completedTasks");
  const frequencyName = (value?: DailyReportFrequency) =>
    t(value === "workingDays" ? "copilot.daily.workingDays" : "copilot.daily.everyDay");
  function edit() {
    setRecipient(rule ? { id: rule.recipient, name: rule.recipientName } : undefined);
    setFrequency(rule?.frequency ?? "daily");
    setSource(rule?.source ?? "completedTasks");
    setTime(rule?.time ?? "18:00");
    setZone(rule?.timeZone ?? displayTimeZone());
    setThrough(rule?.through ?? "");
    setError("");
    setMode("edit");
  }
  function close() {
    if (actions.pending) return;
    setMode("view");
    setError("");
  }
  async function submit(revoke = false) {
    if (!current || (!revoke && !recipient)) return;
    setError("");
    try {
      const next = revoke
        ? await callCapability<DailyReportView>("copilot.dailyreport.revoke", { expectedVersion: current.version })
        : await callCapability<DailyReportView>("copilot.dailyreport.confirm", {
            expectedVersion: current.version,
            recipient: recipient!.id,
            source,
            frequency,
            time,
            timeZone: zone,
            through,
          });
      setCurrent(next);
      setMode("view");
    } catch (problem) {
      setError(problem instanceof Error ? problem.message : String(problem));
    }
  }
  const editing = mode === "edit";
  const validZone = editing && isTimeZone(zone);
  return (
    <fieldset className="ow-group ag-setting ag-daily" aria-labelledby={id}>
      <div className="ag-setting-row">
        <div>
          <h3 id={id}>
            <MessageSquareText size={20} aria-hidden />
            {t("copilot.daily.title")}
          </h3>
          {rule ? (
            <p>
              {current.expired && <strong>{t("copilot.daily.expired")} </strong>}
              {t("copilot.daily.summary", {
                person: rule.recipientName,
                source: sourceName(rule.source),
                frequency: frequencyName(rule.frequency),
                time: rule.time,
                zone: rule.timeZone,
                date: rule.through,
              })}
            </p>
          ) : (
            <p>{t("copilot.daily.lead")}</p>
          )}
        </div>
        <div className="ag-buttons">
          {rule && (
            <Button {...actions.button("stop")} onClick={() => void actions.run("stop", () => submit(true))}>
              {t("copilot.daily.stop")}
            </Button>
          )}
          <Button variant="outlined" disabled={!!actions.pending} onClick={edit}>
            {t(rule ? "copilot.daily.edit" : "copilot.daily.set")}
          </Button>
        </div>
      </div>
      {mode === "view" && error && (
        <p role="alert" className="cp-error">
          {error}
        </p>
      )}
      <Dialog
        open={mode !== "view"}
        onOpenChange={(open) => {
          if (!open) close();
        }}
        className="ag-daily-dialog"
        title={t(editing ? "copilot.daily.title" : "copilot.daily.review")}
        description={t("copilot.daily.disclosure")}
        closeLabel={actions.pending ? undefined : t("copilot.close")}
        actions={
          editing ? (
            <>
              <Button onClick={close}>{t("copilot.daily.cancel")}</Button>
              <Button
                variant="filled"
                form={id + "-form"}
                type="submit"
                disabled={!recipient || !through || !time || !zone}
              >
                {t("copilot.daily.review")}
              </Button>
            </>
          ) : (
            <>
              <Button
                disabled={!!actions.pending}
                onClick={() => {
                  setError("");
                  setMode("edit");
                }}
              >
                {t("copilot.daily.edit")}
              </Button>
              <Button variant="filled" {...actions.click("confirm", submit)}>
                {t("copilot.daily.confirm")}
              </Button>
            </>
          )
        }
      >
        {editing ? (
          <form
            id={id + "-form"}
            className="ag-daily-form"
            onSubmit={(event) => {
              event.preventDefault();
              if (!validZone) {
                setError(t("copilot.daily.invalidZone"));
                zoneInput.current?.focus();
                return;
              }
              if (recipient) {
                setError("");
                setMode("review");
              }
            }}
          >
            <div className="ow-ui-field">
              <label className="ow-ui-field-label" htmlFor={id + "-recipient"}>
                {t("copilot.daily.recipient")}
              </label>
              <RecipientPicker
                inputId={id + "-recipient"}
                label={t("copilot.daily.recipient")}
                placeholder={t("copilot.daily.search")}
                kinds={["member"]}
                chosen={recipient ? [{ ...recipient, kind: "member" }] : []}
                onRemove={() => setRecipient(undefined)}
                onPick={(person) => {
                  if (person.id && !person.external)
                    setRecipient({ id: person.id, name: person.name, picture: person.picture });
                }}
              />
            </div>
            <Select
              label={t("copilot.daily.source")}
              value={source}
              onChange={(event) => setSource(event.target.value as DailyReportSource)}
            >
              {dailyReportSources.map((value) => (
                <option key={value} value={value}>
                  {sourceName(value)}
                </option>
              ))}
            </Select>
            <div className="ag-field-grid">
              <Select
                label={t("copilot.daily.frequency")}
                value={frequency}
                onChange={(event) => setFrequency(event.target.value as DailyReportFrequency)}
              >
                {dailyReportFrequencies.map((value) => (
                  <option key={value} value={value}>
                    {frequencyName(value)}
                  </option>
                ))}
              </Select>
              <TextField
                label={t("copilot.daily.time")}
                type="time"
                value={time}
                onChange={(event) => setTime(event.target.value)}
                required
              />
              <TextField
                label={t("copilot.daily.zone")}
                inputRef={zoneInput}
                errorSide="top"
                value={zone}
                list={id + "-zones"}
                maxLength={64}
                required
                error={error}
                onChange={(event) => {
                  setZone(event.target.value);
                  setError("");
                }}
              />
              <TextField
                label={t("copilot.daily.through")}
                type="date"
                value={through}
                min={validZone ? calendarDays(zone).today : undefined}
                onChange={(event) => setThrough(event.target.value)}
                required
              />
            </div>
            <datalist id={id + "-zones"}>
              {zones.map((value) => (
                <option key={value} value={value}>
                  {value}
                </option>
              ))}
            </datalist>
          </form>
        ) : (
          recipient && (
            <>
              <dl className="ag-review">
                <dt>{t("copilot.daily.recipient")}</dt>
                <dd>
                  <PersonChip {...recipient} />
                </dd>
                <dt>{t("copilot.daily.source")}</dt>
                <dd>{sourceName(source)}</dd>
                <dt>{t("copilot.daily.frequency")}</dt>
                <dd>{frequencyName(frequency)}</dd>
                <dt>{t("copilot.daily.time")}</dt>
                <dd>
                  {time} ({zone})
                </dd>
                <dt>{t("copilot.daily.through")}</dt>
                <dd>{through}</dd>
              </dl>
              {error && (
                <p role="alert" className="cp-error">
                  {error}
                </p>
              )}
            </>
          )
        )}
      </Dialog>
    </fieldset>
  );
}
