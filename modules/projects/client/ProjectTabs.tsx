import { useT } from "@open-workspace/client-core/i18n";
import { Check, ChevronDown, Pin } from "@open-workspace/client-core/ui/icons";
import { Popover } from "@open-workspace/client-core/ui/Popover";
import { projectOptionalTabs } from "@open-workspace/core/projects";
import type { ProjectOptionalTab } from "@open-workspace/core/projects";
import { useEffect, useRef, useState } from "react";
import { useCurrentProjectPreferences } from "./use-project-preferences";

const fixed = ["overview", "progress", "communication"] as const;
export const projectTabs = [...fixed, ...projectOptionalTabs] as const;
type Section = (typeof projectTabs)[number];

export function ProjectTabs({
  title,
  section,
  select,
}: {
  title: string;
  section: Section;
  select(tab: Section): void;
}) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const preferences = useCurrentProjectPreferences();
  const pinned = preferences.value?.pinnedTabs ?? [];
  const visible: Section[] = [...fixed, ...pinned];
  const extra = !visible.includes(section);
  const strip = useRef<HTMLDivElement>(null);
  const label = (tab: Section) => t(`projects.nav.${tab}`);

  useEffect(() => {
    strip.current?.querySelector("[aria-current]")?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [section, extra]);

  function toggle(tab: ProjectOptionalTab) {
    const pinnedTabs = pinned.includes(tab) ? pinned.filter((item) => item !== tab) : [...pinned, tab];
    void preferences.save({ ...preferences.value, pinnedTabs });
  }

  return (
    <nav className="prj-tabs" aria-label={title}>
      <div className="prj-tab-strip" ref={strip}>
        {visible.map((tab) => (
          <button
            key={tab}
            type="button"
            className="prj-tab"
            aria-current={section === tab ? "page" : undefined}
            onClick={() => select(tab)}
          >
            {label(tab)}
          </button>
        ))}
      </div>
      <Popover
        open={open}
        onOpenChange={setOpen}
        triggerClassName={extra ? "prj-overflow selected" : "prj-overflow"}
        trigger={
          <>
            <span>{extra ? label(section) : t("projects.nav.more")}</span>
            <ChevronDown size={16} aria-hidden />
          </>
        }
      >
        <div className="prj-menu prj-tab-menu">
          {projectOptionalTabs.map((tab) => {
            const active = pinned.includes(tab);
            const action = t(active ? "projects.nav.unpin" : "projects.nav.pin", { tab: label(tab) });
            return (
              <div key={tab} className="prj-tab-option">
                <button
                  type="button"
                  aria-current={section === tab ? "page" : undefined}
                  onClick={() => {
                    setOpen(false);
                    select(tab);
                  }}
                >
                  {label(tab)}
                  {tab === section && <Check size={16} aria-hidden />}
                </button>
                <button
                  type="button"
                  className="prj-pin"
                  aria-label={action}
                  title={action}
                  aria-pressed={active}
                  disabled={!preferences.value}
                  aria-disabled={preferences.busy}
                  onClick={() => toggle(tab)}
                >
                  <Pin size={18} aria-hidden />
                </button>
              </div>
            );
          })}
          {preferences.error && (
            <p role="alert" className="dc-error">
              {preferences.error}
            </p>
          )}
        </div>
      </Popover>
    </nav>
  );
}
