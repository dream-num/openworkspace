import { createElement, createContext, useContext, useRef } from "react";
import type { HTMLAttributes, ReactNode, RefObject } from "react";
import { useT } from "../i18n";
import { composing } from "../text";
import { Search, SlidersHorizontal, X } from "../ui/icons";
import { pageSurfaceFrame } from "./own";
import type { PageSurfaceProps } from "./places";
import { useRegisterPageSurface } from "./shell-store";

/** The pack may already put the action in its header. Otherwise only the list below it scrolls. */
export function SurfaceSidebar({
  as: Tag = "nav",
  action,
  listClassName,
  children,
  ...props
}: HTMLAttributes<HTMLElement> & {
  as?: "nav" | "aside" | "div";
  action?: ReactNode;
  listClassName?: string;
}) {
  return (
    <Tag {...props}>
      {action}
      <div className={listClassName ? `ow-sidebar-list ${listClassName}` : "ow-sidebar-list"}>{children}</div>
    </Tag>
  );
}

/** Standard search input used in `PageSurface` `barSearch` places (renders as `.ph-search` in inline bars and lifts cleanly to topBar in persistent shells). */
export function SurfaceSearchBox({
  label,
  value,
  maxLength,
  onChange,
  onSearch,
  advanced,
}: {
  label: string;
  value: string;
  maxLength?: number;
  onChange: (value: string) => void;
  onSearch?: () => void;
  advanced?: { open: boolean; active: boolean; toggle(): void; input: RefObject<HTMLInputElement | null> };
}) {
  const t = useT();
  const fallback = useRef<HTMLInputElement>(null);
  const field = advanced?.input ?? fallback;
  return (
    <form
      // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- This form owns Enter submission and the interface packs size the search landmark itself.
      role="search"
      className="ph-search"
      onSubmit={(event) => {
        event.preventDefault();
        field.current?.focus();
        if (value.trim()) onSearch?.();
      }}
    >
      <button type="submit" aria-label={t("workspace.search")} title={t("workspace.search")}>
        <Search size={24} />
      </button>
      <input
        ref={field}
        type="search"
        placeholder={label}
        aria-label={label}
        maxLength={maxLength}
        value={value}
        onChange={(event) => onChange(event.target.value)}
        onKeyDown={(event) => {
          if (advanced && event.key === "Escape" && !composing(event)) {
            event.preventDefault();
            onChange("");
          }
        }}
      />
      {(value || advanced?.active) && (
        <button
          type="button"
          aria-label={t("workspace.clearSearch")}
          title={t("workspace.clearSearch")}
          onClick={() => {
            onChange("");
            field.current?.focus();
          }}
        >
          <X size={24} />
        </button>
      )}
      {advanced && (
        <button
          type="button"
          aria-label={t("workspace.search.advanced")}
          title={t("workspace.search.advanced")}
          aria-expanded={advanced.open}
          onClick={advanced.toggle}
        >
          <SlidersHorizontal size={24} />
        </button>
      )}
    </form>
  );
}

/**
 * Indicates that the current subtree is already rendered inside a `<PageSurface>` so nested legacy components
 * (such as an inner `ProductBar` inside an account page) do not duplicate the workspace bar.
 */
export const InsidePageSurface = createContext(false);

export const useInsidePageSurface = () => useContext(InsidePageSurface);

/**
 * Declarative page regions (U6, docs/design/interface-packs.md, section 4.2). Every signed-in workspace or file page
 * renders `<PageSurface>` and names its semantic regions (`mode`, `sidebar`, `barSearch`, `barNavigation`,
 * `barActions`, `helpExtras`, `accountItems`, `children`). The active interface pack decides where each region stands.
 */
export function PageSurface(props: PageSurfaceProps) {
  const nested = useInsidePageSurface();
  const active = !nested && props.mode !== "outside";
  useRegisterPageSurface(
    active,
    {
      mode: props.mode === "outside" ? "workspace" : props.mode,
      hasSidebar: Boolean(props.sidebar),
      appId: props.app?.id,
    },
    {
      barSearch: props.barSearch,
      onSearchShortcut: props.onSearchShortcut,
      shortcuts: props.shortcuts,
      assistantTool: props.assistantTool,
      assistantStarters: props.assistantStarters,
      helpExtras: props.helpExtras,
      accountStatus: props.accountStatus,
      accountItems: props.accountItems,
      accountOrganization: props.accountOrganization,
      title: props.title,
    },
  );
  if (nested) {
    // Nested inside an enclosing PageSurface (such as AccountShell wrapping Notifications): avoid a duplicate outer bar/sheet.
    const Tag = props.chrome?.as ?? "div";
    if (!props.className && !props.sidebar && !props.aside && !props.overlays && !props.rootRef && !props.style) {
      return <>{props.children}</>;
    }
    return (
      <Tag ref={props.rootRef as never} className={props.className} style={props.style}>
        {props.sidebar}
        {props.children}
        {props.aside}
        {props.overlays}
      </Tag>
    );
  }
  const Frame = pageSurfaceFrame();
  return <InsidePageSurface.Provider value={true}>{createElement(Frame, { ...props })}</InsidePageSurface.Provider>;
}
