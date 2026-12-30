import { DEFAULT_HISTORY_OFF_EXPIRY_HOURS, defaultEphemeralPolicy } from "@open-workspace/chat-contracts";
import type {
  ChatPolicyView,
  EphemeralPolicy,
  ExternalPolicy,
  FileSharingPolicy,
  HistoryDefault,
  HistoryToggleRole,
  MessageTakeBackMode,
  RetentionSweepResult,
  ThirdPartyAppsPolicy,
} from "@open-workspace/chat-contracts";
import { useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { Select, SelectControl } from "@open-workspace/client-core/ui/Select";
import { inIntegerRange, IntegerField } from "@open-workspace/client-core/ui/TextField";
import { useId, useCallback, useEffect, useState } from "react";
import type { FormEvent } from "react";
import { chatApi } from "./api";

/*
 * Admin › Apps › Chat policy controls (BP33; CHT-BP-001 to CHT-BP-010).
 * Manages history defaults & lock, automatic message expiry through RETENTION_PORT,
 * auto-accept invitations, external messaging & spaces, file sharing limits, and third-party Chat apps.
 */

type RecallWindowUnit = "minutes" | "hours" | "days";

function unitMinutes(unit: RecallWindowUnit): number {
  return unit === "days" ? 1440 : unit === "hours" ? 60 : 1;
}

function splitRecallWindow(minutes: number): { amount: number; unit: RecallWindowUnit } {
  if (minutes >= 2880 && minutes % 1440 === 0) return { amount: minutes / 1440, unit: "days" };
  if (minutes >= 60 && minutes % 60 === 0) return { amount: minutes / 60, unit: "hours" };
  return { amount: minutes, unit: "minutes" };
}

// Invalid or unfinished bounds must not produce contradictory instructions on the other fields.
function timerBounds(minimum: number, maximum: number, floor: number, minLimit: number) {
  const min = inIntegerRange(minimum, floor, minLimit) ? minimum : floor;
  const max = inIntegerRange(maximum, min, 2592000) ? maximum : 2592000;
  return {
    minimum: { min: floor, max: minLimit },
    maximum: { min, max: 2592000 },
    default: { min, max },
  };
}

export function ChatPolicyPanel() {
  const controlId = useId();
  const t = useT();
  const [policy, setPolicy] = useState<ChatPolicyView>();
  const [historyDefault, setHistoryDefault] = useState<HistoryDefault>("on");
  const [historyDefaultLocked, setHistoryDefaultLocked] = useState(false);
  const [historyToggleAllowedBy, setHistoryToggleAllowedBy] = useState<HistoryToggleRole>("participants");
  const [historyOffExpiryHours, setHistoryOffExpiryHours] = useState(DEFAULT_HISTORY_OFF_EXPIRY_HOURS);
  const [messageExpiryDays, setMessageExpiryDays] = useState(0);
  const [emojiUploads, setEmojiUploads] = useState(false);
  const [emojiReview, setEmojiReview] = useState(true);
  const [autoAcceptInvitations, setAutoAcceptInvitations] = useState(true);
  const [externalMessaging, setExternalMessaging] = useState<ExternalPolicy>("anyone");
  const [externalSpaces, setExternalSpaces] = useState<ExternalPolicy>("anyone");
  const [fileSharing, setFileSharing] = useState<FileSharingPolicy>("all");
  const [externalFileSharing, setExternalFileSharing] = useState(true);
  const [thirdPartyApps, setThirdPartyApps] = useState<ThirdPartyAppsPolicy>("allowed");
  const [allowlistText, setAllowlistText] = useState("");
  const [messageTakeBack, setMessageTakeBack] = useState<MessageTakeBackMode>("remove");
  const [recallWindowAmount, setRecallWindowAmount] = useState(24);
  const [recallWindowUnit, setRecallWindowUnit] = useState<RecallWindowUnit>("hours");
  const [recallReedit, setRecallReedit] = useState(true);
  const [recallReeditMinutes, setRecallReeditMinutes] = useState(5);
  const [messageEditEnabled, setMessageEditEnabled] = useState(true);
  const [messageEditWindowMinutes, setMessageEditWindowMinutes] = useState(0);
  const [messageDeleteEnabled, setMessageDeleteEnabled] = useState(true);
  const [messageDeleteWindowMinutes, setMessageDeleteWindowMinutes] = useState(0);
  const [ephemeral, setEphemeral] = useState<EphemeralPolicy>(() => ({ ...defaultEphemeralPolicy }));
  const [linkCardsWorkspace, setLinkCardsWorkspace] = useState(true);
  const [readReceipts, setReadReceipts] = useState<ChatPolicyView["readReceipts"]>("personal");
  const [outsideLinkPreviews, setOutsideLinkPreviews] = useState(true);
  const [outsideLinkPreviewsWithGuests, setOutsideLinkPreviewsWithGuests] = useState(true);
  const [blockedDomainsText, setBlockedDomainsText] = useState("");
  const [allowedDomainsText, setAllowedDomainsText] = useState("");
  const [linkPreviewCacheMinutes, setLinkPreviewCacheMinutes] = useState(60);
  const [saving, setSaving] = useState(false);
  const [sweeping, setSweeping] = useState(false);
  const [confirmingSweep, setConfirmingSweep] = useState(false);
  const [saved, setSaved] = useState("");
  const [sweepResult, setSweepResult] = useState<RetentionSweepResult>();
  const [error, setError] = useState("");

  const apply = useCallback((loaded: ChatPolicyView) => {
    setPolicy(loaded);
    setHistoryDefault(loaded.historyDefault);
    setHistoryDefaultLocked(loaded.historyDefaultLocked);
    setHistoryToggleAllowedBy(loaded.historyToggleAllowedBy ?? "participants");
    setHistoryOffExpiryHours(loaded.historyOffExpiryHours ?? DEFAULT_HISTORY_OFF_EXPIRY_HOURS);
    setMessageExpiryDays(loaded.messageExpiryDays);
    setEmojiUploads(loaded.emojiUploads);
    setEmojiReview(loaded.emojiReview);
    setAutoAcceptInvitations(loaded.autoAcceptInvitations);
    setExternalMessaging(loaded.externalMessaging);
    setExternalSpaces(loaded.externalSpaces);
    setFileSharing(loaded.fileSharing);
    setExternalFileSharing(loaded.externalFileSharing);
    setThirdPartyApps(loaded.thirdPartyApps);
    setAllowlistText(loaded.thirdPartyAppsAllowlist.join(", "));
    setMessageTakeBack(loaded.messageTakeBack);
    const split = splitRecallWindow(loaded.recallWindowMinutes);
    setRecallWindowAmount(split.amount);
    setRecallWindowUnit(split.unit);
    setRecallReedit(loaded.recallReedit);
    setRecallReeditMinutes(loaded.recallReeditMinutes);
    setMessageEditEnabled(loaded.messageEditEnabled ?? true);
    setMessageEditWindowMinutes(loaded.messageEditWindowMinutes ?? 0);
    setMessageDeleteEnabled(loaded.messageDeleteEnabled ?? true);
    setMessageDeleteWindowMinutes(loaded.messageDeleteWindowMinutes ?? 0);
    setEphemeral(loaded.ephemeral ? { ...loaded.ephemeral } : { ...defaultEphemeralPolicy });
    setLinkCardsWorkspace(loaded.linkCardsWorkspace);
    setReadReceipts(loaded.readReceipts);
    setOutsideLinkPreviews(loaded.outsideLinkPreviews);
    setOutsideLinkPreviewsWithGuests(loaded.outsideLinkPreviewsWithGuests);
    setBlockedDomainsText(loaded.linkPreviewBlockedDomains.join(", "));
    setAllowedDomainsText(loaded.linkPreviewAllowedDomains.join(", "));
    setLinkPreviewCacheMinutes(loaded.linkPreviewCacheMinutes);
  }, []);

  const read = timerBounds(ephemeral.minReadSeconds, ephemeral.maxReadSeconds, 5, 604800);
  const unread = timerBounds(ephemeral.minUnreadSeconds, ephemeral.maxUnreadSeconds, 60, 2592000);
  const timers = {
    minReadSeconds: read.minimum,
    defaultReadSeconds: read.default,
    maxReadSeconds: read.maximum,
    minUnreadSeconds: unread.minimum,
    defaultUnreadSeconds: unread.default,
    maxUnreadSeconds: unread.maximum,
  };
  const timersValid = (Object.keys(timers) as (keyof typeof timers)[]).every((key) =>
    inIntegerRange(ephemeral[key], timers[key].min, timers[key].max),
  );
  const recallMin = recallWindowUnit === "minutes" ? 2 : 1;
  const recallMax = 10080 / unitMinutes(recallWindowUnit);
  const recallValid = inIntegerRange(recallWindowAmount, recallMin, recallMax);
  const reeditValid = inIntegerRange(recallReeditMinutes, 1, 60);
  const editValid = inIntegerRange(messageEditWindowMinutes, 0, 10080);
  const deleteValid = inIntegerRange(messageDeleteWindowMinutes, 0, 10080);
  const valid =
    inIntegerRange(historyOffExpiryHours, 1, 168) &&
    inIntegerRange(messageExpiryDays, 0) &&
    inIntegerRange(linkPreviewCacheMinutes, 0, 10080) &&
    (messageTakeBack !== "recall" || (recallValid && (!recallReedit || reeditValid))) &&
    (!messageEditEnabled || editValid) &&
    (!messageDeleteEnabled || deleteValid) &&
    (!ephemeral.enabled || timersValid);

  function changeRecallUnit(nextUnit: RecallWindowUnit) {
    if (!recallValid) {
      setRecallWindowUnit(nextUnit);
      return;
    }
    const minutes = recallWindowAmount * unitMinutes(recallWindowUnit);
    const factor = unitMinutes(nextUnit);
    const max = Math.floor(10080 / factor);
    const min = nextUnit === "minutes" ? 2 : 1;
    setRecallWindowUnit(nextUnit);
    setRecallWindowAmount(Math.min(max, Math.max(min, Math.round(minutes / factor))));
  }

  useEffect(() => {
    void chatApi.policy().then(apply, (failure) => setError(errorText(failure)));
  }, [apply]);

  async function save(event: FormEvent) {
    event.preventDefault();
    if (!policy || saving || !valid) return;
    setSaving(true);
    setError("");
    setSaved("");
    try {
      const updated = await chatApi.updatePolicy({
        historyDefault,
        historyDefaultLocked,
        historyToggleAllowedBy,
        historyOffExpiryHours,
        messageExpiryDays,
        emojiUploads,
        emojiReview,
        autoAcceptInvitations,
        externalMessaging,
        externalSpaces,
        fileSharing,
        externalFileSharing,
        thirdPartyApps,
        thirdPartyAppsAllowlist: allowlistText
          .split(/[,\n]/)
          .map((entry) => entry.trim())
          .filter(Boolean),
        messageTakeBack,
        // Keep the saved duration when a disabled control has an unfinished draft.
        recallWindowMinutes: recallValid
          ? recallWindowAmount * unitMinutes(recallWindowUnit)
          : policy.recallWindowMinutes,
        recallReedit,
        recallReeditMinutes: reeditValid ? recallReeditMinutes : policy.recallReeditMinutes,
        messageEditEnabled,
        messageEditWindowMinutes: editValid ? messageEditWindowMinutes : policy.messageEditWindowMinutes,
        messageDeleteEnabled,
        messageDeleteWindowMinutes: deleteValid ? messageDeleteWindowMinutes : policy.messageDeleteWindowMinutes,
        ephemeral: timersValid ? ephemeral : { ...(policy.ephemeral ?? defaultEphemeralPolicy), enabled: false },
        linkCardsWorkspace,
        readReceipts,
        outsideLinkPreviews,
        outsideLinkPreviewsWithGuests,
        linkPreviewBlockedDomains: blockedDomainsText
          .split(/[,\n]/)
          .map((entry) => entry.trim())
          .filter(Boolean),
        linkPreviewAllowedDomains: allowedDomainsText
          .split(/[,\n]/)
          .map((entry) => entry.trim())
          .filter(Boolean),
        linkPreviewCacheMinutes,
      });
      apply(updated);
      setSaved(t("chat.policy.saved"));
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setSaving(false);
    }
  }

  async function runSweep(dryRun: boolean) {
    setSweeping(true);
    setConfirmingSweep(false);
    setError("");
    try {
      setSweepResult(await chatApi.retentionSweep(dryRun));
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setSweeping(false);
    }
  }

  return (
    <section className="ch-policy-panel" aria-labelledby="ch-policy-heading">
      <h2 id="ch-policy-heading">{t("chat.policy.title")}</h2>
      <p className="ad-lead">{t("chat.policy.lead")}</p>
      {error && (
        <p className="ad-error" role="alert">
          {error}
        </p>
      )}
      {saved && (
        <p className="ad-message">
          <output>{saved}</output>
        </p>
      )}
      <form className="ch-policy-form" onSubmit={(event) => void save(event)}>
        <div className="ch-policy-grid">
          <label className="ch-policy-field">
            <span>{t("chat.receipts.title")}</span>
            <Select
              value={readReceipts}
              onChange={(event) => setReadReceipts(event.target.value as ChatPolicyView["readReceipts"])}
            >
              <option value="personal">{t("chat.receipts.personal")}</option>
              <option value="on">{t("chat.receipts.on")}</option>
              <option value="off">{t("chat.receipts.off")}</option>
            </Select>
          </label>
          <label className="ch-policy-field">
            <span>{t("chat.policy.historyDefault")}</span>
            <SelectControl
              value={historyDefault}
              onChange={(event) => setHistoryDefault(event.target.value as HistoryDefault)}
            >
              <option value="on">{t("chat.policy.historyOn")}</option>
              <option value="off">{t("chat.policy.historyOff")}</option>
            </SelectControl>
          </label>
          <label className="ch-policy-field">
            <span>{t("chat.policy.historyToggleAllowedBy")}</span>
            <SelectControl
              value={historyToggleAllowedBy}
              onChange={(event) => setHistoryToggleAllowedBy(event.target.value as HistoryToggleRole)}
            >
              <option value="participants">{t("chat.policy.historyToggleParticipants")}</option>
              <option value="managers">{t("chat.policy.historyToggleManagers")}</option>
              <option value="admins">{t("chat.policy.historyToggleAdmins")}</option>
            </SelectControl>
          </label>
          <label className="ch-policy-field">
            <span>{t("chat.policy.historyOffExpiryHours")}</span>
            <IntegerField
              required
              min={1}
              max={168}
              value={historyOffExpiryHours}
              onChange={(event) => setHistoryOffExpiryHours(event.target.valueAsNumber)}
            />
          </label>
          <label className="ch-policy-field">
            <span>{t("chat.policy.messageExpiryDays")}</span>
            <IntegerField
              required
              min={0}
              value={messageExpiryDays}
              onChange={(event) => setMessageExpiryDays(event.target.valueAsNumber)}
            />
          </label>
          <label className="ch-policy-field">
            <span>{t("chat.policy.externalMessaging")}</span>
            <SelectControl
              value={externalMessaging}
              onChange={(event) => setExternalMessaging(event.target.value as ExternalPolicy)}
            >
              <option value="anyone">{t("chat.policy.externalAnyone")}</option>
              <option value="trusted_domains">{t("chat.policy.externalTrusted")}</option>
              <option value="off">{t("chat.policy.externalOff")}</option>
            </SelectControl>
          </label>
          <label className="ch-policy-field">
            <span>{t("chat.policy.externalSpaces")}</span>
            <SelectControl
              value={externalSpaces}
              onChange={(event) => setExternalSpaces(event.target.value as ExternalPolicy)}
            >
              <option value="anyone">{t("chat.policy.externalAnyone")}</option>
              <option value="trusted_domains">{t("chat.policy.externalTrusted")}</option>
              <option value="off">{t("chat.policy.externalOff")}</option>
            </SelectControl>
          </label>
          <label className="ch-policy-field">
            <span>{t("chat.policy.fileSharing")}</span>
            <SelectControl
              value={fileSharing}
              onChange={(event) => setFileSharing(event.target.value as FileSharingPolicy)}
            >
              <option value="all">{t("chat.policy.fileSharingAll")}</option>
              <option value="internal_only">{t("chat.policy.fileSharingInternalOnly")}</option>
              <option value="off">{t("chat.policy.fileSharingOff")}</option>
            </SelectControl>
          </label>
          <label className="ch-policy-field">
            <span>{t("chat.policy.thirdPartyApps")}</span>
            <SelectControl
              value={thirdPartyApps}
              onChange={(event) => setThirdPartyApps(event.target.value as ThirdPartyAppsPolicy)}
            >
              <option value="allowed">{t("chat.policy.appsAllowed")}</option>
              <option value="trusted_only">{t("chat.policy.appsTrustedOnly")}</option>
              <option value="off">{t("chat.policy.appsOff")}</option>
            </SelectControl>
          </label>
          <label className="ch-policy-field">
            <span>{t("chat.policy.thirdPartyAppsAllowlist")}</span>
            <input
              type="text"
              value={allowlistText}
              placeholder={t("chat.policy.thirdPartyAppsAllowlistHint")}
              onChange={(event) => setAllowlistText(event.target.value)}
            />
          </label>
        </div>
        <div className="ch-policy-checks">
          <label className="ch-policy-check">
            <input
              type="checkbox"
              role="switch"
              aria-checked={historyDefaultLocked}
              checked={historyDefaultLocked}
              onChange={(event) => setHistoryDefaultLocked(event.target.checked)}
            />
            <span>{t("chat.policy.historyLocked")}</span>
          </label>
          <label className="ch-policy-check">
            <input
              type="checkbox"
              role="switch"
              aria-checked={autoAcceptInvitations}
              checked={autoAcceptInvitations}
              onChange={(event) => setAutoAcceptInvitations(event.target.checked)}
            />
            <span>{t("chat.policy.autoAcceptInvitations")}</span>
          </label>
          <label className="ch-policy-check">
            <input
              type="checkbox"
              role="switch"
              aria-checked={emojiUploads}
              checked={emojiUploads}
              onChange={(event) => setEmojiUploads(event.target.checked)}
            />
            <span>{t("chat.policy.emojiUploads")}</span>
          </label>
          <label className="ch-policy-check">
            <input
              type="checkbox"
              role="switch"
              aria-checked={emojiReview}
              checked={emojiReview}
              onChange={(event) => setEmojiReview(event.target.checked)}
            />
            <span>{t("chat.policy.emojiReview")}</span>
          </label>
          <label className="ch-policy-check">
            <input
              type="checkbox"
              role="switch"
              aria-checked={externalFileSharing}
              checked={externalFileSharing}
              onChange={(event) => setExternalFileSharing(event.target.checked)}
            />
            <span>{t("chat.policy.externalFileSharing")}</span>
          </label>
        </div>
        <fieldset className="ch-takeback-group">
          <legend>{t("chat.policy.takeBack.title")}</legend>
          <div className="ch-takeback-options">
            <label
              aria-labelledby={`${controlId}-remove-label`}
              htmlFor={`${controlId}-remove`}
              className="ch-takeback-option"
            >
              <input
                id={`${controlId}-remove`}
                type="radio"
                name="chat-message-take-back"
                value="remove"
                checked={messageTakeBack === "remove"}
                onChange={() => setMessageTakeBack("remove")}
              />
              <span id={`${controlId}-remove-label`}>
                <strong>{t("chat.policy.takeBack.removeLabel")}</strong>
                <small>{t("chat.policy.takeBack.removeMeans")}</small>
              </span>
            </label>
            <label
              aria-labelledby={`${controlId}-recall-label`}
              htmlFor={`${controlId}-recall`}
              className="ch-takeback-option"
            >
              <input
                id={`${controlId}-recall`}
                type="radio"
                name="chat-message-take-back"
                value="recall"
                checked={messageTakeBack === "recall"}
                onChange={() => setMessageTakeBack("recall")}
              />
              <span id={`${controlId}-recall-label`}>
                <strong>{t("chat.policy.takeBack.recallLabel")}</strong>
                <small>{t("chat.policy.takeBack.recallMeans")}</small>
              </span>
            </label>
          </div>
          {messageTakeBack === "recall" && (
            <div className="ch-takeback-controls">
              <div className="ch-takeback-window">
                <label htmlFor="ch-recall-window-amount">{t("chat.policy.takeBack.windowLabel")}</label>
                <div className="ch-takeback-window-inputs">
                  <IntegerField
                    id="ch-recall-window-amount"
                    required
                    min={recallMin}
                    max={recallMax}
                    value={recallWindowAmount}
                    onChange={(event) => setRecallWindowAmount(event.target.valueAsNumber)}
                  />
                  <SelectControl
                    aria-label={t("chat.policy.takeBack.windowUnit")}
                    value={recallWindowUnit}
                    onChange={(event) => changeRecallUnit(event.target.value as RecallWindowUnit)}
                  >
                    <option value="minutes">{t("chat.policy.takeBack.unitMinutes")}</option>
                    <option value="hours">{t("chat.policy.takeBack.unitHours")}</option>
                    <option value="days">{t("chat.policy.takeBack.unitDays")}</option>
                  </SelectControl>
                </div>
                <small className="ch-policy-note">{t("chat.policy.takeBack.windowHint")}</small>
              </div>
              <div className="ch-takeback-reedit">
                <label className="ch-policy-check">
                  <input
                    type="checkbox"
                    role="switch"
                    aria-checked={recallReedit}
                    checked={recallReedit}
                    onChange={(event) => setRecallReedit(event.target.checked)}
                  />
                  <span>{t("chat.policy.takeBack.reeditLabel")}</span>
                </label>
                {recallReedit && (
                  <label className="ch-takeback-reedit-minutes">
                    <span>{t("chat.policy.takeBack.reeditMinutesLabel")}</span>
                    <IntegerField
                      required
                      min={1}
                      max={60}
                      value={recallReeditMinutes}
                      onChange={(event) => setRecallReeditMinutes(event.target.valueAsNumber)}
                    />
                  </label>
                )}
              </div>
            </div>
          )}
          <p className="ch-policy-note">{t("chat.policy.takeBack.note")}</p>
          <details className="ch-takeback-help">
            <summary>{t("chat.policy.takeBack.helpSummary")}</summary>
            <div className="ch-takeback-help-body">
              <p>{t("chat.policy.takeBack.helpModes")}</p>
              <p>{t("chat.policy.takeBack.helpDefaults")}</p>
              <p>{t("chat.policy.takeBack.helpGuide")}</p>
            </div>
          </details>
        </fieldset>
        <fieldset className="ch-windows-group">
          <legend>{t("chat.policy.windows.title")}</legend>
          <div className="ch-policy-grid">
            <div className="ch-takeback-controls">
              <label className="ch-policy-check">
                <input
                  type="checkbox"
                  role="switch"
                  aria-checked={messageEditEnabled}
                  checked={messageEditEnabled}
                  onChange={(event) => setMessageEditEnabled(event.target.checked)}
                />
                <span>{t("chat.policy.windows.editEnabled")}</span>
              </label>
              <label className="ch-policy-field">
                <span>{t("chat.policy.windows.editWindowMinutes")}</span>
                <IntegerField
                  required
                  min={0}
                  max={10080}
                  disabled={!messageEditEnabled}
                  value={messageEditWindowMinutes}
                  onChange={(event) => setMessageEditWindowMinutes(event.target.valueAsNumber)}
                />
              </label>
            </div>
            <div className="ch-takeback-controls">
              <label className="ch-policy-check">
                <input
                  type="checkbox"
                  role="switch"
                  aria-checked={messageDeleteEnabled}
                  checked={messageDeleteEnabled}
                  onChange={(event) => setMessageDeleteEnabled(event.target.checked)}
                />
                <span>{t("chat.policy.windows.deleteEnabled")}</span>
              </label>
              <label className="ch-policy-field">
                <span>{t("chat.policy.windows.deleteWindowMinutes")}</span>
                <IntegerField
                  required
                  min={0}
                  max={10080}
                  disabled={!messageDeleteEnabled}
                  value={messageDeleteWindowMinutes}
                  onChange={(event) => setMessageDeleteWindowMinutes(event.target.valueAsNumber)}
                />
              </label>
            </div>
          </div>
          <p className="ch-policy-note">{t("chat.policy.windows.note")}</p>
        </fieldset>
        <fieldset className="ch-ephemeral-group">
          <legend>{t("chat.policy.ephemeral.title")}</legend>
          <label className="ch-policy-check">
            <input
              type="checkbox"
              role="switch"
              aria-checked={ephemeral.enabled}
              checked={ephemeral.enabled}
              onChange={(event) => setEphemeral((current) => ({ ...current, enabled: event.target.checked }))}
            />
            <span>{t("chat.policy.ephemeral.enabled")}</span>
          </label>
          {ephemeral.enabled && (
            <div className="ch-policy-grid">
              <label className="ch-policy-field">
                <span>{t("chat.policy.ephemeral.minRead")}</span>
                <IntegerField
                  required
                  {...timers.minReadSeconds}
                  value={ephemeral.minReadSeconds}
                  onChange={(event) => setEphemeral({ ...ephemeral, minReadSeconds: event.target.valueAsNumber })}
                />
              </label>
              <label className="ch-policy-field">
                <span>{t("chat.policy.ephemeral.defaultRead")}</span>
                <IntegerField
                  required
                  {...timers.defaultReadSeconds}
                  value={ephemeral.defaultReadSeconds}
                  onChange={(event) => setEphemeral({ ...ephemeral, defaultReadSeconds: event.target.valueAsNumber })}
                />
              </label>
              <label className="ch-policy-field">
                <span>{t("chat.policy.ephemeral.maxRead")}</span>
                <IntegerField
                  required
                  {...timers.maxReadSeconds}
                  value={ephemeral.maxReadSeconds}
                  onChange={(event) => setEphemeral({ ...ephemeral, maxReadSeconds: event.target.valueAsNumber })}
                />
              </label>
              <label className="ch-policy-field">
                <span>{t("chat.policy.ephemeral.minUnread")}</span>
                <IntegerField
                  required
                  {...timers.minUnreadSeconds}
                  value={ephemeral.minUnreadSeconds}
                  onChange={(event) => setEphemeral({ ...ephemeral, minUnreadSeconds: event.target.valueAsNumber })}
                />
              </label>
              <label className="ch-policy-field">
                <span>{t("chat.policy.ephemeral.defaultUnread")}</span>
                <IntegerField
                  required
                  {...timers.defaultUnreadSeconds}
                  value={ephemeral.defaultUnreadSeconds}
                  onChange={(event) => setEphemeral({ ...ephemeral, defaultUnreadSeconds: event.target.valueAsNumber })}
                />
              </label>
              <label className="ch-policy-field">
                <span>{t("chat.policy.ephemeral.maxUnread")}</span>
                <IntegerField
                  required
                  {...timers.maxUnreadSeconds}
                  value={ephemeral.maxUnreadSeconds}
                  onChange={(event) => setEphemeral({ ...ephemeral, maxUnreadSeconds: event.target.valueAsNumber })}
                />
              </label>
            </div>
          )}
          <p className="ch-policy-note">{t("chat.policy.ephemeral.note")}</p>
        </fieldset>
        <fieldset className="ch-link-policy-group">
          <legend>{t("chat.policy.linkPreviews.title")}</legend>
          <div className="ch-policy-grid">
            <label className="ch-policy-check">
              <input
                type="checkbox"
                role="switch"
                aria-checked={linkCardsWorkspace}
                checked={linkCardsWorkspace}
                onChange={(event) => setLinkCardsWorkspace(event.target.checked)}
              />
              <span>{t("chat.policy.linkPreviews.workspaceCards")}</span>
            </label>
            <label className="ch-policy-check">
              <input
                type="checkbox"
                role="switch"
                aria-checked={outsideLinkPreviews}
                checked={outsideLinkPreviews}
                onChange={(event) => setOutsideLinkPreviews(event.target.checked)}
              />
              <span>{t("chat.policy.linkPreviews.outside")}</span>
            </label>
            <label className="ch-policy-check">
              <input
                type="checkbox"
                role="switch"
                aria-checked={outsideLinkPreviewsWithGuests}
                checked={outsideLinkPreviewsWithGuests}
                onChange={(event) => setOutsideLinkPreviewsWithGuests(event.target.checked)}
              />
              <span>{t("chat.policy.linkPreviews.withGuests")}</span>
            </label>
            <label className="ch-policy-field">
              <span>{t("chat.policy.linkPreviews.cacheMinutes")}</span>
              <IntegerField
                required
                min={0}
                max={10080}
                value={linkPreviewCacheMinutes}
                onChange={(event) => setLinkPreviewCacheMinutes(event.target.valueAsNumber)}
              />
            </label>
            <label className="ch-policy-field">
              <span>{t("chat.policy.linkPreviews.blockedDomains")}</span>
              <input
                type="text"
                value={blockedDomainsText}
                placeholder={t("chat.policy.linkPreviews.domainsHint")}
                onChange={(event) => setBlockedDomainsText(event.target.value)}
              />
            </label>
            <label className="ch-policy-field">
              <span>{t("chat.policy.linkPreviews.allowedDomains")}</span>
              <input
                type="text"
                value={allowedDomainsText}
                placeholder={t("chat.policy.linkPreviews.domainsHint")}
                onChange={(event) => setAllowedDomainsText(event.target.value)}
              />
            </label>
          </div>
        </fieldset>
        {policy?.trustedDomainsOnly && <p className="ch-policy-note">{t("chat.policy.trustedDomainsActive")}</p>}
        {policy?.identityAppAccess === "trusted" && (
          <p className="ch-policy-note">{t("chat.policy.identityTrustedAppsActive")}</p>
        )}
        <div className="ch-policy-actions">
          <button type="submit" className="ad-button primary" disabled={saving || !policy || !valid}>
            {saving ? t("chat.policy.saving") : t("chat.policy.save")}
          </button>
          <button type="button" className="ad-button" disabled={sweeping} onClick={() => void runSweep(true)}>
            {t("chat.policy.previewSweep")}
          </button>
          {confirmingSweep ? (
            <>
              <span className="ch-policy-note">{t("chat.policy.confirmSweepPrompt")}</span>
              <button
                type="button"
                className="ad-button primary"
                disabled={sweeping}
                onClick={() => void runSweep(false)}
              >
                {t("chat.policy.confirmSweep")}
              </button>
              <button type="button" className="ad-button" disabled={sweeping} onClick={() => setConfirmingSweep(false)}>
                {t("chat.cancel")}
              </button>
            </>
          ) : (
            <button type="button" className="ad-button" disabled={sweeping} onClick={() => setConfirmingSweep(true)}>
              {t("chat.policy.runSweep")}
            </button>
          )}
          <a className="ad-link" href="#/admin/p/console.retention">
            {t("chat.policy.openRetention")}
          </a>
        </div>
      </form>
      {sweepResult && (
        <p className="ad-message">
          <output>
            {t(sweepResult.dryRun ? "chat.policy.sweepPreviewResult" : "chat.policy.sweepResult", {
              checked: sweepResult.checked,
              removed: sweepResult.removed,
              holds: sweepResult.preservedByHold,
              rules: sweepResult.preservedByRule,
            })}
          </output>
        </p>
      )}
    </section>
  );
}
