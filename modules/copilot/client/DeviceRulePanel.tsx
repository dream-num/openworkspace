import { callCapability } from "@open-workspace/client-core/capabilities";
import { getLocale, useT } from "@open-workspace/client-core/i18n";
import { DepartmentPicker } from "@open-workspace/client-core/people/DepartmentPicker";
import type { DepartmentChoice } from "@open-workspace/client-core/people/DepartmentPicker";
import { PeopleSelect } from "@open-workspace/client-core/people/PeoplePicker";
import { errorText } from "@open-workspace/client-core/shell";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { X } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { Radio } from "@open-workspace/client-core/ui/Radio";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { Switch } from "@open-workspace/client-core/ui/Switch";
import {
  DEVICE_RULE,
  allowsTerminal,
  deviceAgentNames,
  deviceAgents,
  deviceAsks,
  deviceReaches,
  heldAgents,
  readDeviceRule,
  ruledVersion,
  writeDeviceRule,
} from "@open-workspace/copilot-contracts";
import type {
  DeviceAgent,
  DeviceReach,
  DeviceRule,
  DeviceVersion,
  DeviceVersions,
} from "@open-workspace/copilot-contracts";
import { useCallback, useEffect, useId, useRef, useState } from "react";
import { deviceLevels, levelOf, levelWord, rightsOf, ruleVersion, unruleVersion } from "./device-choice";
import "./copilot.css";

/*
 * Whether the organization's people may let an agent program on their own computer answer as their assistant (decision
 * 0152): one setting, off by default. Switching it on lets each person use the programs they have as in their own
 * terminal, with nothing more to decide, and the rest is adjusted below.
 * The programs change more often than the desktop app, so which of their versions may be used is said here for everybody
 * and holds at once.
 */

/** Everyone, every program the client knows, as in the person's own terminal, and what the person may read here. No start from elsewhere. */
export const firstDeviceRule: DeviceRule = {
  reach: "read",
  everyone: true,
  groups: [],
  departments: [],
  everyAgent: true,
  agents: [],
  changes: true,
  outside: true,
  remote: false,
  asks: "outside",
  versions: [],
};

interface Entry {
  key: string;
  effective: { value?: unknown; locked?: { by: string; reason: string } };
  own?: { version: number };
}
interface Group {
  id: string;
  name: string;
  departmentId?: string;
}

const listOf = (entry: Entry | undefined) =>
  Array.isArray(entry?.effective.value)
    ? entry.effective.value.filter((item): item is string => typeof item === "string")
    : [];

/** The versions on people's computers, and those that were spoken of and nobody has any more. */
function Versions({
  rule,
  used,
  off,
  change,
}: {
  rule: DeviceRule;
  used: DeviceVersion[];
  off: boolean;
  change(part: Partial<DeviceRule>): void;
}) {
  const t = useT();
  const gone = rule.versions.filter(
    (said) => !used.some(({ agent, version }) => ruledVersion([said], agent, version) !== undefined),
  );
  const rows: (Pick<DeviceVersion, "agent" | "version" | "untested"> & { computers: number })[] = [
    ...used,
    ...gone.map(({ agent, version }) => ({ agent, version, computers: 0 })),
  ];
  if (!rows.length) return null;
  const said = (agent: DeviceAgent, version: string, word: "allow" | "stop" | "leave") =>
    change({
      versions:
        word === "leave"
          ? unruleVersion(rule.versions, agent, version)
          : ruleVersion(rule.versions, agent, version, word),
    });
  return (
    <fieldset>
      <legend>{t("copilot.device.versions")}</legend>
      <p className="cp-device-versions-lead">{t("copilot.device.versions.about")}</p>
      <ul className="cp-device-versions">
        {rows.map(({ agent, version, computers, untested }) => {
          const word = ruledVersion(rule.versions, agent, version);
          // What was tested is whether a program can be held. Of one that never is there is nothing to say.
          const tried = !heldAgents.includes(agent) ? undefined : untested ? "unheld" : "tested";
          const state = word === undefined ? tried : word ? "allowed" : "stopped";
          const name = `${deviceAgentNames[agent]} ${version}`;
          return (
            <li key={name} aria-label={name} data-state={state}>
              <div>
                <strong>{name}</strong>
                <small>
                  {state && `${t(`copilot.device.versions.${state}`)} · `}
                  {t("copilot.device.versions.computers", { count: computers })}
                </small>
              </div>
              <span>
                {state === "unheld" && (
                  <button
                    type="button"
                    className="ad-button"
                    disabled={off}
                    onClick={() => said(agent, version, "allow")}
                  >
                    {t("copilot.device.versions.allow")}
                  </button>
                )}
                {word !== undefined && (
                  <button
                    type="button"
                    className="ad-button"
                    disabled={off}
                    onClick={() => said(agent, version, "leave")}
                  >
                    {t(word ? "copilot.device.versions.takeBack" : "copilot.device.versions.useAgain")}
                  </button>
                )}
                {word !== false && (
                  <button
                    type="button"
                    className="ad-button"
                    disabled={off}
                    onClick={() => said(agent, version, "stop")}
                  >
                    {t("copilot.device.versions.stop")}
                  </button>
                )}
              </span>
            </li>
          );
        })}
      </ul>
    </fieldset>
  );
}

export function DeviceRulePanel() {
  const t = useT();
  const title = useId();
  const audience = useId();
  const level = useId();
  const asks = useId();
  const programs = useId();
  const [entry, setEntry] = useState<Entry | null>();
  const [groups, setGroups] = useState<Group[]>([]);
  const [departments, setDepartments] = useState<DepartmentChoice[]>([]);
  const [versions, setVersions] = useState<DeviceVersion[]>([]);
  // What is not complete yet, as "groups and departments" before one is chosen, stays here and is not saved.
  const [draft, setDraft] = useState<DeviceRule>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [saved, setSaved] = useState(false);
  const request = useRef(0);

  const load = useCallback(async () => {
    const mine = ++request.current;
    const all = await callCapability<Entry[]>("admin.setting.list", { scope: "organization" });
    if (mine === request.current) setEntry(all.find((item) => item.key === DEVICE_RULE) ?? null);
  }, []);
  useEffect(() => {
    load().catch((failure: unknown) => setError(errorText(failure)));
    void callCapability<{ groups?: Group[] } | Group[]>("organization.group.list", {}).then(
      (answer) =>
        setGroups((Array.isArray(answer) ? answer : (answer.groups ?? [])).filter((group) => !group.departmentId)),
      () => setGroups([]),
    );
    void callCapability<DeviceVersions>("copilot.device.versions").then(
      (answer) => setVersions(answer.versions),
      () => setVersions([]),
    );
    void callCapability<{ departments?: DepartmentChoice[] } | DepartmentChoice[]>(
      "organization.department.list",
      {},
    ).then(
      (answer) => setDepartments(Array.isArray(answer) ? answer : (answer.departments ?? [])),
      () => setDepartments([]),
    );
    return () => {
      request.current++;
    };
  }, [load]);

  async function save(value: string[]) {
    if (!entry) return;
    setBusy(true);
    setError("");
    setSaved(false);
    try {
      await callCapability("admin.setting.change", {
        key: DEVICE_RULE,
        expectedVersion: entry.own?.version ?? 0,
        value,
      });
      await load();
      setDraft(undefined);
      setSaved(true);
    } catch (failure) {
      setError(errorText(failure));
      setDraft(undefined);
      // Somebody else may have changed it. The next change starts from what is there now.
      await load().catch(() => {});
    } finally {
      setBusy(false);
    }
  }

  if (entry === null) return null;
  const rule = draft ?? readDeviceRule(listOf(entry));
  const locked =
    entry?.effective.locked && entry.effective.locked.by !== "organization" ? entry.effective.locked : undefined;
  const off = busy || Boolean(locked);
  const change = (part: Partial<DeviceRule>) => {
    if (!rule) return;
    const next = { ...rule, ...part };
    setDraft(next);
    if (readDeviceRule(writeDeviceRule(next))) void save(writeDeviceRule(next));
    else setSaved(false);
  };
  const nobody = rule && !rule.everyone && !rule.groups.length && !rule.departments.length;
  const nothing = rule && !rule.everyAgent && !rule.agents.length;
  const named = (ids: readonly DeviceAgent[]) =>
    new Intl.ListFormat(getLocale()).format(ids.map((id) => deviceAgentNames[id]));
  // What the last level would mean, also while a lower one is chosen.
  const whole = rule && { ...rule, ...rightsOf("outside") };
  // They run as in the terminal or not at all, and the rule does not let them.
  const unheld =
    rule && !allowsTerminal(rule)
      ? deviceAgents.filter((id) => (rule.everyAgent || rule.agents.includes(id)) && !heldAgents.includes(id))
      : [];
  return (
    <section className="ad-section cp-device-rule" aria-labelledby={title} data-setting-key={DEVICE_RULE}>
      <h2 id={title}>{t("copilot.device.rule.title")}</h2>
      <p className="ad-lead">{t("copilot.device.rule.lead")}</p>
      {!entry && !error && <LoadingBar label={t("copilot.loading")} />}
      {locked && <p className="ad-hint">{t("copilot.adminControls.locked", { reason: locked.reason })}</p>}
      {entry && (
        <Switch
          label={t("copilot.device.rule.allow")}
          checked={Boolean(rule)}
          disabled={off}
          onCheckedChange={(on) => void save(on ? writeDeviceRule(firstDeviceRule) : [])}
        />
      )}
      {rule && (
        <div className="cp-device-rule-parts">
          <fieldset>
            <legend>{t("copilot.device.rule.who")}</legend>
            <Radio
              name={audience}
              checked={rule.everyone}
              disabled={off}
              label={t("copilot.device.rule.everyone")}
              onChange={() => change({ everyone: true })}
            />
            <Radio
              name={audience}
              checked={!rule.everyone}
              disabled={off}
              label={t("copilot.device.rule.some")}
              onChange={() => change({ everyone: false })}
            />
            {!rule.everyone && (
              <div className="ad-filters">
                <div className="ad-field">
                  {t("copilot.device.rule.groups")}
                  <PeopleSelect
                    className="ad-input"
                    label={t("copilot.device.rule.groups")}
                    disabled={off}
                    value=""
                    empty={t("copilot.device.rule.addGroup")}
                    groups={groups.filter((group) => !rule.groups.includes(group.id))}
                    onChange={(id) => {
                      if (id) change({ groups: [...rule.groups, id] });
                    }}
                  />
                  {rule.groups.length > 0 && (
                    <div className="cp-device-rule-groups">
                      {rule.groups.map((id) => {
                        const name = groups.find((group) => group.id === id)?.name ?? t("copilot.device.rule.gone");
                        return (
                          <button
                            key={id}
                            type="button"
                            className="ad-button"
                            disabled={off}
                            aria-label={t("copilot.device.rule.dropGroup", { name })}
                            onClick={() => change({ groups: rule.groups.filter((other) => other !== id) })}
                          >
                            {name}
                            <X size={16} aria-hidden />
                          </button>
                        );
                      })}
                    </div>
                  )}
                </div>
                {(departments.length > 0 || rule.departments.length > 0) && (
                  <div className="ad-field">
                    {t("copilot.device.rule.departments")}
                    <DepartmentPicker
                      multiple
                      label={t("copilot.device.rule.departments")}
                      disabled={off}
                      items={departments}
                      ids={rule.departments}
                      onChange={(ids) => change({ departments: ids })}
                    />
                  </div>
                )}
              </div>
            )}
            {nobody && (
              <p className="ad-message">
                <output>{t("copilot.device.rule.noOne")}</output>
              </p>
            )}
          </fieldset>
          <fieldset>
            <legend>{t("copilot.device.rule.programs")}</legend>
            <div className="cp-device-rule-choice">
              <Radio
                name={programs}
                checked={rule.everyAgent}
                disabled={off}
                label={t("copilot.device.rule.programs.all")}
                aria-describedby={programs + "hint"}
                onChange={() => change({ everyAgent: true, agents: [] })}
              />
              <small id={programs + "hint"}>
                {t("copilot.device.rule.programs.allHint", { names: named(deviceAgents) })}
              </small>
            </div>
            <Radio
              name={programs}
              checked={!rule.everyAgent}
              disabled={off}
              label={t("copilot.device.rule.programs.some")}
              onChange={() => change({ everyAgent: false })}
            />
            {!rule.everyAgent && (
              <div className="cp-device-rule-programs">
                {deviceAgents.map((id) => (
                  <label key={id} className="cp-device-rule-check">
                    <Checkbox
                      disabled={off}
                      checked={rule.agents.includes(id)}
                      onChange={(event) =>
                        change({
                          agents: deviceAgents.filter((agent) =>
                            agent === id ? event.target.checked : rule.agents.includes(agent),
                          ),
                        })
                      }
                    />
                    {deviceAgentNames[id]}
                  </label>
                ))}
              </div>
            )}
            {unheld.length > 0 && (
              <p className="ad-hint">{t("copilot.device.rule.terminalOnly", { names: named(unheld) })}</p>
            )}
            {nothing && (
              <p className="ad-message">
                <output>{t("copilot.device.rule.noProgram")}</output>
              </p>
            )}
          </fieldset>
          <label className="ad-field ad-field-wide">
            {t("copilot.device.rule.reach")}
            <SelectControl
              className="ad-input"
              value={rule.reach}
              disabled={off}
              onChange={(event) => change({ reach: event.target.value as DeviceReach })}
            >
              {deviceReaches.map((reach) => (
                <option key={reach} value={reach}>
                  {t(`copilot.device.rule.reach.${reach}`)}
                </option>
              ))}
            </SelectControl>
          </label>
          <fieldset>
            <legend>{t("copilot.device.rule.level")}</legend>
            {deviceLevels.map((entry) => (
              <div key={entry} className="cp-device-rule-choice">
                <Radio
                  name={level}
                  checked={levelOf(rule) === entry}
                  disabled={off}
                  label={t(`copilot.device.rule.level.${levelWord(entry, whole)}`)}
                  aria-describedby={entry === "outside" ? level + "hint" : undefined}
                  onChange={() => change(rightsOf(entry))}
                />
                {entry === "outside" && (
                  <small id={level + "hint"}>
                    {t(
                      levelWord(entry, whole) === "terminal"
                        ? "copilot.device.rule.terminalHint"
                        : "copilot.device.rule.outsideHint",
                    )}
                  </small>
                )}
              </div>
            ))}
          </fieldset>
          {rule.changes && (
            <fieldset>
              <legend>{t("copilot.device.rule.asks")}</legend>
              {deviceAsks.map((entry) => (
                <div key={entry} className="cp-device-rule-choice">
                  <Radio
                    name={asks}
                    checked={rule.asks === entry}
                    disabled={off}
                    label={t(`copilot.device.rule.asks.${entry === "always" ? entry : "person"}`)}
                    aria-describedby={entry === "always" ? asks + "hint" : undefined}
                    onChange={() => change({ asks: entry })}
                  />
                  {entry === "always" && <small id={asks + "hint"}>{t("copilot.device.rule.asks.alwaysHint")}</small>}
                </div>
              ))}
            </fieldset>
          )}
          <Switch
            label={t("copilot.device.rule.remote")}
            checked={rule.remote}
            disabled={off}
            onCheckedChange={(remote) => change({ remote })}
          />
          <Versions rule={rule} used={versions} off={off} change={change} />
        </div>
      )}
      {error && (
        <p className="ad-error" role="alert">
          {error}
        </p>
      )}
      {saved && !error && !nobody && !nothing && (
        <p className="ad-message">
          <output>{t("copilot.adminControls.saved")}</output>
        </p>
      )}
    </section>
  );
}
