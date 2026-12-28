import { useT } from "@open-workspace/client-core/i18n";
import { Button } from "@open-workspace/client-core/ui/Button";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import {
  ArrowDown,
  ArrowLeft,
  ArrowUp,
  Check,
  Copy,
  GitBranch,
  Maximize,
  Minimize,
  Play,
  Plus,
  Redo2,
  Send,
  Trash2,
  Undo2,
  Users,
} from "@open-workspace/client-core/ui/icons";
import { approvalAmountFields, approvalAmountRule } from "@open-workspace/core/approvals";
import type { ApprovalChainNode, ApprovalFormField, ApprovalTargetSpec } from "@open-workspace/core/approvals";
import { Fragment, useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent, ReactNode } from "react";
import type { DepartmentOption } from "./api";
import "./workflow.css";

type Path = ApprovalChainNode[];
export type ReviewerKind = ApprovalTargetSpec["kind"] | "amount";
type Slot = { key: string; index: number };
type Snapshot = { nodes: Path; current?: string; folded: string[]; detail: boolean };
interface Props {
  simulate?: () => void;
  defaultLast: boolean;
  nodes: Path;
  fields: ApprovalFormField[];
  departments: DepartmentOption[];
  label: (node: ApprovalChainNode) => string;
  change: (path: Path) => void;
  create: (target: ReviewerKind | "branch") => ApprovalChainNode;
  edit: (node: ApprovalChainNode, change: (next: ApprovalChainNode) => void) => ReactNode;
}

function duplicate(node: ApprovalChainNode): ApprovalChainNode {
  const id = crypto.randomUUID();
  return node.kind === "step"
    ? { ...node, id }
    : {
        ...node,
        id,
        branches: node.branches.map((b) => ({ ...b, id: crypto.randomUUID(), steps: b.steps.map(duplicate) })),
        defaultSteps: (node.defaultSteps ?? []).map(duplicate),
      };
}

export function RouteCanvas({ simulate, defaultLast, nodes, fields, departments, label, change, create, edit }: Props) {
  const t = useT();
  const [current, select] = useState<string | undefined>(() =>
    defaultLast
      ? nodes.at(-1)?.id
      : (nodes.find((n) => n.kind === "branch" || n.target.kind === "department_heads") ?? nodes[0])?.id,
  );
  const [slot, insert] = useState<Slot>();
  const [term, search] = useState("");
  const [history, remember] = useState<Snapshot[]>([]);
  const [redo, forward] = useState<Snapshot[]>([]);
  const typing = useRef<Element | null>(null);
  const [detail, showDetail] = useState(defaultLast);
  const [fullscreen, setFullscreen] = useState(false);
  const frame = useRef<HTMLDivElement>(null);
  const toggle = useRef<HTMLButtonElement>(null);
  const restoreFocus = useRef(false);
  useLayoutEffect(() => {
    if (!fullscreen) {
      if (restoreFocus.current) {
        toggle.current?.focus({ preventScroll: true });
        toggle.current?.scrollIntoView({ block: "nearest", behavior: "instant" });
        restoreFocus.current = false;
      }
      return;
    }
    if (!frame.current) return;
    restoreFocus.current = true;
    // Keep the editor mounted. Only hide its siblings from keyboard navigation.
    // Pickers and simulation keep using the shell's own dialog portals.
    const hidden: HTMLElement[] = [];
    let node: HTMLElement = frame.current;
    while (node.parentElement && node.parentElement !== document.body) {
      for (const sibling of node.parentElement.children) {
        if (sibling !== node && sibling instanceof HTMLElement && !sibling.inert) {
          sibling.inert = true;
          hidden.push(sibling);
        }
      }
      node = node.parentElement;
    }
    toggle.current?.focus({ preventScroll: true });
    return () => {
      for (const sibling of hidden) sibling.inert = false;
    };
  }, [fullscreen]);
  const panel = useRef<HTMLElement>(null);
  const chart = useRef<HTMLDivElement>(null);
  const drag = useRef<Slot | null>(null);
  const [folded, fold] = useState<string[]>([]);
  function focus(target: HTMLElement | null) {
    requestAnimationFrame(() => {
      target?.focus({ preventScroll: true });
      if (target === panel.current && target) target.scrollTop = 0;
      const stacked = !panel.current?.offsetWidth || !chart.current?.offsetWidth;
      target?.scrollIntoView({ block: stacked ? "start" : "nearest", behavior: "instant" });
    });
  }
  function choose(id?: string, at?: Slot) {
    showDetail(true);
    select(id);
    search("");
    insert(at);
    focus(panel.current);
  }
  function snapshot(): Snapshot {
    return { nodes, current, folded, detail: detail && !!current };
  }
  function commit(next: Path) {
    // Keep a continuous edit in one field together, including IME composition.
    const field = document.activeElement;
    const input =
      field && panel.current?.contains(field) && field.matches("input:not([type=checkbox]):not([type=radio]), textarea")
        ? field
        : null;
    if (!input || input !== typing.current) remember([...history.slice(-29), snapshot()]);
    typing.current = input;
    forward([]);
    change(next);
  }
  function travel(back: boolean) {
    const next = (back ? history : redo).at(-1);
    if (!next) return;
    typing.current = null;
    remember(back ? history.slice(0, -1) : [...history, snapshot()]);
    forward(back ? [...redo, snapshot()] : redo.slice(0, -1));
    change(next.nodes);
    insert(undefined);
    select(next.current);
    fold(next.folded);
    showDetail(next.detail);
  }
  function shortcut(event: KeyboardEvent<HTMLDivElement>) {
    if (
      event.defaultPrevented ||
      event.nativeEvent.isComposing ||
      !(event.target instanceof HTMLElement) ||
      !event.currentTarget.contains(event.target)
    )
      return;
    // A dialog can already cover the canvas while focus is still on its trigger.
    if (event.currentTarget.closest('[aria-hidden="true"], [inert]')) return;
    if (event.key === "Escape" && fullscreen) {
      if (event.target.closest('[aria-expanded="true"], [role=dialog], [role=listbox]')) return;
      event.preventDefault();
      setFullscreen(false);
      return;
    }
    if (
      event.altKey ||
      !(event.ctrlKey || event.metaKey) ||
      event.target.closest("input, textarea, select, [contenteditable], [role=combobox], [role=dialog]")
    )
      return;
    const key = event.key.toLowerCase();
    if (key !== "z" && !(key === "y" && event.ctrlKey && !event.shiftKey)) return;
    event.preventDefault();
    travel(key === "z" && !event.shiftKey);
  }
  function summary(node: ApprovalChainNode) {
    if (node.kind === "branch") return t("approvals.author.firstMatch");
    const target = node.target;
    if (approvalAmountRule(target)) return t("approvals.stopRule.until_approval_limit");
    if (target.kind === "department_heads")
      return (
        target.departmentIds
          .map((id) => departments.find((d) => d.id === id)?.name)
          .filter(Boolean)
          .join(t("workspace.departments.separator")) || t("approvals.setup.departments")
      );
    if (target.kind === "department_head" && target.departmentId)
      return departments.find((d) => d.id === target.departmentId)?.displayPath;
    if (target.kind === "manager_chain") return t(`approvals.stopRule.${target.stopRule.kind}`);
    if (target.kind === "manager" && (target.level ?? 1) > 1)
      return t("approvals.author.level", { level: target.level! });
    return t(`approvals.target.${target.kind}`);
  }
  const inspector: ReactNode[] = [];
  function draw(path: Path, key: string, update: (next: Path) => void, depth: number): ReactNode {
    function move(from: number, to: number) {
      if (from === to) return;
      const next = path.slice();
      next.splice(to, 0, ...next.splice(from, 1));
      update(next);
    }
    function plus(index: number) {
      const active = slot?.index === index && slot.key === key;
      if (active) {
        const kinds = [
          "manager",
          "users",
          "department_head",
          "department_heads",
          "branch",
          "manager_chain",
          "amount",
          "organization_head",
          "group",
          "role",
          "template_admins",
        ] as const;
        inspector.push(
          <>
            <h3>{t("approvals.designer.addStep")}</h3>
            <p className="ap-muted">
              {t("approvals.author.position", {
                before: index ? label(path[index - 1]) : t("approvals.author.start"),
                after: index < path.length ? label(path[index]) : t("approvals.author.continue"),
              })}
            </p>
            <input
              type="search"
              aria-label={t("approvals.author.find")}
              placeholder={t("approvals.author.find")}
              value={term}
              onChange={(e) => search(e.target.value)}
            />
            <div className="ap-insert-list">
              {kinds.map((kind) => {
                if (kind === "amount" && !approvalAmountFields(fields).length) return null;
                const title = t(kind === "branch" ? "approvals.designer.addBranch" : `approvals.target.${kind}`);
                const help = t(
                  kind === "amount" ? "approvals.author.until_approval_limit" : `approvals.author.help.${kind}`,
                );
                if (!(title + help).toLocaleLowerCase().includes(term.trim().toLocaleLowerCase())) return null;
                const Mark = kind === "branch" ? GitBranch : Users;
                return (
                  <button
                    type="button"
                    key={kind}
                    onClick={() => {
                      const next = create(kind);
                      update([...path.slice(0, index), next, ...path.slice(index)]);
                      choose(next.id);
                    }}
                  >
                    <Mark size={20} />
                    <span>
                      <strong>{title}</strong>
                      <small>{help}</small>
                    </span>
                  </button>
                );
              })}
            </div>
          </>,
        );
      }
      return (
        <div className="ap-slot">
          <button
            type="button"
            aria-label={t("approvals.author.insert", { index: index + 1 })}
            aria-pressed={active}
            onClick={() => choose(undefined, { key, index })}
          >
            <Plus size={20} />
          </button>
        </div>
      );
    }
    return (
      <div className="ap-route-path">
        {path.map((node, index) => {
          const Mark = node.kind === "branch" ? GitBranch : Users;
          function replace(value: ApprovalChainNode) {
            update(path.map((item, i) => (i === index ? value : item)));
          }
          const active = current === node.id;
          if (active)
            inspector.push(
              <>
                <div className="ap-step-head">
                  <span className="ap-pill">{t("approvals.routing.count", { index: index + 1 })}</span>
                  <div className="ap-row ap-command">
                    <IconButton
                      icon={ArrowUp}
                      disabled={!index}
                      label={t("approvals.routing.up")}
                      onClick={() => move(index, index - 1)}
                    />
                    <IconButton
                      icon={ArrowDown}
                      disabled={index === path.length - 1}
                      label={t("approvals.routing.down")}
                      onClick={() => move(index, index + 1)}
                    />
                    <IconButton
                      icon={Copy}
                      label={t("approvals.author.copy")}
                      onClick={() => {
                        const copy = duplicate(node);
                        update([...path.slice(0, index + 1), copy, ...path.slice(index + 1)]);
                        choose(copy.id);
                      }}
                    />
                    <IconButton
                      icon={Trash2}
                      label={t("approvals.action.remove")}
                      onClick={() => {
                        update(path.filter((item) => item !== node));
                        const adjacent = path[index + 1] ?? path[index - 1];
                        select(adjacent?.id);
                        if (!adjacent) showDetail(false);
                      }}
                    />
                  </div>
                </div>
                {edit(node, replace)}
              </>,
            );
          const hidden = folded.includes(node.id);
          return (
            <Fragment key={node.id}>
              {plus(index)}
              <button
                type="button"
                className="ap-node"
                aria-pressed={active}
                draggable
                onDragStart={(event) => {
                  drag.current = { key, index };
                  event.dataTransfer.setData("text/plain", node.id);
                }}
                onDragOver={(event) => {
                  if (drag.current?.key === key) event.preventDefault();
                }}
                onDragEnd={() => {
                  drag.current = null;
                }}
                onDrop={(event) => {
                  event.preventDefault();
                  if (drag.current?.key === key) move(drag.current.index, index);
                  drag.current = null;
                }}
                onClick={() => choose(node.id)}
              >
                <Mark size={20} />
                <span>
                  <strong>{label(node)}</strong>
                  <small>{summary(node)}</small>
                </span>
                {node.kind === "step" && ["users", "department_heads", "group", "role"].includes(node.target.kind) && (
                  <span className="ap-pill">{t(`approvals.mode.${node.mode}`)}</span>
                )}
              </button>
              {node.kind === "branch" && (
                <>
                  <button
                    className="ap-fold"
                    type="button"
                    aria-expanded={!hidden}
                    onClick={() => {
                      fold(hidden ? folded.filter((id) => id !== node.id) : [...folded, node.id]);
                      choose(node.id);
                    }}
                  >
                    {t(hidden ? "approvals.author.expand" : "approvals.author.collapse")}
                  </button>
                  {!hidden && (
                    <div className="ap-lanes" data-nested={depth > 0}>
                      {node.branches.map((branch, i) => {
                        const when = branch.when;
                        return (
                          <section key={branch.id}>
                            <button type="button" onClick={() => choose(node.id)}>
                              {when.kind === "leaf"
                                ? t("approvals.author.match", {
                                    field: fields.find((f) => f.id === when.field)?.label ?? when.field,
                                    op: t(`approvals.routing.${when.op}`),
                                    value: String(when.value ?? ""),
                                  })
                                : t(`approvals.routing.${when.kind}`)}
                            </button>
                            {draw(
                              branch.steps,
                              key + "/" + node.id + "/" + i,
                              (steps) =>
                                replace({
                                  ...node,
                                  branches: node.branches.map((item, n) => (n === i ? { ...item, steps } : item)),
                                }),
                              depth + 1,
                            )}
                          </section>
                        );
                      })}
                      <section>
                        <strong>{t("approvals.routing.otherwise")}</strong>
                        {!node.defaultSteps?.length && <small>{t("approvals.routing.skip")}</small>}
                        {draw(
                          node.defaultSteps ?? [],
                          key + "/" + node.id + "/else",
                          (defaultSteps) => replace({ ...node, defaultSteps }),
                          depth + 1,
                        )}
                      </section>
                    </div>
                  )}
                </>
              )}
            </Fragment>
          );
        })}
        {plus(path.length)}
      </div>
    );
  }
  // oxlint-disable-next-line react/refs -- Drawing only captures the focus and drag handlers. They read refs when an event fires.
  const path = draw(nodes, "root", commit, 0);
  const modifier = /Mac|iPhone|iPad/.test(navigator.platform) ? "⌘" : "Ctrl";
  const screenLabel = fullscreen ? t("approvals.author.exitFullscreen") : t("approvals.author.enterFullscreen");
  return (
    <div className="ap-route-frame" ref={frame} data-fullscreen={fullscreen || undefined}>
      {/* oxlint-disable-next-line jsx-a11y/no-static-element-interactions -- Undo shortcuts apply to the entire canvas including focused nested commands. */}
      <div className="ap-builder" data-detail={detail || undefined} onKeyDown={shortcut}>
        <fieldset aria-label={t("approvals.designer.nav.chain")} className="ow-group ap-command ap-route-tools">
          <IconButton
            icon={Undo2}
            disabled={!history.length}
            label={t("approvals.author.undo")}
            title={t("approvals.author.undo") + " (" + modifier + "+Z)"}
            aria-keyshortcuts="Control+Z Meta+Z"
            onClick={() => travel(true)}
          />
          <IconButton
            icon={Redo2}
            disabled={!redo.length}
            label={t("approvals.author.redo")}
            title={t("approvals.author.redo") + " (" + modifier + "+Shift+Z)"}
            aria-keyshortcuts="Control+Shift+Z Meta+Shift+Z Control+Y"
            onClick={() => travel(false)}
          />
          <span className="ap-tool-divider" aria-hidden />
          <Button
            icon={GitBranch}
            aria-label={t("approvals.designer.addBranch")}
            title={t("approvals.designer.addBranch")}
            onClick={() => {
              const branch = create("branch");
              commit([...nodes, branch]);
              choose(branch.id);
            }}
          >
            <span>{t("approvals.designer.addBranch")}</span>
          </Button>
          {simulate && (
            <Button
              icon={Play}
              variant="tonal"
              aria-label={t("approvals.author.simulation")}
              title={t("approvals.author.simulation")}
              onClick={simulate}
            >
              <span>{t("approvals.author.simulation")}</span>
            </Button>
          )}
          <IconButton
            ref={toggle}
            icon={fullscreen ? Minimize : Maximize}
            label={screenLabel}
            active={fullscreen}
            aria-pressed={fullscreen}
            aria-keyshortcuts={fullscreen ? "Escape" : undefined}
            title={fullscreen ? screenLabel + " (Esc)" : screenLabel}
            onClick={() => setFullscreen(!fullscreen)}
          />
        </fieldset>
        <div className="ap-map" ref={chart} tabIndex={-1}>
          <div className="ap-marker">
            <Send size={16} />
            {t("approvals.author.start")}
          </div>
          {path}
          <div className="ap-marker">
            <Check size={16} />
            {t("approvals.author.end")}
          </div>
        </div>
        {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- Leaving the inspector closes the current undo group for the edited field. */}
        <aside
          className="ap-inspect"
          ref={panel}
          tabIndex={-1}
          onBlur={() => {
            typing.current = null;
          }}
        >
          <button
            type="button"
            className="ap-return"
            onClick={() => {
              showDetail(false);
              focus(chart.current);
            }}
          >
            <ArrowLeft size={20} />
            {t("approvals.author.back")}
          </button>
          {inspector.at(-1) ?? <p>{t("approvals.author.guide")}</p>}
        </aside>
      </div>
    </div>
  );
}
