import { appById } from "@open-workspace/client-core/apps";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Bell } from "@open-workspace/client-core/ui/icons";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { pendingButton, usePendingAction } from "@open-workspace/client-core/ui/usePendingAction";
import { highlightFormats, highlightSources } from "@open-workspace/copilot-contracts";
import type { ChatHighlight, HighlightFormat, HighlightPreferences } from "@open-workspace/copilot-contracts";
import { useEffect, useRef, useState } from "react";
import "./agent-call.css";

const labels = {
  direct: "copilot.highlight.direct",
  mention: "copilot.highlight.mention",
  thread: "copilot.highlight.thread",
} as const;

export function HighlightSettings({ preferences }: { preferences: HighlightPreferences }) {
  const t = useT();
  const [sources, setSources] = useState(preferences.sources),
    [minutes, setMinutes] = useState(preferences.minutes);
  const [busy, setBusy] = useState(false),
    [status, setStatus] = useState(""),
    [error, setError] = useState("");
  async function save() {
    setBusy(true);
    setError("");
    setStatus("");
    try {
      await callCapability("copilot.agent.highlights.configure", { sources, minutes, version: preferences.version });
      setStatus(t("copilot.highlight.saved"));
    } catch (failure) {
      setError(String(failure));
    } finally {
      setBusy(false);
    }
  }
  return (
    <details className="cp-call-settings">
      <summary>
        <Bell size={16} aria-hidden="true" />
        <span>{t("copilot.highlight.settings")}</span>
      </summary>
      <form
        className="cp-call-form"
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <fieldset disabled={busy}>
          {highlightSources.map((source) => (
            <label key={source}>
              <input
                type="checkbox"
                checked={sources.includes(source)}
                onChange={(event) =>
                  setSources(event.target.checked ? [...sources, source] : sources.filter((value) => value !== source))
                }
              />
              {t(labels[source])}
            </label>
          ))}
          <label>
            {t("copilot.highlight.frequency")}
            <SelectControl value={minutes} onChange={(event) => setMinutes(Number(event.target.value))}>
              {[1, 5, 15, 60].map((value) => (
                <option value={value} key={value}>
                  {t("copilot.highlight.minutes", { count: value })}
                </option>
              ))}
            </SelectControl>
          </label>
          <button type="submit" {...pendingButton(busy)}>
            {t("copilot.highlight.save")}
          </button>
        </fieldset>
        {status && (
          <p>
            <output>{status}</output>
          </p>
        )}
        {error && <p role="alert">{error}</p>}
      </form>
    </details>
  );
}

const formats = {
  todo: "copilot.highlight.todo",
  doc: "copilot.highlight.doc",
  sheet: "copilot.highlight.sheet",
  slide: "copilot.highlight.slide",
} as const;

export function HighlightCard({
  id,
  items,
  revision,
  outputs,
  refresh,
}: {
  id: string;
  items: ChatHighlight[];
  revision?: string;
  outputs?: { id: string; format: HighlightFormat }[];
  refresh(): Promise<void>;
}) {
  const t = useT();
  const actions = usePendingAction();
  const [error, setError] = useState("");
  const [format, setFormat] = useState<HighlightFormat>("todo"),
    [result, setResult] = useState<{ id: string; format: HighlightFormat }>();
  const saved = outputs?.find((item) => item.format === format) ?? result;
  const mounted = useRef(false);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);
  async function create(plan = false) {
    setError("");
    try {
      const selected = plan ? "todo" : format;
      const output = await callCapability<{ id: string; format: HighlightFormat }>("copilot.agent.highlight.create", {
        id,
        revision,
        ...(selected === "todo" ? {} : { format: selected }),
      });
      if (!mounted.current) return;
      if (plan) window.location.assign("#/calendar/tasks/item/" + encodeURIComponent(output.id));
      else setResult(output);
    } catch (failure) {
      setError(String(failure));
      await refresh();
    }
  }
  const prepare = appById("chat")?.prepareChatDraft;
  async function reply() {
    if (!prepare || !revision) return;
    setError("");
    try {
      type Reply = Omit<Parameters<typeof prepare>[0], "revision">;
      const draft = await callCapability<Reply>(
        "copilot.agent.highlight.reply",
        { id, revision },
        { idempotencyKey: "chat-reply:" + id.slice(-32) + ":" + revision },
      );
      if (!mounted.current) return;
      const route = await prepare({ ...draft, revision });
      if (route && mounted.current) window.location.assign(route.startsWith("#") ? route : "#" + route);
      else setError(t("copilot.highlight.cannotDraft"));
    } catch (failure) {
      setError(String(failure));
      await refresh();
    }
  }
  async function hide(until: number) {
    setError("");
    try {
      await callCapability("copilot.agent.highlight.hide", { id, until });
      await refresh();
    } catch (failure) {
      setError(String(failure));
    }
  }
  return (
    <>
      <ul className="cp-highlight-items">
        {items.map((item) => (
          <li key={item.route}>
            <a href={"#" + item.route}>
              <bdi>{item.author}</bdi>
            </a>{" "}
            <bdi>{item.excerpt}</bdi>
          </li>
        ))}
      </ul>
      {revision && (
        <>
          <div className="cp-card-actions">
            <Button
              variant="outlined"
              size="sm"
              {...actions.button("plan")}
              onClick={() => actions.run("plan", () => create(true))}
            >
              {t("copilot.highlight.plan")}
            </Button>
            {prepare && (
              <Button
                variant="outlined"
                size="sm"
                {...actions.button("reply")}
                onClick={() => actions.run("reply", reply)}
              >
                {t("copilot.highlight.draftReply")}
              </Button>
            )}
          </div>
          <div className="cp-highlight-output">
            <label>
              {t("copilot.highlight.output")}{" "}
              <SelectControl
                value={format}
                disabled={!!actions.pending}
                onChange={(event) => {
                  setFormat(event.target.value as HighlightFormat);
                  setResult(undefined);
                }}
              >
                {highlightFormats.map((kind) => (
                  <option key={kind} value={kind}>
                    {t(formats[kind])}
                  </option>
                ))}
              </SelectControl>
            </label>
            {saved ? (
              <Button
                variant="tonal"
                href={(saved.format === "todo" ? "#/calendar/tasks/item/" : "#/file/") + encodeURIComponent(saved.id)}
              >
                {t("copilot.highlight.open")}
              </Button>
            ) : (
              <Button variant="filled" {...actions.button("create")} onClick={() => actions.run("create", create)}>
                {t("copilot.highlight.create")}
              </Button>
            )}
          </div>
        </>
      )}
      <div className="cp-card-actions">
        <Button
          size="sm"
          {...actions.button("snooze")}
          onClick={() => actions.run("snooze", () => hide(Date.now() + 60 * 60_000))}
        >
          {t("copilot.highlight.snooze")}
        </Button>
        <Button size="sm" {...actions.button("dismiss")} onClick={() => actions.run("dismiss", () => hide(0))}>
          {t("copilot.highlight.dismiss")}
        </Button>
      </div>
      {error && <p role="alert">{error}</p>}
    </>
  );
}
