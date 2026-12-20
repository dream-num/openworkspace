import { Fragment, useRef, useState, type ReactNode } from "react";
import { useT } from "@open-workspace/client-core/i18n";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { ArrowDown, ArrowUp, Check, Copy, GitBranch, Plus, RotateCcw, Send, Trash2, Users } from "@open-workspace/client-core/ui/icons";
import type { ApprovalChainNode, ApprovalFormField, ApprovalTargetSpec } from "@open-workspace/core/approvals";
import type { DepartmentOption } from "./api";
import "./workflow.css";

type Path = ApprovalChainNode[];
type Target = ApprovalTargetSpec["kind"];
type Slot = { key: string; index: number };
interface Props {
  defaultLast: boolean;
  nodes: Path;
  fields: ApprovalFormField[];
  departments: DepartmentOption[];
  label: (node: ApprovalChainNode) => string;
  change: (path: Path) => void;
  create: (target: Target | "branch") => ApprovalChainNode;
  edit: (node: ApprovalChainNode, change: (next: ApprovalChainNode) => void) => ReactNode;
}

function duplicate(node: ApprovalChainNode): ApprovalChainNode {
  const id = crypto.randomUUID();
  return node.kind === "step" ? { ...node, id } : {
    ...node, id, branches: node.branches.map(b => ({ ...b, id: crypto.randomUUID(), steps: b.steps.map(duplicate) })),
    defaultSteps: (node.defaultSteps ?? []).map(duplicate),
  };
}

export function RouteCanvas({ defaultLast, nodes, fields, departments, label, change, create, edit }: Props) {
  const t = useT();
  const [current, select] = useState<string | undefined>(() => defaultLast ? nodes.at(-1)?.id : (nodes.find(n => n.kind === "branch" || n.target.kind === "department_heads") ?? nodes[0])?.id);
  const [slot, insert] = useState<Slot>();
  const [term, search] = useState("");
  const [history, remember] = useState<Path[]>([]);
  const [redo, forward] = useState<Path[]>([]);
  const [detail, showDetail] = useState(defaultLast);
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
  function commit(next: Path) {
    remember([...history.slice(-29), nodes]);
    forward([]);
    change(next);
  }
  function travel(stack: Path[], back: boolean) {
    const next = stack.at(-1);
    if (!next) return;
    remember(back ? history.slice(0, -1) : [...history, nodes]);
    forward(back ? [...redo, nodes] : redo.slice(0, -1));
    change(next);
    insert(undefined);
    select(next[0]?.id);
  }
  function summary(node: ApprovalChainNode) {
    if (node.kind === "branch") return t("approvals.author.firstMatch");
    const target = node.target;
    if (target.kind === "department_heads") return target.departmentIds.map(id => departments.find(d => d.id === id)?.name)
      .filter(Boolean).join(t("workspace.departments.separator")) || t("approvals.setup.departments");
    if (target.kind === "department_head" && target.departmentId) return departments.find(d => d.id === target.departmentId)?.displayPath;
    if (target.kind === "manager_chain") return t(`approvals.stopRule.${target.stopRule.kind}`);
    if (target.kind === "manager" && (target.level ?? 1) > 1) return t("approvals.author.level", { level: target.level! });
    return t(`approvals.target.${target.kind}`);
  }
  let inspector: ReactNode;
  function draw(path: Path, key: string, update: (next: Path) => void, depth: number): ReactNode {
    function move(from: number, to: number) {
      const next = path.slice();
      next.splice(to, 0, ...next.splice(from, 1));
      update(next);
    }
    function plus(index: number) {
      const active = slot?.index === index && slot.key === key;
      if (active) {
        const kinds = ["manager", "users", "department_head", "department_heads", "branch", "manager_chain", "organization_head", "group", "role", "template_admins"] as const;
        inspector = <>
          <h3>{t("approvals.designer.addStep")}</h3>
          <p className="ap-muted">{t("approvals.author.position", {
            before: index ? label(path[index - 1]) : t("approvals.author.start"),
            after: index < path.length ? label(path[index]) : t("approvals.author.continue"),
          })}</p>
          <input type="search" aria-label={t("approvals.author.find")} placeholder={t("approvals.author.find")} value={term} onChange={e => search(e.target.value)}/>
          <div className="ap-insert-list">
            {kinds.map(kind => {
              const title = t(kind === "branch" ? "approvals.designer.addBranch" : `approvals.target.${kind}`);
              const help = t(`approvals.author.help.${kind}`);
              if (!(title + help).toLocaleLowerCase().includes(term.trim().toLocaleLowerCase())) return null;
              const Mark = kind === "branch" ? GitBranch : Users;
              return <button type="button" key={kind} onClick={() => {
                const next = create(kind);
                update([...path.slice(0, index), next, ...path.slice(index)]);
                choose(next.id);
              }}><Mark size={20}/><span><strong>{title}</strong><small>{help}</small></span></button>;
            })}
          </div>
        </>;
      }
      return <div className="ap-slot"><button type="button" aria-label={t("approvals.author.insert", { index: index + 1 })}
        aria-pressed={active} onClick={() => choose(undefined, { key, index })}><Plus size={20}/></button></div>;
    }
    return <div className="ap-route-path">
      {path.map((node, index) => {
        const Mark = node.kind === "branch" ? GitBranch : Users;
        function replace(value: ApprovalChainNode) { update(path.map((item, i) => i === index ? value : item)); }
        const active = current === node.id;
        if (active) inspector = <>
          <div className="ap-step-head"><span className="ap-pill">{t("approvals.routing.count", { index: index + 1 })}</span>
            <div className="ap-row">
              <IconButton icon={ArrowUp} disabled={!index} label={t("approvals.routing.up")} onClick={() => move(index, index - 1)}/>
              <IconButton icon={ArrowDown} disabled={index === path.length - 1} label={t("approvals.routing.down")} onClick={() => move(index, index + 1)}/>
              <IconButton icon={Copy} label={t("approvals.author.copy")} onClick={() => {
                const copy = duplicate(node);
                update([...path.slice(0, index + 1), copy, ...path.slice(index + 1)]);
                choose(copy.id);
              }}/>
              <IconButton icon={Trash2} label={t("approvals.action.remove")} onClick={() => {
                update(path.filter(item => item !== node));
                select((path[index + 1] ?? path[index - 1])?.id);
              }}/>
            </div>
          </div>
          {edit(node, replace)}
        </>;
        const hidden = folded.includes(node.id);
        return <Fragment key={node.id}>
          {plus(index)}
          <button type="button" className="ap-node" aria-pressed={active} draggable
            onDragStart={event => { drag.current = { key, index }; event.dataTransfer.setData("text/plain", node.id); }}
            onDragOver={event => { if (drag.current?.key === key) event.preventDefault(); }}
            onDragEnd={() => { drag.current = null; }}
            onDrop={event => { event.preventDefault(); if (drag.current?.key === key) move(drag.current.index, index); drag.current = null; }}
            onClick={() => choose(node.id)}>
            <Mark size={20}/><span><strong>{label(node)}</strong><small>{summary(node)}</small></span>
            {node.kind === "step" && ["users", "department_heads", "group", "role"].includes(node.target.kind) &&
              <span className="ap-pill">{t(`approvals.mode.${node.mode}`)}</span>}
          </button>
          {node.kind === "branch" && <>
            <button className="ap-fold" type="button" aria-expanded={!hidden}
              onClick={() => { fold(hidden ? folded.filter(id => id !== node.id) : [...folded, node.id]); choose(node.id); }}>
              {t(hidden ? "approvals.author.expand" : "approvals.author.collapse")}
            </button>
            {!hidden && <div className="ap-lanes" data-nested={depth > 0}>
              {node.branches.map((branch, i) => {
                const when = branch.when;
                return <section key={branch.id}>
                  <button type="button" onClick={() => choose(node.id)}>{when.kind === "leaf"
                    ? t("approvals.author.match", { field: fields.find(f => f.id === when.field)?.label ?? when.field,
                      op: t(`approvals.routing.${when.op}`), value: String(when.value ?? "") })
                    : t(`approvals.routing.${when.kind}`)}</button>
                  {draw(branch.steps, key + "/" + node.id + "/" + i, steps => replace({
                    ...node, branches: node.branches.map((item, n) => n === i ? { ...item, steps } : item),
                  }), depth + 1)}
                </section>;
              })}
              <section><strong>{t("approvals.routing.otherwise")}</strong>
                {!node.defaultSteps?.length && <small>{t("approvals.routing.skip")}</small>}
                {draw(node.defaultSteps ?? [], key + "/" + node.id + "/else", defaultSteps => replace({ ...node, defaultSteps }), depth + 1)}
              </section>
            </div>}
          </>}
        </Fragment>;
      })}
      {plus(path.length)}
    </div>;
  }
  const path = draw(nodes, "root", commit, 0);
  return <div className="ap-builder" data-detail={detail || undefined}>
    <div className="ap-map" ref={chart} tabIndex={-1}>
      <div className="ap-row">
        <IconButton icon={RotateCcw} disabled={!history.length} label={t("approvals.author.undo")} onClick={() => travel(history, true)}/>
        <button type="button" disabled={!redo.length} onClick={() => travel(redo, false)}>{t("approvals.author.redo")}</button>
      </div>
      <div className="ap-marker"><Send size={16}/>{t("approvals.author.start")}</div>
      {path}
      <div className="ap-marker"><Check size={16}/>{t("approvals.author.end")}</div>
    </div>
    <aside className="ap-inspect" ref={panel} tabIndex={-1}>
      <button type="button" className="ap-return" onClick={() => { showDetail(false); focus(chart.current); }}>{t("approvals.author.back")}</button>
      {inspector ?? <p>{t("approvals.author.guide")}</p>}
    </aside>
  </div>;
}
