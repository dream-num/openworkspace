import { useT } from "@open-workspace/client-core/i18n";
import { ProductIcon } from "@open-workspace/client-core/shell";
import {
  CalendarDays,
  Check,
  ChevronLeft,
  ChevronRight,
  FolderKanban,
  FolderOpen,
  Layers,
  Link,
  Paperclip,
  Search,
  Settings,
  X,
} from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import type { ProjectSelection } from "@open-workspace/copilot-contracts";
import { CONTEXT_MAX_RESOURCES } from "@open-workspace/core/surface";
import { useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent, ReactNode } from "react";
import { composerApps } from "./composer-apps";
import { rememberProject, useMatchingProjects } from "./ProjectMentions";
import type { usePromptDraft } from "./PromptDraft";
import { loadSkills, useSkills } from "./skill-store";
import { SkillIcon } from "./SkillChip";
import { appSources, matchesSource, sourceKey } from "./turn-sources";
import type { useTurnSources } from "./turn-sources";
import { SourceIcon } from "./TurnSources";

type Kind = "project" | "skill" | "app" | "connection";
type Item = {
  id: string;
  name: string;
  detail?: string;
  hint?: string;
  icon: ReactNode;
  checked?: boolean;
  disabled?: boolean;
  pick(): void;
};

interface Props {
  prompt: ReturnType<typeof usePromptDraft>;
  sources: ReturnType<typeof useTurnSources>;
  projectScope?: string;
  selectedProjects: ProjectSelection[];
  offerSources: boolean;
  offerEditors?: boolean;
  sourceConflict?: string;
  canAttach: boolean;
  removeSources?: string;
  close(): void;
  schedule?: () => void;
  upload(): void;
  drive(): void;
  showConnections: boolean;
  manage(): void;
}

/** The input keeps its selection mirror while focus is in this menu. Nothing
 * is written into the draft until the person actually chooses an item. */
export function ComposerMenu(props: Props) {
  const { prompt, sources, selectedProjects, projectScope, close } = props;
  const t = useT();
  const root = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const [kind, setKind] = useState<Kind | undefined>(props.showConnections ? "connection" : undefined);
  const [search, setSearch] = useState<string>();
  const filter = search?.trim().toLocaleLowerCase() ?? "";
  const projects = useMatchingProjects(kind === "project" ? filter : undefined, projectScope);
  const { skills, error } = useSkills();
  const atLimit = selectedProjects.length + sources.selected.length >= CONTEXT_MAX_RESOURCES;
  const heading =
    kind === "project"
      ? t("copilot.project.group")
      : kind === "skill"
        ? t("copilot.composer.skills")
        : kind === "connection"
          ? t("copilot.bp29.mode.connectors")
          : t("workspace.apps");
  const placeholder =
    kind === "project"
      ? t("copilot.project.find")
      : kind === "skill"
        ? t("copilot.composer.findSkill")
        : t("copilot.source.find");
  const searching = search !== undefined;
  const reset = () => {
    setSearch(undefined);
    setKind(undefined);
  };

  useLayoutEffect(() => {
    const menu = root.current;
    const composer = menu?.closest(".cp-composer");
    const conversation = composer?.closest(".cp-conversation");
    if (!menu || !composer || !conversation) return;
    const measure = () => {
      const room = composer.getBoundingClientRect().top - Math.max(0, conversation.getBoundingClientRect().top);
      menu.style.maxHeight = Math.max(0, room - 16) + "px";
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(composer);
    observer.observe(conversation);
    return () => observer.disconnect();
  }, []);
  useLayoutEffect(() => {
    const menu = root.current;
    if (!menu) return;
    if (searching) menu.querySelector("input")?.focus();
    else menu.focus({ preventScroll: true });
  }, [kind, searching]);
  useLayoutEffect(() => {
    if (list.current) list.current.scrollTop = 0;
  }, [kind, filter, kind === "project" ? projects.key : undefined]);

  function keys(event: KeyboardEvent<HTMLDivElement>) {
    if (event.nativeEvent.isComposing) return;
    const { key } = event;
    const fromInput = event.target instanceof HTMLInputElement;
    const buttons = [...event.currentTarget.querySelectorAll<HTMLButtonElement>("button[role^=menuitem]:enabled")];
    const at = buttons.findIndex((b) => b === event.target);
    if (key === "Escape" || (!fromInput && key === "ArrowLeft" && kind)) {
      if (searching) setSearch(undefined);
      else if (kind) reset();
      else {
        close();
        prompt.focus();
      }
    } else if (key === "ArrowDown" || key === "ArrowUp" || (!fromInput && (key === "Home" || key === "End"))) {
      const next =
        key === "Home"
          ? 0
          : key === "End"
            ? buttons.length - 1
            : key === "ArrowUp"
              ? at <= 0
                ? buttons.length - 1
                : at - 1
              : (at + 1) % buttons.length;
      buttons[next]?.focus({ preventScroll: true });
      const item = buttons[next],
        container = list.current ?? root.current;
      if (container && item && container.contains(item)) {
        const bounds = container.getBoundingClientRect(),
          rect = item.getBoundingClientRect();
        if (rect.top < bounds.top) container.scrollTop -= bounds.top - rect.top;
        if (rect.bottom > bounds.bottom) container.scrollTop += rect.bottom - bounds.bottom;
      }
    } else if (key === "ArrowRight" && !fromInput && buttons[at]?.getAttribute("aria-haspopup") === "menu")
      buttons[at].click();
    else if (key === "Enter" && fromInput) list.current?.querySelector<HTMLButtonElement>("button:enabled")?.click();
    else if (
      kind &&
      !fromInput &&
      !event.metaKey &&
      !event.ctrlKey &&
      !event.altKey &&
      key.length === 1 &&
      key !== " "
    ) {
      setSearch((search ?? "") + key);
      root.current?.querySelector("input")?.focus();
    } else return;
    event.preventDefault();
    event.stopPropagation();
  }

  function insert(name: string, projectId?: string) {
    const field = prompt.field.current;
    const at = field?.selectionStart ?? prompt.text.length;
    close();
    const already = prompt.tokens.some((token) =>
      token.kind === "project"
        ? token.projectId === projectId
        : !projectId && prompt.text.slice(token.start, token.end).trim() === "@" + name,
    );
    if (already) {
      prompt.focus();
      return;
    }
    if (projectId) rememberProject(projectScope, projectId);
    prompt.replace(
      at,
      field?.selectionEnd ?? at,
      "@" + name + " ",
      projectId ? { kind: "project", projectId } : { kind: "skill" },
    );
  }

  const items: Item[] = [];
  const editors = kind === "app" && props.offerEditors ? composerApps(filter) : [];
  let loading = false,
    failed = false;
  if (kind === "project") {
    loading = Boolean(projects.loading);
    failed = Boolean(projects.failed);
    const titles = new Map<string, number>();
    for (const row of projects.rows) titles.set(row.title, (titles.get(row.title) ?? 0) + 1);
    for (const row of projects.rows) {
      const checked = selectedProjects.some((project) => project.projectId === row.id);
      const owner =
        (titles.get(row.title) ?? 0) > 1 || (filter && row.owner?.toLocaleLowerCase().includes(filter))
          ? row.owner || t(`copilot.project.${row.scope}`)
          : undefined;
      const status =
        row.state === "archived"
          ? t("copilot.project.archived")
          : row.state === "cancelled"
            ? t("copilot.project.cancelled")
            : undefined;
      items.push({
        id: row.id,
        name: row.title,
        detail: status || owner,
        hint: [row.title, owner, status].filter(Boolean).join(" · "),
        icon: <FolderKanban size={18} />,
        checked,
        disabled: !checked && atLimit,
        pick: () => insert(row.title, row.id),
      });
    }
  } else if (kind === "skill") {
    failed = Boolean(error);
    loading = !failed && !skills;
    for (const skill of skills ?? []) {
      if (
        !skill.active ||
        ![skill.name, skill.slug, skill.description].some((value) => value?.toLocaleLowerCase().includes(filter))
      )
        continue;
      items.push({
        id: skill.id,
        name: skill.name,
        icon: <SkillIcon size={18} />,
        checked: prompt.tokens.some(
          (token) => token.kind === "skill" && prompt.text.slice(token.start, token.end).trim() === "@" + skill.name,
        ),
        pick: () => insert(skill.name),
      });
    }
  } else if (kind === "app" || kind === "connection") {
    failed = Boolean(sources.catalog?.error);
    loading = !sources.catalog;
    const entries = sources.catalog?.entries ?? [];
    const options =
      kind === "connection"
        ? entries.filter((option) => option.selection.kind === "connection")
        : filter
          ? entries.filter((option) => option.selection.kind === "workspace")
          : appSources(entries);
    for (const option of options) {
      if (!matchesSource(option, filter)) continue;
      const id = sourceKey(option.selection);
      const checked = sources.chosen.has(id);
      // oxlint-disable-next-line react/refs -- The selection callback restores focus only when a source is picked.
      items.push({
        id,
        name: option.name,
        detail: option.detail,
        icon: <SourceIcon option={option} size={18} />,
        checked,
        disabled: !checked && atLimit,
        pick: () => {
          if (checked) sources.remove(option.selection);
          else sources.add(option);
          if (searching) root.current?.querySelector("input")?.focus();
        },
      });
    }
  }

  function branch(key: Kind, name: string, icon: ReactNode, disabled?: string) {
    return (
      <button
        type="button"
        className="cp-menu-item"
        role="menuitem"
        aria-haspopup="menu"
        disabled={!!disabled}
        title={disabled}
        onClick={() => {
          setSearch(undefined);
          setKind(key);
        }}
      >
        {icon}
        <span>{name}</span>
        <ChevronRight size={16} />
      </button>
    );
  }
  const files = props.canAttach || props.removeSources;
  const connectors =
    sources.catalog?.manage || sources.catalog?.entries.some((option) => option.selection.kind === "connection");
  function emptyLabel() {
    if (kind === "project") return t("copilot.project.empty");
    if (kind === "skill") return t("copilot.composer.noSkills");
    return t(kind === "connection" && !filter ? "copilot.composer.noConnections" : "copilot.source.empty");
  }
  return (
    <div
      ref={root}
      className="cp-popover-menu cp-composer-menu"
      role="menu"
      aria-label={t("copilot.composer.add")}
      tabIndex={-1}
      onKeyDown={keys}
    >
      {!kind ? (
        <>
          {files && (
            <>
              <button
                type="button"
                role="menuitem"
                className="cp-menu-item"
                disabled={!props.canAttach}
                title={props.removeSources}
                onClick={() => {
                  close();
                  props.upload();
                }}
              >
                <Paperclip size={18} />
                <span>{t("copilot.composer.uploadFromComputer")}</span>
              </button>
              <button
                type="button"
                role="menuitem"
                className="cp-menu-item"
                disabled={!props.canAttach}
                title={props.removeSources}
                onClick={() => {
                  close();
                  props.drive();
                }}
              >
                <FolderOpen size={18} />
                <span>{t("copilot.composer.addFromDrive")}</span>
              </button>
              <hr className="cp-menu-divider" />
            </>
          )}
          {projects.available && branch("project", t("copilot.project.group"), <FolderKanban size={18} />)}
          {branch(
            "skill",
            t("copilot.composer.skills"),
            <SkillIcon size={18} />,
            selectedProjects.length ? undefined : props.removeSources,
          )}
          {props.offerSources && branch("app", t("workspace.apps"), <Layers size={18} />, props.sourceConflict)}
          {props.offerSources &&
            connectors &&
            branch(
              "connection",
              t("copilot.bp29.mode.connectors"),
              <Link size={18} />,
              selectedProjects.length ? t("copilot.composer.leaveProject") : props.sourceConflict,
            )}
          {props.schedule && (
            <>
              <hr className="cp-menu-divider" />
              <button
                type="button"
                role="menuitem"
                className="cp-menu-item"
                aria-haspopup="dialog"
                onClick={() => {
                  close();
                  props.schedule?.();
                }}
              >
                <CalendarDays size={18} />
                <span>
                  {t(selectedProjects.length === 1 ? "copilot.composer.scheduleProject" : "copilot.composer.schedule")}
                </span>
              </button>
            </>
          )}
        </>
      ) : (
        <>
          <div className="cp-menu-head">
            <button
              type="button"
              className="cp-menu-item"
              aria-label={searching ? heading : undefined}
              onClick={searching ? () => setSearch(undefined) : reset}
            >
              <ChevronLeft size={18} />
              {!searching && <span>{heading}</span>}
            </button>
            {searching && (
              <input
                type="search"
                aria-label={placeholder}
                placeholder={placeholder}
                value={search}
                maxLength={240}
                onChange={(event) => setSearch(event.target.value)}
              />
            )}
            <button
              type="button"
              className="cp-icon"
              aria-label={searching ? t("workspace.close") : placeholder}
              onClick={() => setSearch(searching ? undefined : "")}
            >
              {searching ? <X size={18} /> : <Search size={18} />}
            </button>
          </div>
          <hr className="cp-menu-divider" />
          {/* A fieldset uses an anonymous content box. Keep scrolling on the element the menu can control. */}
          <div
            className="cp-menu-choices"
            data-kind={kind}
            ref={list}
            onScroll={(event) => {
              if (kind === "project") projects.scroll(event.currentTarget);
            }}
          >
            <fieldset className="ow-group" aria-label={heading}>
              {editors.length > 0 && (
                <>
                  <div className="cp-mention-label">{t("copilot.composer.editors")}</div>
                  <div className="cp-editor-choices">
                    {editors.map(({ id, name }) => (
                      <button
                        type="button"
                        key={id}
                        className="cp-menu-item"
                        role="menuitem"
                        onClick={() => {
                          const field = prompt.field.current;
                          const at = field?.selectionStart ?? prompt.text.length;
                          close();
                          prompt.replace(at, field?.selectionEnd ?? at, "@" + name + " ", { kind: "app", app: id });
                        }}
                      >
                        <ProductIcon kind={id} size={18} menu />
                        <span>{name}</span>
                      </button>
                    ))}
                  </div>
                  {items.length > 0 && <div className="cp-mention-label">{t("copilot.source.workspace")}</div>}
                </>
              )}
              {items.map((item) => (
                <button
                  type="button"
                  className="cp-menu-item"
                  role="menuitemcheckbox"
                  aria-checked={Boolean(item.checked)}
                  key={item.id}
                  title={
                    item.disabled
                      ? t("copilot.project.limit", { count: CONTEXT_MAX_RESOURCES })
                      : (item.hint ?? [item.name, item.detail].filter(Boolean).join(" · "))
                  }
                  disabled={item.disabled}
                  onClick={item.pick}
                >
                  {item.icon}
                  <span>
                    {item.name}
                    {kind === "connection" && <small>{item.detail}</small>}
                  </span>
                  {kind !== "connection" && item.detail && <small>{item.detail}</small>}
                  {item.checked && <Check size={16} />}
                </button>
              ))}
              {loading && <LoadingBar label={t("copilot.loading")} />}
              {failed && (
                <button
                  className="cp-menu-item"
                  type="button"
                  role="menuitem"
                  onClick={
                    kind === "project" ? projects.next : kind === "skill" ? () => loadSkills(true) : sources.refresh
                  }
                >
                  {t("workspace.tryAgain")}
                </button>
              )}
              {!loading && !failed && !items.length && !editors.length && (
                <div>
                  <output>{emptyLabel()}</output>
                </div>
              )}
            </fieldset>
          </div>
          {kind === "connection" && sources.catalog?.manage && (
            <div className="cp-menu-actions">
              <button
                type="button"
                role="menuitem"
                className="cp-menu-item"
                aria-haspopup="dialog"
                onClick={props.manage}
              >
                <Settings size={18} />
                <span>{t("copilot.source.manage")}</span>
              </button>
            </div>
          )}
        </>
      )}
    </div>
  );
}
