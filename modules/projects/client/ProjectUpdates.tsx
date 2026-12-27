import { useRef, useState } from "react";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayDateTime } from "@open-workspace/client-core/model";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { errorText } from "@open-workspace/client-core/shell";
import type { ProjectHealth, ProjectPreferences, ProjectRecord } from "@open-workspace/core/projects";
import { projectApi } from "./project-api";
import { useProjectPreferences } from "./use-project-preferences";

type FollowRef = NonNullable<ProjectPreferences["follows"]>[number];

export function Follow({ projectId, kind, id, prefs }: FollowRef & { prefs: ReturnType<typeof useProjectPreferences> }) {
  const t = useT();
  const follows = prefs.value?.follows ?? [];
  const selected = follows.find(f => f.projectId === projectId && f.kind === kind && f.id === id);
  return <>
    <button type="button" aria-pressed={!!selected} disabled={!prefs.value || prefs.busy} onClick={() => void prefs.save({
      ...prefs.value, follows: selected ? follows.filter(f => f !== selected) : [...follows, { projectId, kind, id }],
    })}>{t(selected ? "projects.delivery.following" : "projects.delivery.follow")}</button>
    {prefs.error && <small role="alert">{prefs.error}</small>}
  </>;
}

type UpdateProps = { goal: ProjectRecord; taskId?: string; reload(): void };

export function ProjectUpdates(props: UpdateProps) {
  const prefs = useProjectPreferences("home");
  return <UpdateFeed {...props} prefs={prefs}/>;
}

export function UpdateFeed({ goal, taskId, reload, prefs }: UpdateProps & { prefs: ReturnType<typeof useProjectPreferences> }) {
  const t = useT(), locale = useLocale();
  const [writing, write] = useState(false);
  const editor = useRef<HTMLTextAreaElement>(null);
  const [replyTo, reply] = useState<string>();
  const [text, setText] = useState("");
  const [next, setNext] = useState("");
  const [help, setHelp] = useState("");
  const [health, setHealth] = useState<ProjectHealth>(() => goal.plan?.posts?.slice().reverse().find(post => post.health)?.health ?? "onTrack");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [expanded, expand] = useState(false);
  const posts = goal.plan?.posts?.filter(p => p.taskId === taskId).reverse() ?? [];
  const canEdit = goal.state === "active" && (taskId ? goal.canEdit : goal.canManage);
  async function submit() {
    if (busy || !text.trim()) return;
    setBusy(true);
    setError("");
    try {
      await projectApi.updateGoal({ projectId: goal.id, expectedVersion: goal.version,
        post: taskId ? { text, taskId, replyTo } : { text, health, next: next.trim() || undefined, help: help.trim() || undefined } });
      reply(undefined);
      setText("");
      setHelp("");
      setNext("");
      write(false);
      reload();
    } catch (reason) { setError(errorText(reason)); }
    finally { setBusy(false); }
  }
  return <section className="pd-updates">
    <header className="prj-bar">
      <strong>{t(taskId ? "projects.delivery.comment" : "projects.delivery.health")}</strong>
      <div className="prj-actions">
        <Follow prefs={prefs} projectId={goal.id} kind={taskId ? "task" : "project"} id={taskId ?? goal.id}/>
        {!taskId && canEdit && !writing && <button type="button" className="primary" onClick={() => write(true)}>{t("projects.delivery.compose")}</button>}
      </div>
    </header>
    {!taskId && !writing && !posts.length && <p className="pd-note">{t("projects.delivery.noUpdates")}</p>}
    {canEdit && (taskId || writing) && <div className="pw-stack">
      {replyTo && <blockquote className="pr-quote">
        <span>{posts.find(p => p.id === replyTo)?.text}</span>
        <button type="button" onClick={() => reply(undefined)}>{t("projects.work.cancel")}</button>
      </blockquote>}
      <textarea ref={editor} autoFocus={!taskId} disabled={busy} rows={taskId ? 2 : 3} maxLength={4000} value={text} placeholder={t(taskId ? "projects.delivery.comment" : "projects.delivery.health")}
        aria-label={t(taskId ? "projects.delivery.comment" : "projects.delivery.health")} onChange={event => setText(event.target.value)}
        onKeyDown={e => { if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); void submit(); } }}/>
      {!taskId && <details className="pd-extra">
        <summary>{t("projects.summary.next")} · {t("projects.delivery.help")}</summary>
        <input value={next} disabled={busy} onChange={e => setNext(e.target.value)} maxLength={4000}
        aria-label={t("projects.summary.next")} placeholder={t("projects.summary.next")}/>
        <input value={help} disabled={busy} onChange={e => setHelp(e.target.value)} maxLength={4000}
        aria-label={t("projects.delivery.help")} placeholder={t("projects.delivery.help")}/>
      </details>}
      <div className="prj-actions">
        {!taskId && <SelectControl disabled={busy} value={health} aria-label={t("projects.delivery.health")} onChange={e => setHealth(e.target.value as ProjectHealth)}>
          {["onTrack", "atRisk", "offTrack"].map(key => <option key={key} value={key}>{t(`projects.delivery.${key}`)}</option>)}
        </SelectControl>}
        {!taskId && <button type="button" disabled={busy} onClick={() => {
          write(false);
          setText("");
          setHelp("");
          setNext("");
          setHealth(posts[0]?.health ?? "onTrack");
          setError("");
        }}>{t("projects.work.cancel")}</button>}
        <button type="button" className="primary" disabled={busy || !text.trim()} onClick={() => void submit()}>{t("projects.delivery.post")}</button>
      </div>
    </div>}
    {error && <p role="alert">{error}</p>}
    {posts.slice(0, expanded ? undefined : 3).map(post => <article key={post.id}>
      <small>{post.health && <b className="pd-health" data-health={post.health}>{t(`projects.delivery.${post.health}`)}</b>}
        {goal.participants.find(p => p.userId === post.author)?.name || post.author} · {displayDateTime(Date.parse(post.at), locale)}</small>
      {post.replyTo && <blockquote className="pr-quote"><span>{posts.find(p => p.id === post.replyTo)?.text}</span></blockquote>}
      <p dir="auto">{post.text}</p>
      {taskId && canEdit && <button type="button" className="text-button" onClick={() => {
        reply(post.id);
        editor.current?.focus();
      }}>{t("projects.work.reply")}</button>}
      {post.next && <p dir="auto"><strong>{t("projects.summary.next")}</strong> · {post.next}</p>}
      {post.help && <p dir="auto"><strong>{t("projects.delivery.help")}</strong> · {post.help}</p>}
    </article>)}
    {!expanded && posts.length > 3 && <button type="button" onClick={() => expand(true)}>{t("projects.nav.more")}</button>}
  </section>;
}
