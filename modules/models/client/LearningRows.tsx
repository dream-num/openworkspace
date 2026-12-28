import {
  Bolt,
  BookOpen,
  Bookmark,
  ChevronDown,
  Clock3,
  FactCheck,
  Workflow,
} from "@open-workspace/client-core/ui/icons";
import type { ReactNode } from "react";

const icons = {
  knowledge: BookOpen,
  memory: Bookmark,
  skill: Bolt,
  flow: Workflow,
  weekly: Clock3,
  approval: FactCheck,
};
type Kind = keyof typeof icons;

export function LearningMark({ kind }: { kind: Kind }) {
  const Icon = icons[kind];
  return (
    <span className="md-mark" data-kind={kind}>
      <Icon size={20} aria-hidden />
    </span>
  );
}

export function LearningRow({
  kind,
  title,
  subtitle,
  status,
  children,
  expanded,
  toggle,
}: {
  kind: Kind;
  title: ReactNode;
  subtitle?: ReactNode;
  status?: ReactNode;
  children?: ReactNode;
  expanded?: boolean;
  toggle?: () => void;
}) {
  const heading = (
    <>
      <LearningMark kind={kind} />
      <span className="md-line-body">
        <span className="md-line-title">{title}</span>
        {subtitle && <span className="md-caption">{subtitle}</span>}
      </span>
      {status}
      {toggle && <ChevronDown className="md-chevron" size={20} aria-hidden />}
    </>
  );
  return (
    <li className="md-line">
      {toggle ? (
        <details open={expanded}>
          <summary
            className="md-line-head"
            onClick={(event) => {
              event.preventDefault();
              toggle();
            }}
          >
            {heading}
          </summary>
          {expanded && <div className="md-line-panel">{children}</div>}
        </details>
      ) : (
        <div className="md-line-head">{heading}</div>
      )}
    </li>
  );
}
