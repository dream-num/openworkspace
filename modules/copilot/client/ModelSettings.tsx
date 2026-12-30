import { useSession } from "@open-workspace/client-core/account";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { SearchableSelect } from "@open-workspace/client-core/ui/SearchableSelect";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { useEffect, useState } from "react";
import { Conversation } from "./Conversation";
import { createConversationStore } from "./store";

interface Ref {
  model: string;
  connection: string;
}
interface Choice {
  allowed: boolean;
  version: number;
  model?: Ref;
  choices: (Ref & { name: string; connectionName: string })[];
}
interface Access {
  mode: "off" | "text" | "custom" | "full";
  providers: { id: string; name: string }[];
  sources: string[];
  saved: boolean;
  active?: { preset: string; model: string; ticket: string };
}

export function ModelSettings() {
  const principal = useSession()?.principal;
  return <Settings key={JSON.stringify([principal?.workspace?.id, principal?.user.id])} />;
}

function Settings() {
  const t = useT();
  const locale = useLocale();
  const [choice, setChoice] = useState<Choice>();
  const [access, setAccess] = useState<Access>();
  const [preset, setPreset] = useState("");
  const [secret, setSecret] = useState("");
  const [models, setModels] = useState<string[]>();
  const [model, setModel] = useState("");
  const [chat, setChat] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  function reset(id: string) {
    setPreset(id);
    setSecret("");
    setModel("");
    setModels(undefined);
    setError("");
  }

  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    void callCapability<Choice>("models.personal.get", {}, { signal })
      .then(setChoice)
      .catch((reason) => {
        if (!signal.aborted) setError(errorText(reason));
      });
    void callCapability<Access>("models.key.get", {}, { signal })
      .then((value) => {
        setAccess(value);
        reset(value.active?.preset ?? value.providers[0]?.id ?? "");
      })
      .catch((reason) => {
        if (!signal.aborted) setError(errorText(reason));
      });
    return () => controller.abort();
  }, []);

  async function run(work: () => Promise<void>) {
    setBusy(true);
    setError("");
    try {
      await work();
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setBusy(false);
    }
  }

  function save(remove: boolean) {
    void run(async () => {
      const credential = remove ? null : { preset, key: secret.trim(), model };
      const next = await callCapability<Access>("models.key.set", { credential });
      setAccess(next);
      reset(next.active?.preset ?? next.providers[0]?.id ?? "");
    });
  }

  const active = access?.active;
  const apps: Record<string, string> = {
    drive: t("copilot.keys.drive"),
    calendar: t("copilot.keys.calendar"),
    chat: t("copilot.keys.chat"),
    mail: t("copilot.keys.mail"),
  };
  const notice =
    access?.mode === "custom"
      ? t("copilot.keys.custom", {
          apps: new Intl.ListFormat(locale).format(access.sources.map((id) => apps[id])),
        })
      : access?.mode === "full"
        ? t("copilot.keys.full")
        : t("copilot.keys.text");
  const label =
    active &&
    t("copilot.keys.bound", {
      name: access.providers.find((p) => p.id === active.preset)?.name ?? active.preset,
      model: active.model,
    });

  if (chat && active)
    return (
      <div className="cp-settings-pane cp-setup-help">
        <div className="cp-settings-section-head">
          <h3>{label}</h3>
          <p className="cp-intro">{notice}</p>
          <button type="button" className="cp-chip" onClick={() => setChat(false)}>
            {t("copilot.keys.back")}
          </button>
        </div>
        {access.mode === "text" ? <TextChat ticket={active.ticket} /> : <WorkspaceChat ticket={active.ticket} />}
      </div>
    );

  return (
    <div className="cp-settings-pane">
      <section className="cp-settings-section">
        <h3>{t("copilot.keys.enterprise")}</h3>
        {choice?.allowed && choice.choices.length ? (
          <div className="cp-field">
            <SearchableSelect
              label={t("copilot.keys.enterprise")}
              disabled={busy}
              value={String(
                choice.choices.findIndex(
                  (item) => item.connection === choice.model?.connection && item.model === choice.model.model,
                ),
              )}
              options={[
                { value: "-1", label: t("copilot.keys.default") },
                ...choice.choices.map((item, index) => ({
                  value: String(index),
                  label: item.name,
                  detail: item.model !== item.name ? item.model : undefined,
                  source: { id: item.connection, name: item.connectionName },
                })),
              ]}
              onChange={(value) => {
                const item = choice.choices[Number(value)];
                void run(async () =>
                  setChoice(
                    await callCapability<Choice>("models.personal.set", {
                      model: item ? { connection: item.connection, model: item.model } : null,
                      expectedVersion: choice.version,
                    }),
                  ),
                );
              }}
            />
          </div>
        ) : (
          <p className="cp-intro">{t("copilot.keys.default")}</p>
        )}
      </section>
      {access && (access.mode !== "off" || access.saved) && (
        <section className="cp-settings-section">
          <div className="cp-settings-section-head">
            <h3>{t("copilot.keys.personal")}</h3>
            {active && (
              <p>
                <output>{label}</output>
              </p>
            )}
            {access.saved && !active && <p>{t("copilot.keys.suspended")}</p>}
            {access.mode !== "off" && <p className="cp-intro">{notice}</p>}
          </div>
          {access.saved && (
            <div className="cp-profile-actions">
              <button type="button" className="text-button" disabled={busy} onClick={() => save(true)}>
                {t("copilot.keys.clear")}
              </button>
              {active && (
                <button
                  type="button"
                  className="primary"
                  disabled={busy}
                  onClick={() => {
                    reset(active.preset);
                    setChat(true);
                  }}
                >
                  {t("copilot.keys.start")}
                </button>
              )}
            </div>
          )}
          {access.mode !== "off" && (
            <div className="cp-settings-form">
              <label className="cp-field">
                {t("copilot.keys.preset")}
                <SelectControl value={preset} disabled={busy} onChange={(event) => reset(event.target.value)}>
                  {access.providers.map((provider) => (
                    <option value={provider.id} key={provider.id}>
                      {provider.name}
                    </option>
                  ))}
                </SelectControl>
              </label>
              <label className="cp-field">
                {t("copilot.keys.personal")}
                <input
                  type="password"
                  autoComplete="off"
                  value={secret}
                  disabled={busy}
                  maxLength={4096}
                  onChange={(event) => {
                    setSecret(event.target.value);
                    setModel("");
                    setModels(undefined);
                  }}
                />
              </label>
              {models && models.length > 0 && (
                <label className="cp-field">
                  {t("copilot.keys.choose")}
                  <SearchableSelect
                    label={t("copilot.keys.choose")}
                    value={model}
                    disabled={busy}
                    options={models.map((id) => ({ value: id, label: id }))}
                    onChange={setModel}
                  />
                </label>
              )}
              {models?.length === 0 && (
                <p>
                  <output>{t("copilot.keys.nothing")}</output>
                </p>
              )}
              <p className="cp-settings-note">{t("copilot.keys.hint")}</p>
              <div className="cp-profile-actions">
                {model ? (
                  <button className="primary" type="button" disabled={busy} onClick={() => save(false)}>
                    {t("copilot.keys.save")}
                  </button>
                ) : (
                  <button
                    type="button"
                    className="primary"
                    disabled={!secret.trim() || !preset || busy}
                    onClick={() =>
                      void run(async () => {
                        const result = await callCapability<{ models: string[] }>("models.key.list", {
                          preset,
                          key: secret.trim(),
                        });
                        setModels(result.models);
                        setModel(result.models[0] ?? "");
                      })
                    }
                  >
                    {t("copilot.keys.list")}
                  </button>
                )}
              </div>
            </div>
          )}
        </section>
      )}
      {error && <p role="alert">{error}</p>}
    </div>
  );
}

function WorkspaceChat({ ticket }: { ticket: string }) {
  const [store] = useState(() => createConversationStore({ memberTicket: ticket }));
  useEffect(() => () => store.startOver(), [store]);
  return <Conversation setupStore={store} />;
}

// Text-only turns stay in this component. Render the provider response as plain text, including links and images.
function TextChat({ ticket }: { ticket: string }) {
  const t = useT();
  const [turns, setTurns] = useState<{ prompt: string; answer: string }[]>([]);
  const [prompt, setPrompt] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function ask() {
    if (busy || !prompt.trim()) return;
    setError("");
    setBusy(true);
    try {
      const result = await callCapability<{ text: string }>("models.key.ask", {
        prompt,
        ticket,
        history: turns.slice(-10),
      });
      setTurns([...turns, { prompt, answer: result.text }]);
      setPrompt("");
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setBusy(false);
    }
  }
  return (
    <form
      className="cp-settings-form"
      onSubmit={(event) => {
        event.preventDefault();
        void ask();
      }}
    >
      <div role="log">
        {turns.map((item, i) => (
          <div key={i}>
            <strong>{item.prompt}</strong>
            <p>{item.answer}</p>
          </div>
        ))}
      </div>
      <label className="cp-field">
        {t("copilot.keys.write")}
        <textarea value={prompt} disabled={busy} onChange={(event) => setPrompt(event.target.value)} />
      </label>
      {error && <p role="alert">{error}</p>}
      <div className="cp-profile-actions">
        <button className="primary" disabled={busy || !prompt.trim()}>
          {t("copilot.keys.send")}
        </button>
      </div>
    </form>
  );
}
