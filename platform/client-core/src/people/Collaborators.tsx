import { useRef, useState } from "react";
import type { CSSProperties } from "react";
import { useFormFactor } from "../formFactor";
import { useT } from "../i18n";
import { ChevronDown, X } from "../ui/icons";
import { Popover } from "../ui/Popover";
import { PersonChip } from "./PersonCard";
import "./collaborators.css";

interface Person {
  id: string;
  name?: string;
  picture?: string;
  email?: string;
}

// Keep the hovered row and its neighbours available while inspecting a profile.
function besideRoster(trigger: HTMLElement, card: { width: number; height: number }) {
  const list = trigger.closest(".ow-roster")?.getBoundingClientRect();
  if (!list) return;
  const before = list.left - card.width - 4;
  const after = list.right + 4;
  const rtl = getComputedStyle(trigger).direction === "rtl";
  const left = (rtl ? [after, before] : [before, after]).find((x) => x >= 8 && x + card.width <= window.innerWidth - 8);
  if (left === undefined) return;
  const top = Math.max(8, Math.min(trigger.getBoundingClientRect().top, window.innerHeight - card.height - 8));
  return { left, top, width: card.width };
}

interface CollaboratorProps {
  people: readonly Person[];
  label: string;
  title?: string;
  size?: number;
  defer?: boolean;
}

/** The caller supplies only people the viewer may see, in display order. Sharing stays a separate action. */
export function Collaborators(props: CollaboratorProps) {
  const { people, label, size = 32, defer } = props;
  const phone = useFormFactor() === "mobile";
  const pinnedCardRef = useRef<string | undefined>(undefined);
  if (!people.length) return null;
  const visible = people.slice(0, phone ? 1 : 3);
  const extra = people.length - visible.length;
  return (
    <span
      className="ow-collaborators"
      // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- A named inline collection of controls can sit inside a task label.
      role="group"
      aria-label={label}
      style={{ "--face-size": `${size}px` } as CSSProperties}
    >
      <span className="ow-faces">
        {visible.map((person) => (
          <PersonChip key={person.id} {...person} size={size} avatarOnly defer={defer} pinnedCardRef={pinnedCardRef} />
        ))}
      </span>
      {people.length > 1 && <Roster {...props} extra={extra} />}
    </span>
  );
}

function Roster({ people, label, title = label, defer, extra }: CollaboratorProps & { extra: number }) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const pinnedCardRef = useRef<string | undefined>(undefined);
  return (
    <Popover
      open={open}
      onOpenChange={setOpen}
      triggerLabel={label}
      triggerClassName="ow-roster-button"
      trigger={extra > 0 ? <bdi dir="ltr">+{extra}</bdi> : <ChevronDown size={16} aria-hidden />}
      className="ow-roster"
    >
      <div className="ow-roster-heading">
        <strong>{title}</strong>
        <span>{people.length}</span>
        <button type="button" aria-label={t("workspace.close")} onClick={() => setOpen(false)}>
          <X size={18} aria-hidden />
        </button>
      </div>
      <ul aria-label={title}>
        {people.map((person) => (
          <li key={person.id}>
            <PersonChip {...person} size={32} positionCard={besideRoster} defer={defer} pinnedCardRef={pinnedCardRef} />
          </li>
        ))}
      </ul>
    </Popover>
  );
}
