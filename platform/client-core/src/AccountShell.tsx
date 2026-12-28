import type { User } from "@open-workspace/core/api";
import { lazy, useId, useState } from "react";
import { sessionScope, useSession } from "./account";
import { useAccountGroups } from "./account-apps";
import { Avatar } from "./AccountMenu";
import { appById, personalSettingsRoute } from "./apps";
import type { AppManifest, AppPageProps } from "./apps";
import { PageSurface } from "./frames/PageSurface";
import { InsideAccountShell } from "./home/ProductBar";
import { useT } from "./i18n";
import { accountDisplayName, hasWorkspaceAccounts } from "./self-identity";
import { AppDisplayName, appPath, Modal, ProductIcon } from "./shell";
import { filesPlace } from "./storage";
import { ArrowLeft, Contact, Globe, Menu, Palette, X } from "./ui/icons";
import "./account-page.css";

function NavIcon({ app }: { app: AppManifest }) {
  if (app.Mark) {
    return (
      <span className="account-app-mark" style={{ width: 20, height: 20 }} aria-hidden>
        <app.Mark size={20} menu />
      </span>
    );
  }
  return <ProductIcon kind={app.id} size={20} />;
}

const PersonalSettings = lazy(() => import("./PersonalSettings"));

/** One navigation rail for personal preferences and the account pages contributed by modules. */
export default function AccountShell({ app, route, files, Page }: AppPageProps & { Page: AppManifest["Page"] }) {
  const t = useT();
  const drawerTitleId = useId();
  const who = useSession();
  const groups = useAccountGroups();
  const [drawerOpen, setDrawerOpen] = useState(false);

  const [drawerRoute, setDrawerRoute] = useState(route);
  if (!Object.is(drawerRoute, route)) {
    setDrawerRoute(route);
    setDrawerOpen(false);
  }

  const withAccounts = hasWorkspaceAccounts(who);
  const user: User = who?.principal?.user ?? { id: "local-user", name: "Local user" };
  const name = accountDisplayName(user, withAccounts, t);
  const personal = route === personalSettingsRoute;
  const path = route.split("?")[0];
  const selected =
    app.accountPages?.find((page) => path === page.path) ??
    app.accountPages?.find((page) => page.path.split("/").length > 2 && path.startsWith(page.path + "/"));

  const navContent = (onPick?: () => void) => (
    <nav className="ac-nav" aria-label={t("workspace.account.nav")}>
      <div className="ac-nav-head">
        <Avatar user={user} name={name} size={36} />
        <div>
          <strong>{name}</strong>
          <span>{user.email ?? t(filesPlace().name)}</span>
        </div>
      </div>

      {groups.map((group) => (
        <div key={group.id} className="ac-nav-section">
          <h2 className="ac-nav-label">{t(`workspace.account.section.${group.id}`)}</h2>
          {group.id === "account" && (
            <a
              className="ac-nav-link"
              href={`#${personalSettingsRoute}`}
              aria-current={personal ? "page" : undefined}
              onClick={onPick}
            >
              {withAccounts ? <Contact size={20} /> : <Palette size={20} />}
              <span>{t(withAccounts ? "workspace.profile.preferences" : "workspace.appearance.title")}</span>
            </a>
          )}
          {group.entries.map(({ app: entry, page }) => (
            <a
              key={page?.path ?? entry.id}
              className="ac-nav-link"
              href={page ? "#" + page.path : appPath(entry)}
              aria-current={!personal && entry.id === app.id && page === selected ? "page" : undefined}
              onClick={onPick}
            >
              {page ? (
                <>
                  {page.icon ? <page.icon size={20} /> : <NavIcon app={entry} />}
                  <span>{t(page.label)}</span>
                </>
              ) : entry.id === "settings" ? (
                <>
                  <Globe size={20} />
                  <span>{t("workspace.account.languageAndRegion")}</span>
                </>
              ) : (
                <>
                  <NavIcon app={entry} />
                  <span>
                    <AppDisplayName app={entry} />
                  </span>
                </>
              )}
            </a>
          ))}
        </div>
      ))}

      <div className="ac-nav-foot">
        <a className="ac-nav-link" href="#/files" onClick={onPick}>
          <ArrowLeft size={20} className="ow-mirror" />
          <span>{t("workspace.account.backToWorkspace")}</span>
        </a>
      </div>
    </nav>
  );

  const drawerButton = (
    <button
      type="button"
      className="ph-menu-button ac-drawer-toggle"
      aria-label={t("workspace.account.menu")}
      aria-expanded={drawerOpen}
      onClick={() => setDrawerOpen(true)}
    >
      <Menu size={24} />
    </button>
  );

  return (
    <PageSurface
      mode="workspace"
      app={appById("settings") ?? app}
      className="ph ac-shell"
      barLeading={drawerButton}
      sidebar={<aside className="ac-rail">{navContent()}</aside>}
      chrome={{ bodyClassName: "ac-body", logoHref: `#${personalSettingsRoute}` }}
      overlays={
        drawerOpen && (
          <Modal className="phone-drawer ac-drawer" labelledBy={drawerTitleId} onClose={() => setDrawerOpen(false)}>
            <div className="phone-drawer-head">
              <span id={drawerTitleId}>{t("workspace.account.nav")}</span>
              <button
                type="button"
                className="icon-button"
                aria-label={t("workspace.close")}
                onClick={() => setDrawerOpen(false)}
              >
                <X size={20} />
              </button>
            </div>
            {navContent(() => setDrawerOpen(false))}
          </Modal>
        )
      }
    >
      <div className="ac-content">
        <InsideAccountShell.Provider value={true}>
          {personal ? (
            <PersonalSettings key={sessionScope(who)} user={withAccounts ? user : undefined} />
          ) : (
            <Page key={app.id} app={app} route={route} files={files} />
          )}
        </InsideAccountShell.Provider>
      </div>
    </PageSurface>
  );
}
