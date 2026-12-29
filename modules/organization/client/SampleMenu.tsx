import { useFeatureSuite, useSession } from "@open-workspace/client-core/account";
import { appById, appName, turnedOff } from "@open-workspace/client-core/apps";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { Compass, FolderKanban } from "@open-workspace/client-core/ui/icons";
import { Menu } from "@open-workspace/client-core/ui/Menu";
import type { MenuEntry } from "@open-workspace/client-core/ui/Menu";
import { FEATURE_SUITES } from "@open-workspace/core/feature-suites";
import type { StarterPackTeam } from "@open-workspace/core/starter-packs";
import "./demo-sharing.css";

/** Offer the next steps in the opening conversation without requiring Projects or changing the user's desk. */
export default function SampleMenu({ team }: { team: StarterPackTeam }) {
  const t = useT();
  const locale = useLocale();
  const session = useSession();
  const projects = useFeatureSuite(FEATURE_SUITES.projectsCore);
  const entries: MenuEntry[] = [];
  function link(id: string, route: string, label?: string) {
    const app = appById(id);
    if (!app || app.state === "planned" || turnedOff(app, session?.servicesOff)) return;
    entries.push({
      id: route,
      label: label ?? appName(app, locale),
      icon: route === "#/projects" ? FolderKanban : app.icon,
      onSelect: () => {
        location.hash = route;
      },
    });
  }
  if (projects && team.projectId) {
    link("projects", "#/projects/p/" + encodeURIComponent(team.projectId), t("organization.demo.overview"));
    link("projects", "#/projects", t("organization.demo.allProjects"));
  }
  if (team.inbox) link("groups", "#/groups/" + encodeURIComponent(team.inbox.id), team.inbox.name);
  if (team.eventIds.length) link("calendar", "#/calendar");
  link("workbench", "#/workbench");
  if (!entries.length) return null;
  const label = t("organization.demo.explore");
  return (
    <Menu
      className="og-sample-menu-popup"
      triggerClassName="og-sample-menu"
      triggerLabel={label}
      trigger={
        <>
          <Compass size={18} aria-hidden />
          <span>{label}</span>
        </>
      }
      entries={entries}
    />
  );
}
