import { sanitizePackLayout } from "@open-workspace/core/interface";
import type { InterfacePackLayout } from "@open-workspace/core/interface";
import { documentRoute } from "@open-workspace/core/navigation";
import { lazy, Suspense, useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import type { CSSProperties, ReactNode } from "react";
import type { ModalProps, PopoverProps } from "./overlays";
import {
  isPanelPinned,
  PanelButtons,
  togglePanel,
  togglePanelPinned,
  useOpenPanel,
  usePanelApps,
  usePinnedPanels,
} from "./panels";
import {
  ArrowLeft,
  ChevronRight,
  CircleHelp,
  ExternalLink,
  File,
  FolderClosed,
  FolderKanban,
  Grip,
  HardDrive,
  Pin,
  PinOff,
  RotateCcw,
} from "./ui/icons";
import { scheduleLoad } from "./ui/lifecycle";
import { LoadingBar } from "./ui/LoadingBar";
export { PopoverPlacement, type PopoverPlacementOptions } from "./overlays/placement";
import { sessionScope, useSession } from "./account";
import { useOfferedApps } from "./offered-apps";
export { useModelFeature, useOfferedApp, useOfferedApps } from "./offered-apps";
import workspaceMark from "/favicon.svg?url";
import { administers } from "@open-workspace/core/organization";
import { useDelegatedAdminScopes } from "./admin";
import { appFor, appIdentityName, appName, apps, launcherLabel, panelLabel, turnedOff } from "./apps";
import type { AppManifest } from "./apps";
import { persistLocalLayout } from "./boot";
import { useBrand } from "./brand";
import type { BrandLink } from "./brand";
import { callCapability } from "./capabilities";
import { useLocale, useT } from "./i18n";
import { currentPack, loadSkinPart, useAppearance } from "./interface";
import { ancestry, can, isContainer, isTrashed } from "./model";
import type { WorkspaceFile } from "./model";
import { arrangeNavigation, NAVIGATION_SEPARATOR, navigationGroups } from "./navigation";
import type { NavigationEntry } from "./navigation";
import { composing, embedded, limited, limitedInput, NAME_LENGTH, UserText } from "./text";

/** Pieces shared by the file manager, the app home pages and the editor shell. */

export const filePath = (file: WorkspaceFile) =>
  file.kind === "folder" || file.kind === "project" ? `#/${file.kind}/${file.id}` : `#${documentRoute(file.id)}`;
export const errorText = (error: unknown) => (error instanceof Error ? error.message : String(error));

/** The built-in mark keeps the browser tab's gradients in every theme. */
export function WorkspaceMark({ size = 28, entry = true }: { size?: number; entry?: boolean }) {
  const brand = useBrand();
  const src = entry && brand?.signInLogo?.url;
  const [failed, setFailed] = useState<string>();
  if (src && src !== failed)
    return (
      <span className="product-icon" aria-hidden>
        <img
          src={src}
          alt=""
          style={{ height: size, maxWidth: size * 3, objectFit: "contain" }}
          onError={() => setFailed(src)}
        />
      </span>
    );
  return (
    <span className="product-icon" style={{ width: size, height: size }} aria-hidden>
      <img src={workspaceMark} alt="" width={size} height={size} />
    </span>
  );
}

/** The four workspace colors meet at the cut in the center of the create mark. */
export function NewMark({ size }: { size: number }) {
  return (
    <svg className="new-mark" width={size} height={size} viewBox="0 0 56 56" aria-hidden>
      <path fill="#fd8b3f" d="M0 23.5h24v9H0z" />
      <path fill="#02b6ca" d="M23.5 32h9v24h-9z" />
      <path fill="#5c99ff" d="M23.5 23.5H56v9H23.5z" />
      <path fill="#b37af6" d="M23.5 0h9v23.5l-9 9Z" />
    </svg>
  );
}

/** Where an app lives. The home app has the addresses no other app claims, starting with the bare one. */
export const appPath = (app: AppManifest) => (app.home ? "#/" : `#/${app.id}`);

export function AppDisplayName({ app }: { app: AppManifest }) {
  const Identity = app.Identity;
  if (!Identity) return appName(app);
  return <Identity>{(identity) => (identity ? appIdentityName(app, identity) : appName(app))}</Identity>;
}

/**
 * An app's mark, named by the app or by a kind of file it makes: the app's own drawing when it has one,
 * otherwise a soft tile in a tint of the app color with the icon in a deeper shade of it.
 */
export function ProductIcon({ kind, size = 24, menu }: { kind: string; size?: number; menu?: boolean }) {
  const app = appFor(kind);
  if (app?.Mark)
    return (
      <span className="product-icon bare" style={{ width: size, height: size }} aria-hidden>
        <app.Mark size={size} menu={menu} />
      </span>
    );
  const marks = currentPack()?.icons?.products;
  const color = marks && app && Object.hasOwn(marks.colors, app.id) ? marks.colors[app.id] : undefined;
  const Icon = app?.icon ?? File;
  // In a list or a menu the mark is too small for a tile: there the glyph stands alone, in the app color.
  const bare = size <= 20;
  const glyphSize = bare ? size : size <= 26 ? 16 : size <= 34 ? 20 : size <= 44 ? 24 : size <= 64 ? 32 : 48;
  const radius = size <= 28 ? 6 : size <= 36 ? 8 : size <= 48 ? 12 : 16;
  const borderRadius = size <= 48 ? `min(${radius}px, var(--ow-radius-md, 12px))` : `${radius}px`;
  return (
    <span
      className={`product-icon ${bare ? "bare" : ""}`}
      style={{ width: size, height: size, "--product": color ?? app?.color } as CSSProperties}
      aria-hidden
    >
      <span style={{ borderRadius }}>
        {color && marks && app ? (
          <svg width={glyphSize} height={glyphSize} viewBox="0 0 24 24" fill="currentColor" aria-hidden>
            <use href={`${marks.sprite}#app-${app.id}`} />
          </svg>
        ) : (
          <Icon size={glyphSize} filled />
        )}
      </span>
    </span>
  );
}

// The layers over a page are built on Base UI, which is loaded apart from the first page. The download starts
// here, alongside that page, so a menu is ready by the time anyone reaches for one.
const overlays = import("./overlays");
const PopoverMenu = lazy(() => overlays.then((module) => ({ default: module.PopoverMenu })));
const ModalDialog = lazy(() => overlays.then((module) => ({ default: module.ModalDialog })));
const ShareDialogPart = lazy(() =>
  Promise.all([import("./sharing/ShareDialog"), loadSkinPart("sharing"), loadSkinPart("people")]).then(
    ([module]) => module,
  ),
);

/** Google's Share dialog for a file the workspace server keeps (sharing/ShareDialog.tsx), loaded when first opened. */
export function ShareDialog(props: {
  file: WorkspaceFile;
  files: WorkspaceFile[];
  initialRole?: "viewer" | "editor";
  onClose: () => void;
}) {
  return (
    <Suspense fallback={<LoadingBar placement="dialog" />}>
      <ShareDialogPart {...props} />
    </Suspense>
  );
}

/**
 * A dialog over a dimmed page. It shows as soon as the code for the layers has arrived, which is normally before
 * anyone can ask for one.
 */
export function Modal(props: Omit<ModalProps, "returnFocus">) {
  // Capture the triggering control synchronously before lazy Suspense or a concurrent editor layout can move focus.
  const [returnFocus] = useState<HTMLElement | null>(() =>
    typeof document !== "undefined" &&
    document.activeElement instanceof HTMLElement &&
    document.activeElement !== document.body
      ? document.activeElement
      : null,
  );
  return (
    <Suspense fallback={<LoadingBar placement="dialog" />}>
      <ModalDialog {...props} returnFocus={returnFocus} />
    </Suspense>
  );
}

/** Show the exact target before an action is committed. Initial focus stays on Cancel. */
export function ConfirmAction({
  title,
  children,
  action,
  onConfirm,
  onClose,
}: {
  title: string;
  children: ReactNode;
  action: string;
  onConfirm: () => void;
  onClose: () => void;
}) {
  const heading = useId();
  const t = useT();
  return (
    <Modal className="ow-confirm-action" labelledBy={heading} onClose={onClose}>
      <h2 id={heading}>{title}</h2>
      {children}
      <div className="dialog-actions">
        <button type="button" className="text-button" onClick={onClose}>
          {t("workspace.cancel")}
        </button>
        <button type="button" className="primary" onClick={onConfirm}>
          {action}
        </button>
      </div>
    </Modal>
  );
}

/**
 * A button that opens a small menu of the buttons and links given as children. Until the menu's code has
 * arrived the button is shown plain; pressed that early, it opens the menu as soon as it can.
 */
export function Popover(props: PopoverProps) {
  const [wanted, setWanted] = useState(false);
  const { icon, label, triggerLabelledBy, className = "", title, customTooltip } = props;
  return (
    <Suspense
      fallback={
        <span className={`popover ${className}`}>
          <button
            type="button"
            className="popover-trigger"
            aria-label={triggerLabelledBy ? undefined : label}
            aria-labelledby={triggerLabelledBy}
            data-tooltip={customTooltip ? undefined : title}
            data-ow-custom-tooltip={customTooltip ? "" : undefined}
            aria-haspopup="dialog"
            aria-expanded="false"
            onClick={() => setWanted(true)}
          >
            {icon}
          </button>
        </span>
      }
    >
      <PopoverMenu {...props} startOpen={wanted} />
    </Suspense>
  );
}

/** App-contributed status widgets rendered in the workspace header (e.g. notifications/sync). */
export function HeaderStatusWidgets() {
  const session = useSession();
  const headers = apps().filter((app) => app.header && !turnedOff(app, session?.servicesOff));
  return (
    <>
      {headers.map(
        ({ id, header: Header }) =>
          Header && (
            <Suspense key={id} fallback={null}>
              <Header />
            </Suspense>
          ),
      )}
    </>
  );
}

/** Workspace Help button, merging optional page-specific `help` extras (such as Drive's Quick guide). */
export function HelpTrigger({ help }: { help?: { label: string; action: string; open(): void } }) {
  const t = useT();
  return help ? (
    <Popover className="workspace-help" label={help.label} icon={<CircleHelp size={24} />}>
      <button type="button" onClick={help.open}>
        {help.action}
      </button>
      <a href="#/help">{t("workspace.help.title")}</a>
    </Popover>
  ) : (
    <a
      className="ow-help-trigger"
      href="#/help"
      aria-label={t("workspace.help.title")}
      data-tooltip={t("workspace.help.title")}
      data-testid="topbar-help-button"
    >
      <CircleHelp size={24} />
    </a>
  );
}

/** The nine-dot apps launcher button and its grouped popover card. */
export function AppsLauncherButton({ current }: { current: string }) {
  const t = useT();
  const scope = sessionScope(useSession());
  const [ready, setReady] = useState(false);
  const prepare = () => setReady(true);
  return (
    <Popover
      className="apps"
      label={t("workspace.apps")}
      icon={<Grip size={24} />}
      offset={8}
      retainContents={ready}
      onTriggerPointerEnter={prepare}
      onTriggerFocus={prepare}
      onOpenChange={prepare}
    >
      <LauncherApps key={scope} current={current} />
    </Popover>
  );
}

/**
 * The apps behind the nine-dot button: the apps this person is offered and their organization's links, in the groups
 * the interface pack arranges them in (navigation.ts), each group a card of tiles. It closes when an app is chosen, on
 * Escape, and on a click anywhere else.
 */
export function AppsLauncher({
  current,
  help,
  beforeLauncher,
}: {
  current: string;
  beforeLauncher?: ReactNode;
  help?: { label: string; action: string; open(): void };
}) {
  return (
    <>
      <PanelButtons />
      <HeaderStatusWidgets />
      <HelpTrigger help={help} />
      {beforeLauncher}
      <AppsLauncherButton current={current} />
    </>
  );
}

const LAUNCHER_COMMUNICATION = new Set(["mail", "meet", "chat", "contacts", "groups", "calendar", "tasks"]);
const LAUNCHER_FILES = new Set(["drive", "doc", "smartdoc", "sheet", "slide", "base", "board", "pdf"]);
const LAUNCHER_WORKSPACE = new Set(["copilot", "flows", "approvals", "projects", "forms", "sites", "company"]);

export function launcherGroupOf(app: AppManifest): string {
  if (app.launcherGroup) return app.launcherGroup;
  if (LAUNCHER_COMMUNICATION.has(app.id)) return "communication";
  if (LAUNCHER_FILES.has(app.id) || app.home || Boolean(app.kinds?.length && app.service === "office")) return "files";
  if (LAUNCHER_WORKSPACE.has(app.id)) return "workspace";
  return "more";
}

/**
 * Returns the workspace apps and organization links this person is permitted to see, as `LauncherEntry[]`, shared by
 * both the nine-dot launcher and persistent navigation rails (`arrangeNavigation("rail", ...)`).
 */
export function useOfferedWorkspaceEntries(): LauncherEntry[] {
  const who = useSession();
  const principal = who?.principal;
  const fullAdmin = principal?.scopes.includes("admin") || administers(principal?.workspace?.role);
  const organization = principal?.workspace;
  const delegated = useDelegatedAdminScopes(
    organization && organization.role !== "guest" && !fullAdmin && apps().some((app) => app.id === "admin")
      ? sessionScope(who)
      : undefined,
  );
  const delegatedAdmin = Boolean(delegated?.scopes.length || delegated?.roleAssignments.length);
  const candidates = useMemo(
    () =>
      apps().filter(
        (app) =>
          !app.account &&
          app.launcher !== false &&
          (!app.scope ||
            principal?.scopes.includes(app.scope) ||
            (app.scope === "admin" && (fullAdmin || (app.id === "admin" && delegatedAdmin)))),
      ),
    [principal, fullAdmin, delegatedAdmin],
  );
  const shown = useOfferedApps(candidates);
  const brand = useBrand();
  const links = brand?.navigation ?? [];
  return [
    ...shown.map((app): LauncherEntry => ({
      id: `app:${app.id}`,
      type: "app",
      makesFiles: Boolean(app.kinds?.length),
      home: Boolean(app.home),
      group: launcherGroupOf(app),
      app,
    })),
    ...links.map((link, index): LauncherEntry => ({ id: `link:${index}`, type: "link", link })),
  ];
}

/** Resolves effective navigation rail items by applying per-pack personal pinned/hidden overrides. */
export function resolveRailLayout(
  offered: readonly LauncherEntry[],
  layout: InterfacePackLayout | undefined,
): {
  entries: LauncherEntry[];
  defaultIds: ReadonlySet<string>;
  activeIds: ReadonlySet<string>;
  customized: boolean;
} {
  const defaultEntries = arrangeNavigation("rail", offered).filter(
    (entry): entry is LauncherEntry => entry !== NAVIGATION_SEPARATOR && Boolean(entry.app),
  );
  const defaultIds = new Set(defaultEntries.map((entry) => entry.app!.id));
  const hiddenSet = new Set(layout?.hiddenApps ?? []);
  const pinnedList = layout?.pinnedApps ?? [];
  const byAppId = new Map<string, LauncherEntry>();
  for (const entry of offered) {
    if (entry.app) byAppId.set(entry.app.id, entry);
  }
  const entries: LauncherEntry[] = [];
  const seen = new Set<string>();
  for (const entry of defaultEntries) {
    const id = entry.app!.id;
    if (hiddenSet.has(id) || seen.has(id)) continue;
    seen.add(id);
    entries.push(entry);
  }
  for (const id of pinnedList) {
    if (seen.has(id)) continue;
    const candidate = byAppId.get(id);
    if (!candidate) continue;
    seen.add(id);
    entries.push(candidate);
  }
  const customized = Boolean(layout?.pinnedApps?.length || layout?.hiddenApps?.length);
  return { entries, defaultIds, activeIds: seen, customized };
}

/** Reactive per-pack rail layout state with optimistic local persistence and server sync. */
export function useRailPinActions(offered: readonly LauncherEntry[]) {
  const who = useSession();
  const signedIn = Boolean(who?.principal?.workspace);
  const { layout } = useAppearance();
  const packId = currentPack()?.id ?? "google";

  const resolved = useMemo(() => resolveRailLayout(offered, layout), [offered, layout]);

  const commit = useCallback(
    (next: InterfacePackLayout | undefined) => {
      const clean = sanitizePackLayout(next);
      persistLocalLayout(packId, clean);
      if (signedIn) {
        void callCapability("admin.appearance.update", {
          // A null layout resets the server default, which can differ from the active pack.
          layout: {
            pack: packId,
            pinnedApps: [...(clean?.pinnedApps ?? [])],
            hiddenApps: [...(clean?.hiddenApps ?? [])],
          },
        }).catch(() => {});
      }
    },
    [packId, signedIn],
  );

  const setPinned = useCallback(
    (appId: string, pinned: boolean) => {
      const currentPinned = new Set(layout?.pinnedApps ?? []);
      const currentHidden = new Set(layout?.hiddenApps ?? []);
      const isDefault = resolved.defaultIds.has(appId);
      if (pinned) {
        currentHidden.delete(appId);
        if (!isDefault) currentPinned.add(appId);
      } else {
        currentPinned.delete(appId);
        if (isDefault) currentHidden.add(appId);
      }
      commit({ pinnedApps: [...currentPinned], hiddenApps: [...currentHidden] });
    },
    [commit, layout, resolved.defaultIds],
  );

  const togglePin = useCallback(
    (appId: string) => {
      setPinned(appId, !resolved.activeIds.has(appId));
    },
    [resolved.activeIds, setPinned],
  );

  const unpin = useCallback(
    (appId: string) => {
      setPinned(appId, false);
    },
    [setPinned],
  );

  const reset = useCallback(() => {
    commit(undefined);
  }, [commit]);

  return { ...resolved, togglePin, unpin, reset };
}

export interface RailRecentItem {
  id: string;
  title: string;
  href: string;
  kind?: string;
}

const RECENT_TTL_MS = 15_000;
const recentCache = new Map<string, { at: number; items: RailRecentItem[] }>();

interface MinimalConversation {
  id: string;
  kind?: string;
  name?: string;
  people?: Array<{ id?: string; name?: string }>;
}

/** Lazily loads top recent files (Drive) or recent conversations (Chat) on rail hover with 15s caching. */
export function useRailRecentItems(appId: string | null): { items: RailRecentItem[]; loading: boolean } {
  const who = useSession();
  const selfId = who?.principal?.user?.id;
  const [state, setState] = useState<{ appId: string | null; items: RailRecentItem[]; loading: boolean }>({
    appId: null,
    items: [],
    loading: false,
  });

  useEffect(
    () =>
      scheduleLoad(() => {
        if (appId !== "drive" && appId !== "chat") {
          setState({ appId, items: [], loading: false });
          return;
        }
        const cacheKey = `${appId}:${who?.principal?.workspace?.id ?? "local"}`;
        const cached = recentCache.get(cacheKey);
        if (cached && Date.now() - cached.at < RECENT_TTL_MS) {
          setState({ appId, items: cached.items, loading: false });
          return;
        }
        let live = true;
        setState({ appId, items: cached?.items ?? [], loading: true });

        const load = async (): Promise<RailRecentItem[]> => {
          if (appId === "drive") {
            const storage = await import("./storage");
            const all = await storage.listFiles();
            return all
              .filter((file) => !isContainer(file.kind) && !isTrashed(all, file))
              .sort((a, b) => (b.openedAt ?? b.modifiedAt) - (a.openedAt ?? a.modifiedAt))
              .slice(0, 5)
              .map((file) => ({ id: file.id, title: file.name, href: filePath(file), kind: file.kind }));
          }
          if (!who?.principal?.workspace) return [];
          const conversations = await callCapability<MinimalConversation[]>("chat.conversation.list", {});
          return (Array.isArray(conversations) ? conversations : []).slice(0, 5).map((conv) => {
            const named = conv.name?.trim();
            const others = (conv.people ?? [])
              .filter((p) => p.id !== selfId)
              .map((p) => p.name?.trim())
              .filter(Boolean);
            const fallback = (conv.people ?? []).map((p) => p.name?.trim()).filter(Boolean);
            const title = named
              ? conv.kind === "space"
                ? `# ${named}`
                : named
              : others.length
                ? others.join(", ")
                : fallback.join(", ") || conv.id;
            return {
              id: conv.id,
              title,
              href: `#/chat/c/${encodeURIComponent(conv.id)}`,
              kind: conv.kind ?? "chat",
            };
          });
        };

        void load().then(
          (items) => {
            recentCache.set(cacheKey, { at: Date.now(), items });
            if (live) setState({ appId, items, loading: false });
          },
          () => {
            if (live) setState({ appId, items: [], loading: false });
          },
        );
        return () => {
          live = false;
        };
      }),
    [appId, selfId, who?.principal?.workspace],
  );

  return { items: state.appId === appId ? state.items : [], loading: state.appId === appId && state.loading };
}

/** Fit the apps actually offered, including late arrivals and organization links, in the space below the trigger. */
function fitLauncher(card: HTMLDivElement | null) {
  const popup = card?.parentElement;
  if (!card || !popup) return;
  const fit = () => {
    if (!popup.clientHeight) return;
    const scrollTop = popup.scrollTop;
    for (const size of ["full", "compact", "small", "minimum"]) {
      popup.dataset.launcherSize = size;
      if (popup.scrollHeight <= popup.clientHeight) break;
    }
    popup.scrollTop = scrollTop;
  };

  // The menu itself can stop growing at its height limit while the content or the viewport still changes.
  let frame = 0;
  const observer = new ResizeObserver(() => {
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(fit);
  });
  observer.observe(card);
  observer.observe(popup);
  observer.observe(popup.ownerDocument.documentElement);
  fit();
  return () => {
    observer.disconnect();
    cancelAnimationFrame(frame);
    delete popup.dataset.launcherSize;
  };
}

function LauncherApps({ current }: { current: string }) {
  const t = useT();
  const locale = useLocale();
  const panelApps = usePanelApps();
  const openPanelId = useOpenPanel();
  usePinnedPanels();
  const menuPanels = panelApps.filter((app) => app.sidePanel?.defaultPinned === false || Boolean(app.sidePanel?.route));
  const brand = useBrand();
  const entries = useOfferedWorkspaceEntries();
  const packCapabilities = currentPack()?.capabilities;
  const newTab = { target: "_blank", rel: "noopener noreferrer" };
  const launch = packCapabilities?.launcherNewTab ? newTab : {};
  const compactLauncher = packCapabilities?.launcherStyle === "list";
  const pinnableRail = Boolean(packCapabilities?.pinnableRail);
  const rail = useRailPinActions(entries);

  const tile = (entry: LauncherEntry) =>
    entry.app ? (
      <a
        key={entry.id}
        href={appPath(entry.app)}
        {...launch}
        aria-current={entry.app.id === current ? "page" : undefined}
        data-tooltip={!compactLauncher && entry.app.launcherLabel ? appName(entry.app) : undefined}
        className={entry.app.state === "planned" ? "planned" : undefined}
        title={entry.app.state === "planned" ? t("workspace.planned.notYet") : undefined}
      >
        <ProductIcon kind={entry.app.id} size={compactLauncher ? 24 : entry.group === "footer" ? 28 : 40} menu />
        <span>
          {compactLauncher || entry.app.Identity ? (
            <AppDisplayName app={entry.app} />
          ) : (
            launcherLabel(entry.app, locale)
          )}
        </span>
        {entry.app.count && entry.app.state !== "planned" && <LauncherCount count={entry.app.count} />}
      </a>
    ) : (
      entry.link && (
        <a key={entry.id} href={entry.link.href} {...(entry.link.href.startsWith("#/") ? launch : newTab)}>
          <span className="apps-link-mark" aria-hidden>
            {[...entry.link.label.trim()][0]?.toLocaleUpperCase() ?? ""}
          </span>
          <span>
            <UserText>{entry.link.label}</UserText>
          </span>
        </a>
      )
    );

  // For packs with a pinnable persistent navigation rail (e.g. Slack), show all currently unpinned overflow apps
  // with one-click Pin toggles, plus a compact Pinned-to-sidebar section for one-click Unpin / Reset.
  if (pinnableRail) {
    const unpinnedApps = entries.filter(
      (entry) =>
        Boolean(entry.app) &&
        (entry.app!.home || (entry.group !== "files" && !(entry.makesFiles && !entry.group))) &&
        !rail.activeIds.has(entry.app!.id),
    );
    const linkEntries = entries.filter((entry) => entry.type === "link");
    const groupOrder = ["communication", "files", "workspace", "more"];
    const unpinnedGroups: { key: string; items: LauncherEntry[] }[] = [];
    for (const key of groupOrder) {
      const items = unpinnedApps.filter(
        (entry) => (entry.group === "footer" ? "more" : (entry.group ?? "more")) === key,
      );
      if (items.length) unpinnedGroups.push({ key, items });
    }
    const groupTitleOf = (key: string) => {
      const messageId = `workspace.apps.group.${key}`;
      const label = t(messageId);
      return label === messageId ? "" : label;
    };

    return (
      <>
        <div className="apps-card">
          {unpinnedGroups.map((group) => {
            const title = groupTitleOf(group.key);
            return (
              <section key={group.key} className="apps-group" aria-label={title || undefined}>
                {title && <h3 className="apps-group-title">{title}</h3>}
                <div className="apps-group-grid">
                  {group.items.map((entry) => {
                    const app = entry.app!;
                    const name = appName(app);
                    const pinTitle = t("workspace.interface.pinToSidebar", { name });
                    return (
                      <div key={entry.id} className="apps-pin-row">
                        {tile(entry)}
                        <button
                          type="button"
                          className="apps-pin-toggle"
                          data-rail-pin={app.id}
                          aria-pressed={false}
                          aria-label={pinTitle}
                          data-tooltip={pinTitle}
                          onClick={(event) => {
                            event.preventDefault();
                            event.stopPropagation();
                            rail.togglePin(app.id);
                          }}
                        >
                          <Pin size={16} />
                        </button>
                      </div>
                    );
                  })}
                </div>
              </section>
            );
          })}

          {rail.entries.length > 0 && (
            <section className="apps-group" aria-label={t("workspace.interface.pinnedSection")}>
              <div className="apps-pinned-head">
                <h3 className="apps-group-title">{t("workspace.interface.pinnedSection")}</h3>
                {rail.customized && (
                  <button
                    type="button"
                    className="apps-pinned-reset"
                    data-testid="rail-layout-reset"
                    onClick={(event) => {
                      event.stopPropagation();
                      rail.reset();
                    }}
                  >
                    <RotateCcw size={16} />
                    <span>{t("workspace.interface.resetSidebar")}</span>
                  </button>
                )}
              </div>
              <div className="apps-group-grid">
                {rail.entries.map((entry) => {
                  const app = entry.app!;
                  const name = appName(app);
                  const unpinTitle = t("workspace.interface.unpinNamed", { name });
                  return (
                    <div key={entry.id} className="apps-pinned-row">
                      <ProductIcon kind={app.id} size={20} menu />
                      <span className="apps-pinned-label">
                        <AppDisplayName app={app} />
                      </span>
                      <button
                        type="button"
                        className="apps-pin-toggle pinned"
                        data-rail-pin={app.id}
                        aria-pressed={true}
                        aria-label={unpinTitle}
                        data-tooltip={unpinTitle}
                        onClick={(event) => {
                          event.preventDefault();
                          event.stopPropagation();
                          rail.togglePin(app.id);
                        }}
                      >
                        <PinOff size={16} />
                      </button>
                    </div>
                  );
                })}
              </div>
            </section>
          )}
        </div>

        {linkEntries.length > 0 && (
          <fieldset className="ow-group apps-links" aria-label={brand?.name ?? undefined}>
            {linkEntries.map(tile)}
          </fieldset>
        )}

        {menuPanels.length > 0 && (
          <fieldset className="ow-group apps-panels" aria-label={t("workspace.apps.quickTools")}>
            {menuPanels.map((app) => {
              const panel = app.sidePanel!;
              const Icon = panel.icon;
              const label = panelLabel(app, locale);
              const pinned = isPanelPinned(app);
              const pinTitle = t(pinned ? "workspace.apps.unpinPanel" : "workspace.apps.pinPanel", { name: label });
              return (
                <div key={app.id} className="apps-panel-row" data-panel-menu-item={app.id}>
                  <button
                    type="button"
                    className="apps-panel-open"
                    aria-pressed={openPanelId === app.id}
                    onClick={() => togglePanel(app.id)}
                  >
                    <Icon size={20} />
                    <span>{label}</span>
                  </button>
                  <div className="apps-panel-actions">
                    {panel.route && (
                      <a
                        className="apps-panel-full"
                        href={panel.route}
                        {...launch}
                        aria-label={t("workspace.apps.openFullPage", { name: label })}
                        data-tooltip={t("workspace.apps.openFullPage", { name: label })}
                      >
                        <ExternalLink size={16} />
                      </a>
                    )}
                    <button
                      type="button"
                      className={`apps-panel-pin ${pinned ? "pinned" : ""}`}
                      aria-pressed={pinned}
                      aria-label={pinTitle}
                      data-tooltip={pinTitle}
                      data-panel-pin={app.id}
                      onClick={(event) => {
                        event.stopPropagation();
                        togglePanelPinned(app);
                      }}
                    >
                      {pinned ? <PinOff size={16} /> : <Pin size={16} />}
                    </button>
                  </div>
                </div>
              );
            })}
          </fieldset>
        )}
      </>
    );
  }

  const groups = navigationGroups(arrangeNavigation("launcher", entries));
  const appGroups = groups.filter((group) => group.some((entry) => entry.app));
  const linkGroups = groups.filter((group) => group.length > 0 && group.every((entry) => entry.link));
  const isShortcutRow = (group: LauncherEntry[]) => group[0]?.group === "footer";
  const showTitles = appGroups.filter((group) => !isShortcutRow(group)).length > 1;
  const groupTitleOf = (group: LauncherEntry[]) => {
    const key = group[0]?.group;
    if (!key) return "";
    const messageId = `workspace.apps.group.${key}`;
    const label = t(messageId);
    return label === messageId ? "" : label;
  };
  return (
    <div className="apps-card" ref={fitLauncher}>
      {appGroups.map((group, index) => {
        const shortcuts = isShortcutRow(group);
        const title = showTitles && !shortcuts ? groupTitleOf(group) : "";
        return (
          <section
            key={group[0]?.group ?? index}
            className="apps-group"
            data-variant={shortcuts ? "row" : undefined}
            aria-label={title || undefined}
          >
            {title && <h3 className="apps-group-title">{title}</h3>}
            <div className="apps-group-grid">{group.map(tile)}</div>
          </section>
        );
      })}
      {linkGroups.map((group, index) => (
        <fieldset key={`links-${index}`} className="ow-group apps-links" aria-label={brand?.name ?? undefined}>
          {group.map(tile)}
        </fieldset>
      ))}
      {menuPanels.length > 0 && (
        <fieldset className="ow-group apps-panels" aria-label={t("workspace.apps.quickTools")}>
          {menuPanels.map((app) => {
            const panel = app.sidePanel!;
            const Icon = panel.icon;
            const label = panelLabel(app, locale);
            const pinned = isPanelPinned(app);
            const pinTitle = t(pinned ? "workspace.apps.unpinPanel" : "workspace.apps.pinPanel", { name: label });
            return (
              <div key={app.id} className="apps-panel-row" data-panel-menu-item={app.id}>
                <button
                  type="button"
                  className="apps-panel-open"
                  aria-pressed={openPanelId === app.id}
                  onClick={() => togglePanel(app.id)}
                >
                  <Icon size={20} />
                  <span>{label}</span>
                </button>
                <div className="apps-panel-actions">
                  {panel.route && (
                    <a
                      className="apps-panel-full"
                      href={panel.route}
                      {...launch}
                      aria-label={t("workspace.apps.openFullPage", { name: label })}
                      data-tooltip={t("workspace.apps.openFullPage", { name: label })}
                    >
                      <ExternalLink size={16} />
                    </a>
                  )}
                  <button
                    type="button"
                    className={`apps-panel-pin ${pinned ? "pinned" : ""}`}
                    aria-pressed={pinned}
                    aria-label={pinTitle}
                    data-tooltip={pinTitle}
                    data-panel-pin={app.id}
                    onClick={(event) => {
                      event.stopPropagation();
                      togglePanelPinned(app);
                    }}
                  >
                    {pinned ? <PinOff size={16} /> : <Pin size={16} />}
                  </button>
                </div>
              </div>
            );
          })}
        </fieldset>
      )}
    </div>
  );
}

/** An entry of the launcher or rail: an app this person is offered, or a link their organization added. */
export interface LauncherEntry extends NavigationEntry {
  app?: AppManifest;
  link?: BrandLink;
}

/** The number on an app's tile in the launcher or rail, read when mounted: nothing when there is nothing waiting. */
export function LauncherCount({ count }: { count: () => Promise<number> }) {
  const t = useT();
  const [value, setValue] = useState(0);
  useEffect(() => {
    let live = true;
    void count().then(
      (found) => {
        if (live) setValue(found);
      },
      () => {},
    );
    return () => {
      live = false;
    };
  }, [count]);
  return value > 0 ? (
    <span className="apps-count" aria-label={t("workspace.unreadCount", { count: value })}>
      {value > 99 ? "99+" : value}
    </span>
  ) : null;
}

export type Action =
  | { type: "name"; file: WorkspaceFile }
  | { type: "move"; files: WorkspaceFile[] }
  | { type: "purge"; files: WorkspaceFile[] }
  | { type: "folder" }
  | { type: "project" };

/**
 * The dialogs of the file lists, in the arrangement of the reference product: a title, one field or a short
 * explanation, and text buttons on the right. Moving browses the folders instead of listing every path.
 */
export function FileDialog({
  action,
  files,
  onClose,
  onSubmit,
}: {
  action: Action;
  files: WorkspaceFile[];
  onClose: () => void;
  onSubmit: (value: string) => Promise<void>;
}) {
  const t = useT();
  const field = useRef<HTMLInputElement>(null);
  const naming = action.type === "name" || action.type === "folder" || action.type === "project";
  const [value, setValue] = useState(
    action.type === "name"
      ? action.file.name
      : action.type === "folder"
        ? t("workspace.untitledFolder")
        : action.type === "project"
          ? t("workspace.untitledProject")
          : "",
  );
  // Where the move dialog is looking: `undefined` lists My files and the projects, `null` is the top of My files.
  const [place, setPlace] = useState<string | null | undefined>(
    action.type === "move" ? action.files[0].parentId : undefined,
  );
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  // The name is selected whole, ready to be typed over, once the dialog has put the focus in the field.
  useEffect(() => {
    const select = window.setTimeout(() => field.current?.select(), 0);
    return () => window.clearTimeout(select);
  }, []);
  const live = files.filter((file) => isContainer(file.kind) && !isTrashed(files, file));
  const moved = action.type === "move" ? action.files : [];
  // A folder cannot go into itself or into anything it holds, nor into one the person may not add to.
  const allowed = (folder: WorkspaceFile) =>
    can(folder, "canCreateChild") &&
    !moved.some((file) => file.id === folder.id || ancestry(files, folder).some((parent) => parent.id === file.id));
  const current = live.find((file) => file.id === place);
  const inProject = current ? [...ancestry(files, current), current][0].kind === "project" : false;
  const choices =
    place === undefined
      ? live.filter((file) => file.kind === "project" && allowed(file))
      : live.filter((file) => file.kind === "folder" && file.parentId === place && allowed(file));
  const title =
    action.type === "name"
      ? t("workspace.rename")
      : action.type === "folder"
        ? t("workspace.newFolder")
        : action.type === "project"
          ? t("workspace.newProject")
          : action.type === "purge"
            ? t("workspace.deleteForever")
            : moved.length === 1
              ? t("workspace.moveName", { name: embedded(moved[0].name) })
              : t("workspace.moveItems", { count: moved.length });
  const unchanged = action.type === "move" && (place === undefined || moved.every((file) => file.parentId === place));
  return (
    <Modal className="file-dialog" labelledBy="dialog-title" onClose={onClose} focus={field}>
      <form
        onSubmit={async (event) => {
          event.preventDefault();
          setBusy(true);
          try {
            await onSubmit(action.type === "move" ? (place ?? "") : limited(value.trim(), NAME_LENGTH));
            onClose();
          } catch (error) {
            setError(errorText(error));
            setBusy(false);
          }
        }}
      >
        <h2 id="dialog-title">{title}</h2>
        {action.type === "purge" ? (
          <p>
            {action.files.length === 1
              ? (() => {
                  // The name is set in bold where the translation puts it.
                  const [before, after] = t(
                    isContainer(action.files[0].kind) ? "workspace.folderWillBeDeleted" : "workspace.fileWillBeDeleted",
                    { name: "\u0000" },
                  ).split("\u0000");
                  return (
                    <>
                      {before}
                      <strong>
                        <UserText>{action.files[0].name}</UserText>
                      </strong>
                      {after}
                    </>
                  );
                })()
              : t("workspace.itemsWillBeDeleted", { count: action.files.length })}
          </p>
        ) : action.type === "move" ? (
          <div className="move-browser">
            <div className="move-place">
              {place !== undefined && (
                <button
                  type="button"
                  aria-label={t("workspace.back")}
                  data-tooltip={t("workspace.back")}
                  onClick={() => setPlace(current && current.kind !== "project" ? current.parentId : undefined)}
                >
                  <ArrowLeft size={20} className="ow-mirror" />
                </button>
              )}
              <strong>
                {place === undefined ? (
                  t("workspace.allLocations")
                ) : current ? (
                  <UserText>{current.name}</UserText>
                ) : (
                  t("workspace.myFiles")
                )}
              </strong>
            </div>
            {/* oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- Folder choices include icons and drill into the selected folder without submitting the form. */}
            <div className="move-list" role="listbox" aria-label={t("workspace.destination")}>
              {place === undefined && (
                // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- Folder choices include icons and drill into the selected folder without submitting the form.
                <button type="button" role="option" aria-selected={false} onClick={() => setPlace(null)}>
                  <HardDrive size={20} />
                  <span>{t("workspace.myFiles")}</span>
                  <ChevronRight size={20} className="ow-mirror" />
                </button>
              )}
              {choices.map((folder) => (
                <button
                  type="button"
                  // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- Folder choices include icons and drill into the selected folder without submitting the form.
                  role="option"
                  aria-selected={false}
                  key={folder.id}
                  onClick={() => setPlace(folder.id)}
                >
                  {folder.kind === "project" ? (
                    <FolderKanban size={20} />
                  ) : (
                    <FolderClosed size={20} fill="currentColor" />
                  )}
                  <span>
                    <UserText>{folder.name}</UserText>
                  </span>
                  <ChevronRight size={20} className="ow-mirror" />
                </button>
              ))}
              {place !== undefined && choices.length === 0 && (
                <p>{t(inProject || current ? "workspace.noFoldersInHere" : "workspace.noFoldersInMyFiles")}</p>
              )}
            </div>
          </div>
        ) : (
          <input
            ref={field}
            aria-label={t("workspace.name")}
            value={value}
            dir={value ? "auto" : undefined}
            onChange={(event) => setValue(limitedInput(event, NAME_LENGTH))}
            onKeyDown={(event) => {
              if (event.key === "Enter" && composing(event)) event.preventDefault();
            }}
            required
          />
        )}
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        <div className="dialog-actions">
          <button type="button" className="text-button" onClick={onClose}>
            {t("workspace.cancel")}
          </button>
          <button className="text-button" disabled={busy || (naming && !value.trim()) || unchanged}>
            {action.type === "purge"
              ? t("workspace.deleteForever2")
              : action.type === "move"
                ? t("workspace.move")
                : action.type === "name"
                  ? t("workspace.oK")
                  : t("workspace.create")}
          </button>
        </div>
      </form>
    </Modal>
  );
}

export function download(blob: Blob, name: string) {
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}
