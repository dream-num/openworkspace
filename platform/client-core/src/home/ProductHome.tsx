import { isOrgTemplateKind } from "@open-workspace/core/document-management";
import type { CreationPolicy, OrgTemplateSummary } from "@open-workspace/core/document-management";
import { Fragment, useEffect, useRef, useState } from "react";
import type { CSSProperties, ReactNode } from "react";
import { AccountMenu } from "../AccountMenu";
import { appName, apps, describe, homeApp, templateText } from "../apps";
import type { AppManifest, AppPageProps } from "../apps";
import { callCapability } from "../capabilities";
import { Cover } from "../covers";
import { useFileImport, useImportNotice } from "../editor/use-file-import";
import { FilePicker } from "../files/FilePicker";
import { homeFrame, shellBarFrame } from "../frames/own";
import { PageSurface } from "../frames/PageSurface";
import { nounParams, useLocale, useT } from "../i18n";
import { Miniature } from "../Miniature";
import { activityCalendar, formatActivity, isTrashed } from "../model";
import type { WorkspaceFile } from "../model";
import { byName, nameFilter } from "../names";
import { arrangeNavigation, NAVIGATION_SEPARATOR } from "../navigation";
import type { NavigationEntry } from "../navigation";
import { AppPanels } from "../panels";
import { useSharing } from "../sharing";
import { appPath, AppsLauncher, errorText, FileDialog, filePath, Popover, ProductIcon } from "../shell";
import { createFile, filesChanged, filesPlace, markFreshFile, sharingHere, updateFile } from "../storage";
import { composing, UserText } from "../text";
import { Button } from "../ui/Button";
import {
  ArrowDownAZ,
  Check,
  ChevronsDownUp,
  ChevronsUpDown,
  CircleCheck,
  CircleHelp,
  EllipsisVertical,
  ExternalLink,
  FileUp,
  Folder,
  LayoutGrid,
  List,
  Menu,
  Plus,
  Search,
  Settings,
  Trash2,
  Type,
  X,
} from "../ui/icons";
import { scheduleLoad } from "../ui/lifecycle";
import { HelpDialog, PhoneDrawer, SettingsDialog } from "./dialogs";
import { useOfflineFiles, toggleFileOffline } from "./offline";
import { useFileLayout, usePreference, writePreference } from "./preferences";
import { StarterGalleryStatus, TemplateRow, useStarterGallery } from "./TemplateRow";

const owners = {
  anyone: "workspace.owner.anyone",
  me: "workspace.owner.me",
  others: "workspace.owner.others",
} as const;
const sorts = {
  opened: "workspace.sort.opened",
  modifiedByMe: "workspace.sort.modifiedByMe",
  modified: "workspace.sort.modified",
  title: "workspace.sort.title",
} as const;
type Owner = keyof typeof owners;
type Sort = keyof typeof sorts;

/** The sections of the list layout: activity grouped the way the Google home screens group it. */
function groupByDay(files: WorkspaceFile[], time: (file: WorkspaceFile) => number | undefined) {
  const calendar = activityCalendar();
  const sections = [
    { label: "workspace.section.today", from: calendar.daysAgo(0) },
    { label: "workspace.section.yesterday", from: calendar.daysAgo(1) },
    { label: "workspace.section.week", from: calendar.daysAgo(7) },
    { label: "workspace.section.month", from: calendar.daysAgo(30) },
    { label: "workspace.section.earlier", from: -Infinity },
  ].map((section) => ({ ...section, files: [] as WorkspaceFile[] }));
  for (const file of files) sections.find((section) => (time(file) ?? -Infinity) >= section.from)?.files.push(file);
  return sections.filter((section) => section.files.length);
}

/** An entry of the drawer, with what draws it. */
interface DrawerEntry extends NavigationEntry {
  node: ReactNode;
}

/**
 * The home page of an app that makes files: a place to start one from a template and to return to recent ones.
 * Any such app can use it as its page; it shows the first kind of file the app declares.
 */
export default function ProductHome({ app, files }: AppPageProps) {
  const t = useT();
  const sharing = useSharing(files);
  const locale = useLocale();
  const made = app.kinds?.[0];
  if (!made) throw new Error(`${app.name} makes no files, so it needs a page of its own.`);
  const kind = made.id;
  const product = appName(app, locale);
  const { label, plural } = describe(kind, locale);
  const [query, setQuery] = useState("");
  const [owner, setOwner] = useState<Owner>("anyone");
  const [drawer, setDrawer] = useState(false);
  const [gallery, setGallery] = useState(false);
  const [templateTab, setTemplateTab] = useState<"general" | "org">("general");
  const [orgTemplates, setOrgTemplates] = useState<OrgTemplateSummary[]>([]);
  const [creationPolicy, setCreationPolicy] = useState<CreationPolicy>();
  const [dialog, setDialog] = useState<"picker" | "settings" | "help">();
  const [renaming, setRenaming] = useState<WorkspaceFile>();
  const [notice, setNotice] = useState("");
  const [error, setError] = useState("");
  const search = useRef<HTMLInputElement>(null);
  const drawerPanel = useRef<HTMLElement>(null);
  const { phone, view, setView } = useFileLayout();
  const navButton = useRef<HTMLButtonElement>(null);
  const storedSort = usePreference("home-sort");
  const offlineFiles = useOfflineFiles();
  const sort: Sort = storedSort && storedSort in sorts ? (storedSort as Sort) : "opened";
  const templatesHidden = usePreference("templates") === "hidden";
  const supportsOrgTemplates =
    sharingHere() && isOrgTemplateKind(kind) && apps().some((entry) => entry.service === "office");
  const starters = useStarterGallery(kind, supportsOrgTemplates);

  useEffect(
    () =>
      scheduleLoad(() => {
        setTemplateTab("general");
        setGallery(false);
        setOrgTemplates([]);
        if (!sharingHere()) return;
        let active = true;
        callCapability<CreationPolicy>("drive.policy.creation.get")
          .then((policy) => {
            if (active) setCreationPolicy(policy);
          })
          .catch(() => undefined);
        if (supportsOrgTemplates) {
          callCapability<OrgTemplateSummary[]>("office.template.org.list", { kind })
            .then((list) => {
              if (active) setOrgTemplates(list);
            })
            .catch(() => undefined);
        }
        return () => {
          active = false;
        };
      }),
    [kind, supportsOrgTemplates],
  );

  const creationDisabledReason = creationPolicy
    ? !creationPolicy.allowFileCreation
      ? (creationPolicy.reason ?? t("workspace.creationDisabled"))
      : creationPolicy.disabledKinds[kind]
    : undefined;
  const mayCreateHere = !creationDisabledReason;
  const importNotice = useImportNotice();
  const importer = useFileImport(kind, null, importNotice);
  const importDisabled = creationDisabledReason ?? (!sharingHere() ? t("workspace.unavailable.offline") : undefined);

  useEffect(() => {
    function keys(event: KeyboardEvent) {
      if (event.defaultPrevented || composing(event)) return;
      const typing = (event.target as HTMLElement).closest?.("input, textarea, select, [contenteditable]");
      if (
        (event.key === "/" && !typing && !event.ctrlKey && !event.metaKey && !event.altKey) ||
        ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k")
      ) {
        event.preventDefault();
        search.current?.focus();
      } else if (event.key === "Escape") setDrawer(false);
    }
    window.addEventListener("keydown", keys);
    return () => window.removeEventListener("keydown", keys);
  }, []);
  useEffect(() => {
    if (drawer && !phone) drawerPanel.current?.querySelector<HTMLElement>("a:not(.ph-drawer-head)")?.focus();
  }, [drawer, phone]);
  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(""), 3300);
    return () => window.clearTimeout(timer);
  }, [notice]);

  async function perform(operation: () => Promise<unknown>, message?: string) {
    setError("");
    try {
      await operation();
      if (message) setNotice(message);
    } catch (error) {
      setError(errorText(error));
    }
  }
  function create(templateId?: string) {
    if (!mayCreateHere) {
      setError(creationDisabledReason ?? t("workspace.creationDisabled"));
      return Promise.resolve();
    }
    const template = made!.templates?.find((entry) => entry.id === templateId);
    return perform(async () => {
      const file = await createFile(kind, null, {
        templateId,
        name: template ? templateText(kind, template, "name", locale) : describe(kind, locale).title,
      });
      markFreshFile(file.id);
      window.location.hash = filePath(file);
    });
  }
  function createFromOrgTemplate(template: OrgTemplateSummary) {
    if (!mayCreateHere) {
      setError(creationDisabledReason ?? t("workspace.creationDisabled"));
      return Promise.resolve();
    }
    return perform(async () => {
      const file = await callCapability<WorkspaceFile>("office.template.org.use", { id: template.id });
      markFreshFile(file.id);
      filesChanged();
      window.location.hash = filePath(file);
    });
  }

  const searching = Boolean(query.trim());
  const byOpening = sort === "opened" || sort === "title";
  // Imports appear in Recent as soon as they are created, even before their first opening.
  const activity = (file: WorkspaceFile) => (byOpening ? (file.openedAt ?? file.createdAt) : file.modifiedAt);
  // Every file of a local workspace belongs to the person using it; other owners arrive with the server.
  // Names are found by the rules of their own language and ordered by the interface language's collation (GLB-047, GLB-048).
  const matches = nameFilter(query, locale);
  const inOrder = byName(locale);
  const shown =
    owner === "others"
      ? []
      : files
          .filter((file) => file.kind === kind && !isTrashed(files, file) && matches(file.name))
          .sort((left, right) =>
            sort === "title"
              ? inOrder(left, right)
              : (activity(right) ?? 0) - (activity(left) ?? 0) || right.modifiedAt - left.modifiedAt,
          );
  const activityText = (file: WorkspaceFile) => {
    const time = activity(file);
    return time ? formatActivity(time, locale) : "—";
  };
  // Keep Blank and recent files available while checking the current gallery's audience.
  const productTemplates = (made.templates ?? []).filter(
    (entry) => starters.gallery && !starters.gallery.hidden.includes(entry.id),
  );
  const homeLabel = t("workspace.productHome", { name: product });

  const fileMenu = (file: WorkspaceFile) => {
    const serverFiles = sharingHere();
    const offlineOn = !serverFiles ? true : !file.protected && offlineFiles.has(file.id);
    const offlineDisabled = !serverFiles || Boolean(file.protected);
    const offlineTitle = !serverFiles
      ? t(filesPlace().note)
      : file.protected
        ? t("workspace.offlineProtectedNote")
        : undefined;
    return (
      <Popover
        className="ph-menu ph-file-menu"
        align="center"
        label={t("workspace.actionsForName", { name: file.name })}
        icon={<EllipsisVertical size={20} />}
      >
        <button type="button" onClick={() => setRenaming(file)}>
          <Type size={20} />
          {t("workspace.rename")}
        </button>
        {sharing.sendActions(file).map((action) => (
          <button key={action.id} type="button" disabled={action.disabled} onClick={action.run}>
            {action.icon}
            {action.label}
          </button>
        ))}
        <button
          type="button"
          onClick={() => void perform(() => updateFile(file.id, { trashedAt: Date.now() }), "workspace.movedToTrash")}
        >
          <Trash2 size={20} />
          {t("workspace.remove")}
        </button>
        <a href={filePath(file)} target="_blank" rel="noreferrer">
          <ExternalLink size={20} />
          {t("workspace.openInNewTab")}
        </a>
        <button
          type="button"
          role="menuitemcheckbox"
          aria-checked={offlineOn}
          disabled={offlineDisabled}
          title={offlineTitle}
          onClick={() => {
            const next = toggleFileOffline(file.id, file.protected);
            setNotice(next ? "workspace.madeAvailableOffline" : "workspace.removedFromOffline");
          }}
        >
          <CircleCheck size={20} />
          {t("workspace.availableOffline")}
          <span className="ph-switch" aria-hidden />
        </button>
      </Popover>
    );
  };

  function closeDrawer() {
    setDrawer(false);
    navButton.current?.focus();
  }

  // What the drawer offers; where each stands is the interface pack's (navigation.ts).
  const appEntry = (entry: AppManifest): DrawerEntry => ({
    id: `app:${entry.id}`,
    type: "app",
    makesFiles: Boolean(entry.kinds?.length),
    home: Boolean(entry.home),
    node: (
      <a href={appPath(entry)} aria-current={!entry.home && entry.id === app.id ? "page" : undefined}>
        <ProductIcon kind={entry.id} size={24} />
        <span>{appName(entry, locale)}</span>
      </a>
    ),
  });
  const drawerEntries: DrawerEntry[] = [
    ...apps()
      .filter((entry) => !entry.home && entry.kinds?.length)
      .map(appEntry),
    ...(phone && !templatesHidden
      ? [
          {
            id: "action:templates",
            type: "action" as const,
            node: (
              <button type="button" onClick={() => setGallery(true)}>
                <LayoutGrid size={24} />
                <span>{t("workspace.templateGallery")}</span>
              </button>
            ),
          },
        ]
      : []),
    {
      id: "action:settings",
      type: "action",
      node: (
        <button type="button" onClick={() => setDialog("settings")}>
          <Settings size={24} />
          <span>{t("workspace.settings")}</span>
        </button>
      ),
    },
    {
      id: "action:help",
      type: "action",
      node: (
        <button type="button" onClick={() => setDialog("help")}>
          <CircleHelp size={24} />
          <span>{t("workspace.helpFeedback")}</span>
        </button>
      ),
    },
    appEntry(homeApp()),
  ];

  const navigation = (
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions, jsx-a11y/click-events-have-key-events -- The navigation region observes clicks from child controls to dismiss the drawer.
    <nav
      ref={drawerPanel}
      className={`ph-drawer ${drawer ? "open" : ""}`}
      aria-label={t("workspace.mainMenu")}
      onClick={(event) => {
        if ((event.target as HTMLElement).closest("a, button")) closeDrawer();
      }}
    >
      <a className="ph-drawer-head" href={appPath(app)} title={homeLabel} aria-label={homeLabel}>
        {product}
      </a>
      <hr />
      {/* The apps that make files, the page's own actions and the home app, in the groups the interface pack arranges. */}
      {arrangeNavigation("drawer", drawerEntries).map((entry, index) =>
        entry === NAVIGATION_SEPARATOR ? (
          <hr key={`separator-${index}`} />
        ) : (
          <Fragment key={entry.id}>{entry.node}</Fragment>
        ),
      )}
      <hr />
      <p className="ph-drawer-foot">
        {t(filesPlace().name)} · {t(filesPlace().kept)}
      </p>
    </nav>
  );

  // The frame of the kind's pictures sets the proportions of the template strip and the file cards.
  const Home = homeFrame();
  const Bar = shellBarFrame();
  const searchBox = (
    // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- This form owns Enter submission and the interface packs size the search landmark itself.
    <form role="search" className="ph-search" onSubmit={(event) => event.preventDefault()}>
      <button type="submit" aria-label={t("workspace.search")} data-tooltip={t("workspace.search")}>
        <Search size={24} />
      </button>
      <input
        ref={search}
        type="search"
        placeholder={t("workspace.search")}
        aria-label={t("workspace.search")}
        value={query}
        onChange={(event) => setQuery(event.target.value)}
      />
      {query && (
        <button
          type="button"
          aria-label={t("workspace.clearSearch")}
          data-tooltip={t("workspace.clearSearch")}
          onClick={() => {
            setQuery("");
            search.current?.focus();
          }}
        >
          <X size={24} />
        </button>
      )}
    </form>
  );
  return (
    <PageSurface mode="workspace" app={app} title={product} barSearch={searchBox} chrome={{ bar: false }}>
      {/* oxlint-disable-next-line react/static-components -- The interface pack lookup returns a registered frame component with stable identity. */}
      <Home
        variants={[`ph-frame-${made.frame ?? "page"}`, ...(made.margins ? ["ph-margins"] : [])]}
        style={{ "--product": app.color } as CSSProperties}
        bar={
          // oxlint-disable-next-line react/static-components -- The interface pack lookup returns a registered frame component with stable identity.
          <Bar
            drawer={
              <button
                ref={navButton}
                type="button"
                className="ph-icon-button ph-menu-button"
                aria-label={t("workspace.mainMenu")}
                data-tooltip={t("workspace.mainMenu")}
                aria-expanded={drawer}
                onClick={() => setDrawer(true)}
              >
                <Menu size={24} />
              </button>
            }
            mark={
              <a className="ph-logo" href={appPath(app)} aria-label={homeLabel}>
                <ProductIcon kind={app.id} size={40} />
                <span>{product}</span>
              </a>
            }
            search={searchBox}
            panels={<AppPanels current={app.id} />}
            launcher={<AppsLauncher current={app.id} />}
            account={<AccountMenu />}
          />
        }
        navigation={
          <>
            {!phone && drawer && (
              <button
                type="button"
                aria-label={t("workspace.close")}
                className="ph-scrim"
                onClick={() => setDrawer(false)}
              />
            )}
            {phone ? (
              <PhoneDrawer open={drawer} onClose={closeDrawer}>
                {navigation}
              </PhoneDrawer>
            ) : (
              navigation
            )}
          </>
        }
        templates={
          !templatesHidden &&
          (!phone || gallery) &&
          !searching && (
            <section className="ph-templates" aria-labelledby="ph-templates-title">
              <div className="ph-templates-inner">
                <div className="ph-templates-head">
                  <h2 id="ph-templates-title">{t("workspace.startANewKind", nounParams(label))}</h2>
                  {supportsOrgTemplates && orgTemplates.length > 0 && (
                    <div className="ph-template-tabs" role="tablist" aria-label={t("workspace.templateGallery")}>
                      <button
                        type="button"
                        role="tab"
                        className={`ph-template-tab ${templateTab === "general" ? "current" : ""}`}
                        aria-selected={templateTab === "general"}
                        onClick={() => setTemplateTab("general")}
                      >
                        {t("workspace.templates.general")}
                      </button>
                      <button
                        type="button"
                        role="tab"
                        className={`ph-template-tab ${templateTab === "org" ? "current" : ""}`}
                        aria-selected={templateTab === "org"}
                        onClick={() => setTemplateTab("org")}
                      >
                        {t("workspace.templates.organization")}
                        {orgTemplates.length > 0 ? (
                          <span className="ph-template-badge">{orgTemplates.length}</span>
                        ) : null}
                      </button>
                    </div>
                  )}
                  {(productTemplates.length > 0 || orgTemplates.length > 0) && (
                    <>
                      <button
                        type="button"
                        className="ph-gallery-button"
                        aria-expanded={gallery}
                        onClick={() => setGallery(!gallery)}
                      >
                        {t("workspace.templateGallery")}
                        {gallery ? <ChevronsDownUp size={18} /> : <ChevronsUpDown size={18} />}
                      </button>
                      <span className="ph-separator" aria-hidden />
                    </>
                  )}
                  <Popover className="ph-menu" label={t("workspace.moreOptions")} icon={<EllipsisVertical size={20} />}>
                    <button type="button" onClick={() => writePreference("templates", "hidden")}>
                      {t("workspace.hideAllTemplates")}
                    </button>
                  </Popover>
                </div>
                {creationDisabledReason && (
                  <p className="ph-policy-note">
                    <output>{creationDisabledReason}</output>
                  </p>
                )}
                {templateTab === "general" && <StarterGalleryStatus {...starters} />}
                <TemplateRow
                  key={`${kind}-${templateTab}-${gallery}`}
                  made={made}
                  gallery={starters.gallery}
                  expanded={gallery}
                  published={templateTab === "org" && supportsOrgTemplates ? orgTemplates : undefined}
                  disabledReason={creationDisabledReason}
                  create={create}
                  usePublished={createFromOrgTemplate}
                />
              </div>
            </section>
          )
        }
        recent={
          <section className="ph-recent" aria-labelledby="ph-recent-title">
            <div className={`ph-recent-head ${view}`}>
              <div className="ph-width">
                <h2 id="ph-recent-title">
                  {searching ? t("workspace.searchResults") : t("workspace.recentKinds", nounParams(plural))}
                </h2>
                {made.creatable !== false && importer.open && (
                  <Button
                    className="ph-import"
                    icon={FileUp}
                    variant="outlined"
                    disabled={!!importDisabled}
                    title={importDisabled}
                    onClick={importer.open}
                  >
                    {t("workspace.fileImport.action")}
                  </Button>
                )}
                <div className="ph-owner">
                  <Popover
                    className="ph-menu ph-select"
                    align="start"
                    label={t(owners[owner])}
                    icon={
                      <>
                        {t(owners[owner])}
                        <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden>
                          <path d="M7 10l5 5 5-5z" />
                        </svg>
                      </>
                    }
                  >
                    {(Object.keys(owners) as Owner[]).map((entry) => (
                      <button
                        type="button"
                        key={entry}
                        role="menuitemradio"
                        aria-checked={owner === entry}
                        onClick={() => setOwner(entry)}
                      >
                        {owner === entry ? <Check size={18} /> : <i />}
                        {t(owners[entry])}
                      </button>
                    ))}
                  </Popover>
                </div>
                {view === "list" && <span className="ph-sort-label">{t(sorts[sort])}</span>}
                <div className="ph-recent-tools">
                  <button
                    type="button"
                    className="ph-icon-button"
                    aria-label={t(view === "grid" ? "workspace.listView" : "workspace.gridView")}
                    data-tooltip={t(view === "grid" ? "workspace.listView" : "workspace.gridView")}
                    onClick={() => setView(view === "grid" ? "list" : "grid")}
                  >
                    {view === "grid" ? <List size={24} /> : <LayoutGrid size={24} />}
                  </button>
                  <Popover className="ph-menu" label={t("workspace.sortOptions")} icon={<ArrowDownAZ size={24} />}>
                    {(Object.keys(sorts) as Sort[]).map((entry) => (
                      <button
                        type="button"
                        key={entry}
                        role="menuitemradio"
                        aria-checked={sort === entry}
                        onClick={() => writePreference("home-sort", entry)}
                      >
                        {sort === entry ? <Check size={18} /> : <i />}
                        {t(sorts[entry])}
                      </button>
                    ))}
                  </Popover>
                  <button
                    type="button"
                    className="ph-icon-button"
                    aria-label={t("workspace.openFilePicker")}
                    data-tooltip={t("workspace.openFilePicker")}
                    onClick={() => setDialog("picker")}
                  >
                    <Folder size={24} />
                  </button>
                </div>
              </div>
            </div>

            {error && (
              <p className="ph-width error" role="alert">
                {error}{" "}
                <button
                  type="button"
                  className="icon-button"
                  aria-label={t("workspace.dismissError")}
                  onClick={() => setError("")}
                >
                  <X size={16} />
                </button>
              </p>
            )}
            {shown.length === 0 && (
              <div className="ph-empty">
                <strong>
                  {searching
                    ? t("workspace.noMatchingKinds", nounParams(plural))
                    : t("workspace.noKindsYet", nounParams(plural))}
                </strong>
                <p>
                  {searching
                    ? ""
                    : owner === "others"
                      ? t("workspace.filesOwnedByOtherPeopleAppear")
                      : phone
                        ? t("workspace.createNewKind", nounParams(label))
                        : t("workspace.selectABlankFileOrChoose")}
                </p>
                {searching && (
                  <button type="button" className="secondary" onClick={() => setQuery("")}>
                    {t("workspace.clearSearch")}
                  </button>
                )}
              </div>
            )}
            {shown.length > 0 && view === "grid" && (
              <div className="ph-width ph-grid">
                {shown.map((file) => (
                  <article className="ph-card" key={file.id}>
                    <a className="ph-card-thumb" href={filePath(file)} tabIndex={-1} aria-hidden="true">
                      <Cover file={file}>
                        <Miniature kind={kind} templateId={file.templateId} preview={file.preview} />
                      </Cover>
                    </a>
                    <div className="ph-card-meta">
                      <a className="ph-card-title" href={filePath(file)} title={file.name}>
                        <UserText>{file.name}</UserText>
                      </a>
                      <div className="ph-card-row">
                        <ProductIcon kind={kind} size={20} />
                        <span>
                          {t(
                            !byOpening
                              ? "workspace.modified"
                              : file.openedAt
                                ? "workspace.opened"
                                : "workspace.created",
                          )}{" "}
                          <time>{activityText(file)}</time>
                        </span>
                      </div>
                      {fileMenu(file)}
                    </div>
                  </article>
                ))}
              </div>
            )}
            {shown.length > 0 && view === "list" && (
              <div className="ph-width ph-list">
                {(sort === "title" ? [{ label: "", files: shown }] : groupByDay(shown, activity)).map((section) => (
                  <Fragment key={section.label}>
                    {section.label && <h3>{t(section.label)}</h3>}
                    {section.files.map((file) => (
                      <div className="ph-list-row" key={file.id}>
                        <a href={filePath(file)} aria-label={t("workspace.openName", { name: file.name })}>
                          <ProductIcon kind={kind} size={20} />
                          <span>
                            <UserText>{file.name}</UserText>
                          </span>
                        </a>
                        <span className="ph-list-owner">{t("workspace.me")}</span>
                        <time>{activityText(file)}</time>
                        <span className="ph-list-more">{fileMenu(file)}</span>
                      </div>
                    ))}
                  </Fragment>
                ))}
              </div>
            )}
          </section>
        }
        create={
          (phone || templatesHidden) &&
          !searching && (
            <button
              type="button"
              className="ph-fab"
              disabled={!mayCreateHere}
              aria-label={t("workspace.createNewKind", nounParams(label))}
              data-tooltip={creationDisabledReason ? undefined : t("workspace.createNewKind", nounParams(label))}
              title={creationDisabledReason}
              onClick={() => void create()}
            >
              <Plus size={24} />
            </button>
          )
        }
        overlays={
          <>
            {importer.view}
            {sharing.overlay}
            {notice && (
              <output className="toast">
                <Check size={18} />
                {t(notice)}
              </output>
            )}
            {renaming && (
              <FileDialog
                action={{ type: "name", file: renaming }}
                files={files}
                onClose={() => setRenaming(undefined)}
                onSubmit={async (value) => {
                  await updateFile(renaming.id, { name: value });
                  setNotice("workspace.nameSaved");
                }}
              />
            )}
            {dialog === "picker" && (
              <FilePicker
                title={t("workspace.openAFile")}
                kinds={[kind]}
                protectedFiles
                onPick={({ files: [file] }) => {
                  location.href = filePath(file);
                  setDialog(undefined);
                }}
                onClose={() => setDialog(undefined)}
              />
            )}
            {dialog === "settings" && <SettingsDialog onClose={() => setDialog(undefined)} />}
            {dialog === "help" && <HelpDialog onClose={() => setDialog(undefined)} />}
          </>
        }
      />
    </PageSurface>
  );
}
