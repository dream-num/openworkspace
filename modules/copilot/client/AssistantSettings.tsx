import { useCallback, useEffect, useState } from "react";
import { useSession } from "@open-workspace/client-core/account";
import { appById, turnedOff, type AppPageProps } from "@open-workspace/client-core/apps";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import {
  ChevronRight,
  Mic,
  ShieldCheck,
  Volume2,
} from "@open-workspace/client-core/ui/icons";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { adminPrivilegeIds, type AdminMeResult } from "@open-workspace/core/admin-roles";
import type { VoiceEnding, VoiceState } from "@open-workspace/core/voice";
import { COPILOT_VOICE_USE } from "@open-workspace/copilot-contracts";
import { AgentPolicy, AgentProfile } from "./Agent";
import { ModelSettings } from "./ModelSettings";
import { Profile } from "./Profile";
import { Skills } from "./Skills";
import { WorkspaceAppsCard } from "./WorkspaceAppsCard";
import { chooseReading, refreshReading, useReading } from "./speech";

function VoiceSpeechSettings() {
  const t = useT();
  const reading = useReading();
  const [voice, setVoice] = useState<VoiceState>();
  const [languageDraft, setLanguageDraft] = useState("");
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");

  const loadVoice = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const state = await callCapability<VoiceState>("models.voice.get", { use: COPILOT_VOICE_USE });
      setVoice(state);
      setLanguageDraft(state.language ?? "");
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadVoice();
    void refreshReading();
  }, [loadVoice]);

  async function updateVoice(values: { language?: string | null; ending?: VoiceEnding; silenceSeconds?: number }) {
    setSaving(true);
    setStatus("");
    setError("");
    try {
      const next = await callCapability<VoiceState>("models.voice.set", { use: COPILOT_VOICE_USE, ...values });
      setVoice(next);
      setLanguageDraft(next.language ?? "");
      setStatus(t("copilot.settings.voice.saved"));
    } catch (failure) {
      setError(errorText(failure));
      void loadVoice();
    } finally {
      setSaving(false);
    }
  }

  return <div className="cp-settings-pane">
    <section className="cp-settings-section" aria-label={t("copilot.settings.voice.dictationTitle")}>
      <div className="cp-settings-section-head">
        <h3><Mic size={18} aria-hidden/>{t("copilot.settings.voice.dictationTitle")}</h3>
        <p className="cp-intro">{t("copilot.settings.voice.dictationIntro")}</p>
      </div>
      {loading && !voice && <LoadingBar label={t("copilot.loading")}/>}
      {voice?.state === "unavailable" && voice.reason && <p className="cp-settings-note" role="note">{voice.reason}</p>}
      {voice && <div className="cp-settings-form">
        <div className="cp-field">
          <label htmlFor="cp-voice-language">{t("workspace.voice.language")}</label>
          <input
            id="cp-voice-language"
            value={languageDraft}
            maxLength={35}
            disabled={saving}
            placeholder={t("copilot.settings.voice.languagePlaceholder")}
            onChange={(event) => setLanguageDraft(event.target.value)}
            onBlur={() => {
              const trimmed = languageDraft.trim();
              if (trimmed !== (voice.language ?? "")) void updateVoice({ language: trimmed || null });
            }}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                event.preventDefault();
                const trimmed = languageDraft.trim();
                if (trimmed !== (voice.language ?? "")) void updateVoice({ language: trimmed || null });
              }
            }}
          />
          <p className="cp-in-effect">{t("copilot.settings.voice.languageHint")}</p>
        </div>

        <div className="cp-field">
          <label htmlFor="cp-voice-ending">{t("workspace.voice.ending")}</label>
          <SelectControl
            id="cp-voice-ending"
            value={voice.ending}
            disabled={saving || !voice.may.ending}
            onChange={(event) => void updateVoice({ ending: event.target.value as VoiceEnding })}
          >
            <option value="review">{t("workspace.voice.review")}</option>
            <option value="send">{t("workspace.voice.send")}</option>
          </SelectControl>
          {!voice.may.ending && <p className="cp-in-effect">{t("copilot.read.locked")}</p>}
        </div>

        <div className="cp-field">
          <label htmlFor="cp-voice-silence">{t("workspace.voice.silence")}</label>
          <SelectControl
            id="cp-voice-silence"
            value={voice.silenceSeconds}
            disabled={saving || !voice.may.silence}
            onChange={(event) => void updateVoice({ silenceSeconds: Number(event.target.value) })}
          >
            <option value={0}>{t("workspace.voice.never")}</option>
            {Array.from({ length: 10 }, (_, index) => index + 1).map((seconds) => (
              <option key={seconds} value={seconds}>{t("copilot.settings.voice.seconds", { count: seconds })}</option>
            ))}
          </SelectControl>
          {!voice.may.silence && <p className="cp-in-effect">{t("copilot.read.locked")}</p>}
        </div>
      </div>}
      {status && <p className="cp-outcome" role="status">{status}</p>}
      {error && <p className="cp-error" role="alert">{error}</p>}
    </section>

    <section className="cp-settings-section" aria-label={t("copilot.settings.voice.readingTitle")}>
      <div className="cp-settings-section-head">
        <h3><Volume2 size={18} aria-hidden/>{t("copilot.settings.voice.readingTitle")}</h3>
        <p className="cp-intro">{t("copilot.settings.voice.readingIntro")}</p>
      </div>
      {reading.available?.state === "unavailable" && (
        <p className="cp-settings-note" role="note">{reading.available.reason ?? t("copilot.read.unavailable")}</p>
      )}
      {reading.choice ? <label className="cp-settings-toggle-row">
        <input
          type="checkbox"
          checked={reading.choice.readAloud}
          disabled={!reading.choice.may.readAloud}
          onChange={(event) => void chooseReading(event.target.checked)}
        />
        <span className="cp-settings-toggle-text">
          <span>{t("copilot.read.always")}</span>
          {!reading.choice.may.readAloud && <small>{t("copilot.read.locked")}</small>}
        </span>
      </label> : <LoadingBar label={t("copilot.loading")}/>}
    </section>
  </div>;
}

function ConnectedAccessSettings() {
  const t = useT();
  const session = useSession();
  const connections = appById("connections");
  const available = Boolean(connections && !turnedOff(connections, session?.servicesOff));
  const [access, setAccess] = useState<AdminMeResult>();
  const principal = session?.principal;
  useEffect(() => {
    if (!available || !principal?.workspace || !appById("admin")) return;
    let live = true;
    void callCapability<AdminMeResult>("admin.me").then(me => {
      if (live) setAccess(me);
    }, () => { if (live) setAccess(undefined); });
    return () => { live = false; };
  }, [available, principal?.workspace?.id, principal?.user.id]);
  const manageOrganization = available && access && access.workspace === principal?.workspace?.id && access.userId === principal.user.id &&
    (access.isUnrestrictedAdmin || access.orgWidePrivileges.includes(adminPrivilegeIds.automationConnectionsManage));
  return <div className="cp-settings-pane">
    <WorkspaceAppsCard/>
    {manageOrganization && <a href="#/admin/p/automation.connectors" className="cp-settings-link-card">
      <span className="cp-settings-link-icon" aria-hidden="true"><ShieldCheck size={20}/></span>
      <span className="cp-settings-link-body">
        <strong>{t("copilot.settings.connected.organizationTitle")}</strong>
        <span>{t("copilot.settings.connected.organizationDesc")}</span>
      </span>
      <ChevronRight size={18} aria-hidden className="cp-settings-link-arrow"/>
    </a>}
  </div>;
}

export default function AssistantSettings({ app, route }: AppPageProps) {
  const t = useT();
  const session = useSession();
  const models = session?.modelsConfigured;
  const [, , section, sub] = route.split("?")[0].split("/");
  const studio = appById("flows");
  const studioSkills = models && studio && studio.state !== "planned" && !turnedOff(studio, session?.servicesOff);
  const page = app.accountPages?.find(entry => entry.path === "/agent/" + section);
  const loading = page?.requiresModel && session === undefined;
  let redirect: string | undefined;
  if (!section) redirect = "#/copilot/tasks";
  else if (!page || (page.requiresModel && !loading && !models)) redirect = "#/agent/profile";
  else if (section === "skills" && studioSkills) redirect = sub === "new" ? "#/flows/skills/new" : "#/flows/skills";
  useEffect(() => {
    if (redirect) location.replace(redirect);
  }, [redirect]);
  if (!page || loading || redirect) return <LoadingBar/>;

  return <main key={section} className="ac-page cp-settings-page">
    <h1>{t(page.label)}</h1>
    {section === "profile" && <AgentProfile/>}
    {section === "instructions" && <Profile/>}
    {(section === "background" || section === "memory") && <AgentPolicy section={section}/>}
    {section === "skills" && <Skills create={sub === "new"}/>}
    {section === "models" && <ModelSettings/>}
    {section === "voice" && <VoiceSpeechSettings/>}
    {section === "apps" && <ConnectedAccessSettings/>}
  </main>;
}
