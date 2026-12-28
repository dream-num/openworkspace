import { fileTypeOf } from "@open-workspace/core/file-query";
import type { FilePickerOptions, FilePickerResult } from "@open-workspace/core/file-sending";
import { createElement, useEffect, useId, useMemo, useRef, useState } from "react";
import type { DragEvent, KeyboardEvent } from "react";
import { describe } from "../apps";
import { useLocale, useT } from "../i18n";
import { formatBytes, formatWhen, isMine } from "../model";
import type { WorkspaceFile } from "../model";
import { nameFilter } from "../names";
import { errorText, Modal, ProductIcon } from "../shell";
import { createFile, listFiles } from "../storage";
import { UserText } from "../text";
import { Button } from "../ui/Button";
import { IconButton } from "../ui/IconButton";
import {
  ChevronRight,
  Folder,
  FolderKanban,
  LayoutGrid,
  List,
  Lock,
  RefreshCw,
  Upload as UploadIcon,
  X,
} from "../ui/icons";
import { scheduleLoad } from "../ui/lifecycle";
import { LoadingBar } from "../ui/LoadingBar";
import { usePendingAction } from "../ui/usePendingAction";
import { extension, uploadIcon, uploadTone, viewerFor } from "../uploads";
import {
  acceptsMedia,
  DRAWN,
  drawnFor,
  filterByType,
  found,
  moved,
  offered,
  PICKER_TABS,
  remaining,
  room,
  rowsOf,
  tabOf,
  toggle,
  trail,
  unchoosable,
  unreached,
  uploads,
  usable,
} from "./picker-logic";
import type { PickerTab } from "./picker-logic";
import { gridTarget, PickerCard, PickerSearch, PickerTypes } from "./PickerControls";
import "./file-picker.css";

/*
 * The one Drive picker of the workspace (OD3, decision 0093, point 5): every app that takes a file chooses it here.
 * After Google's file picker: the tabs Recent, My files, Shared with me, Shared drives and Upload, a search over all
 * of them, a list of rows, Cancel and Select at the bottom. Its size follows the Picker API's bounds, at most
 * 1051×650 and at least 566×350 where the window allows (docs/ui/drive.md, "The shared picker"). What it may choose is
 * the app's options; a file it may not choose says why instead of being left out, except for kinds the app does not
 * take. Upload puts files from the device into the folder the app names, `App/Place` in the uploader's Drive; one that
 * did not arrive can be tried again. A long list is drawn as far as one has scrolled.
 *
 * By keyboard: the tabs and the list are each one stop of Tab, with the arrows inside. In the list Space chooses a
 * file, Enter chooses it and ends the choice, Enter or the arrow into it opens a folder, Backspace goes up, and the
 * focus follows into the folder and back to it. From the search, the down arrow goes to the list.
 */

interface PickerProps extends FilePickerOptions {
  /** The dialog's title, as the app names the act: "Insert files using Drive". */
  title?: string;
  /** An app can further restrict existing files, for example by the filename its importer accepts. */
  acceptsFile?: (file: WorkspaceFile) => boolean;
  /** The label of the button that ends the choice: "Insert", "Add". Select by default. */
  action?: string;
  /** Start in the cover grid with type filters and an option to switch to the list. */
  previews?: boolean;
  /** A separate explicit action on the chosen files. Keyboard selection never invokes it. */
  primaryAction?: {
    label(count: number): string;
    run(files: WorkspaceFile[]): Promise<void>;
  };
  /**
   * Where Upload puts files: the app's place in the uploader's Drive, given by the app's own capability, as Chat's
   * upload preparation. A caller using confirmFile handles its own upload on confirmation.
   */
  uploadFolder?: () => Promise<string | null>;
  /** The tab it opens on. Recent by default. */
  initialTab?: PickerTab;
  onClose(): void;
}

/** A single-file importer needs the original bytes only after confirmation. Cancelling leaves Drive untouched. */
export type FilePickerProps = PickerProps &
  (
    | { onPick(result: FilePickerResult<WorkspaceFile>): void; confirmFile?: never }
    | {
        action: string;
        confirmFile: { extensions: readonly string[]; pending: string; run(file: File | WorkspaceFile): Promise<void> };
        onPick?: never;
        primaryAction?: never;
        multiple?: false;
        uploadFolder?: never;
      }
  );

interface Uploading {
  key: string;
  name: string;
  file: File;
  state: "uploading" | "done" | "failed";
  error?: string;
  id?: string;
}

export function FilePicker(props: FilePickerProps) {
  const {
    title,
    action,
    previews,
    primaryAction,
    confirmFile,
    acceptsFile,
    uploadFolder,
    initialTab = "recent",
    onPick,
    onClose,
    ...options
  } = props;
  const t = useT();
  const locale = useLocale();
  const titleId = useId();
  const search = useRef<HTMLInputElement>(null);
  const device = useRef<HTMLInputElement>(null);
  const browse = useRef<HTMLButtonElement>(null);
  const [local, setLocal] = useState<File>();
  const [files, setFiles] = useState<WorkspaceFile[]>();
  const [failed, setFailed] = useState("");
  const [tab, setTab] = useState<PickerTab>(initialTab);
  const [folder, setFolder] = useState<string>();
  const [query, setQuery] = useState("");
  const [grid, setGrid] = useState(Boolean(previews));
  const [type, setType] = useState<string>();
  const [actionError, setActionError] = useState("");
  const primary = usePendingAction();
  const busy = !!primary.pending;
  const [chosen, setChosen] = useState<string[]>([]);
  const [sent, setSent] = useState<Uploading[]>([]);
  const [dragging, setDragging] = useState(false);
  const [over, setOver] = useState("");
  const [cursor, setCursor] = useState<string>();
  const [drawn, setDrawn] = useState({ view: "", count: DRAWN });
  const list = useRef<HTMLUListElement>(null);
  const body = useRef<HTMLDivElement>(null);
  // The dialog can mount after the picker while its overlay loads.
  const [tabList, setTabList] = useState<HTMLDivElement | null>(null);
  // Set when the keyboard opens or leaves a folder: the focus goes to that row, or to the first.
  const refocus = useRef<{ id?: string }>(undefined);
  // Closed, the dialog starts no further upload.
  const live = useRef(true);
  const offersUpload = uploads(options, Boolean(uploadFolder || confirmFile));
  const explicit = Boolean(primaryAction || confirmFile);
  const extensions = confirmFile?.extensions;
  const formats = extensions?.map((ext) => ext.toUpperCase()).join(", ") ?? "";
  const accept = extensions ? extensions.map((ext) => `.${ext}`).join(",") : options.mediaTypes?.join(",");
  const tabs = PICKER_TABS.filter((each) => each !== "upload" || offersUpload);

  const reason = (error: unknown) => (unreached(error) ? t("workspace.picker.unreached") : errorText(error));
  const load = () => {
    setFailed("");
    return listFiles().then(
      (all) => {
        const listed = usable(all);
        // Upload can finish before the initial catalog request returns.
        setFiles((current) => {
          if (!current?.length) return listed;
          const uploaded = new Set(current.map((file) => file.id));
          return [...listed.filter((file) => !uploaded.has(file.id)), ...current];
        });
      },
      (error: unknown) => setFailed(reason(error)),
    );
  };
  useEffect(
    () =>
      scheduleLoad(() => {
        void load();
      }),
    [],
  );
  useEffect(() => {
    live.current = true;
    return () => {
      live.current = false;
    };
  }, []);

  const byId = useMemo(() => new Map((files ?? []).map((file) => [file.id, file])), [files]);
  const searching = query.trim() !== "";
  const catalog = useMemo(() => {
    if (!acceptsFile && !extensions) return files;
    return files?.filter((file) => {
      if (file.kind === "folder" || file.kind === "project") return true;
      if (extensions && !extensions.includes(extension(file.name))) return false;
      return !acceptsFile || acceptsFile(file);
    });
  }, [files, acceptsFile, extensions]);
  const types = useMemo(() => {
    if (!previews || !catalog) return [];
    const available = new Set(catalog.filter((file) => offered(file, options)).map(fileTypeOf));
    available.delete("folder");
    const ordered = ["doc", "sheet", "slide", "smartdoc", "pdf", "image", "video", "audio", "archive", "file"];
    return [...ordered.filter((id) => available.has(id)), ...[...available].filter((id) => !ordered.includes(id))];
  }, [previews, catalog, options.kinds, options.mediaTypes]);
  const typeLabel = (id: string) => {
    switch (id) {
      case "image":
        return t("workspace.search.images");
      case "video":
        return t("workspace.search.video");
      case "audio":
        return t("workspace.search.audio");
      case "archive":
        return t("workspace.search.archive");
      case "file":
        return t("workspace.search.otherFiles");
      default:
        return describe(id).plural;
    }
  };
  const rows = useMemo(() => {
    if (!catalog) return undefined;
    const available = filterByType(catalog, type, searching);
    if (searching) return found(available, options, nameFilter(query, locale));
    return tab === "upload" ? [] : rowsOf(tab, available, options, folder);
  }, [catalog, type, tab, folder, query, locale, options.kinds, options.mediaTypes, options.folders]);
  const path = folder ? trail(files ?? [], folder) : [];
  // Uploads under way are chosen once they are there, so they keep their places until then.
  const held = [...chosen, ...sent.filter((entry) => entry.state === "uploading").map((entry) => entry.key)];
  const left = options.multiple ? remaining(options, held) : undefined;
  // Each view, a tab, a folder or a search, starts at its top with the first rows drawn.
  const view = JSON.stringify([tab, folder, query.trim(), type, grid]);
  const count = drawn.view === view ? drawn.count : DRAWN;
  const shown = rows?.slice(0, count);
  const reached = shown?.some((file) => file.id === cursor) ? cursor : rows?.[0]?.id;
  const selection = chosen.flatMap((id) => byId.get(id) ?? []);
  const selected = local ? [local] : selection;
  const failedUpload = primaryAction && sent.some((entry) => entry.state === "failed");
  const canFinish =
    selected.length > 0 &&
    (!!local || selection.length === chosen.length) &&
    !failedUpload &&
    !sent.some((entry) => entry.state === "uploading");
  const countLabel =
    busy && confirmFile
      ? confirmFile.pending
      : [
          selected.length ? t("workspace.picker.chosen", { count: selected.length }) : "",
          left !== undefined ? t("workspace.picker.left", { count: left }) : "",
        ]
          .filter(Boolean)
          .join(" · ");
  const [errorSource, setErrorSource] = useState([chosen, local] as const);
  if (!Object.is(errorSource[0], chosen) || !Object.is(errorSource[1], local)) {
    setErrorSource([chosen, local] as const);
    setActionError("");
  }

  const focusRow = (id: string | undefined) => {
    const element =
      id === undefined
        ? undefined
        : [...(list.current?.children ?? [])].find((each) => (each as HTMLElement).dataset.file === id);
    ((element ?? list.current) as HTMLElement | null)?.focus();
  };
  useEffect(() => {
    if (body.current) body.current.scrollTop = 0;
  }, [view]);
  useEffect(() => {
    if (!refocus.current || !rows) return;
    const at = Math.max(
      0,
      rows.findIndex((file) => file.id === refocus.current!.id),
    );
    if (at >= count) {
      setDrawn({ view, count: drawnFor(at) });
      return;
    }
    refocus.current = undefined;
    focusRow(rows[at]?.id);
  }, [rows, count]);
  const onScroll = () => {
    const element = body.current;
    if (
      element &&
      rows &&
      count < rows.length &&
      element.scrollHeight - element.scrollTop - element.clientHeight < element.clientHeight
    )
      setDrawn({ view, count: count + DRAWN });
  };

  useEffect(() => {
    const strip = tabList;
    if (!strip) return;
    const reveal = () =>
      strip
        .querySelector<HTMLElement>('[aria-selected="true"]')
        ?.scrollIntoView({ block: "nearest", inline: "nearest" });
    const update = () => {
      const offset = Math.abs(strip.scrollLeft);
      strip.toggleAttribute("data-before", offset > 1);
      strip.toggleAttribute("data-after", offset + strip.clientWidth < strip.scrollWidth - 1);
    };
    const observer = new ResizeObserver(() => {
      reveal();
      update();
    });
    observer.observe(strip);
    strip.addEventListener("scroll", update);
    return () => {
      observer.disconnect();
      strip.removeEventListener("scroll", update);
    };
  }, [tabList, tab, searching, offersUpload, locale]);

  const open = (next: PickerTab) => {
    setTab(next);
    setFolder(undefined);
    setQuery("");
  };
  const choose = (file: WorkspaceFile) => {
    if (unchoosable(file, options, held)) return;
    if (confirmFile) {
      setLocal(undefined);
      setOver("");
    }
    setChosen((current) => toggle(current, file.id, options));
  };
  const finish = (ids = chosen) => {
    const picked = ids.map((id) => byId.get(id)).filter((file): file is WorkspaceFile => Boolean(file));
    if (picked.length)
      onPick?.({
        files: picked,
        uploaded: sent.filter((entry) => entry.id && ids.includes(entry.id)).map((entry) => entry.id!),
      });
  };

  const enter = (file: WorkspaceFile) => {
    setFolder(file.id);
    setQuery("");
    if (searching || tab === "recent" || tab === "upload" || file.kind === "project") setTab(tabOf(files ?? [], file));
  };
  const opens = (file: WorkspaceFile) => file.kind === "folder" || file.kind === "project";
  const onListKey = (event: KeyboardEvent<HTMLUListElement>) => {
    if (event.altKey || event.ctrlKey || event.metaKey || !rows) return;
    const at = rows.findIndex((file) => file.id === reached);
    const arrow = grid && event.key.startsWith("Arrow") && at >= 0;
    const next = arrow ? gridTarget(event.currentTarget, event.key, at) : moved(event.key, at, rows.length);
    const file = rows[at];
    const into = getComputedStyle(event.currentTarget).direction === "rtl" ? "ArrowLeft" : "ArrowRight";
    if (next !== undefined && !rows[next]) {
      if (event.key === "ArrowUp") search.current?.focus();
    } else if (next !== undefined) {
      setCursor(rows[next].id);
      if (next < count) focusRow(rows[next].id);
      else {
        refocus.current = { id: rows[next].id };
        setDrawn({ view, count: drawnFor(next) });
      }
    } else if (event.key === "Backspace" && folder) {
      refocus.current = { id: folder };
      setFolder(path.at(-2)?.id);
    } else if (
      file &&
      opens(file) &&
      (event.key === "Enter" ||
        event.key === into ||
        (event.key === " " && !(file.kind === "folder" && options.folders)))
    ) {
      refocus.current = {};
      enter(file);
    } else if (file && (event.key === " " || (explicit && event.key === "Enter"))) choose(file);
    else if (file && event.key === "Enter" && (chosen.includes(file.id) || !unchoosable(file, options, held))) {
      if (!sent.some((entry) => entry.state === "uploading"))
        finish(chosen.includes(file.id) ? chosen : toggle(chosen, file.id, options));
    } else return;
    event.preventDefault();
  };
  const onTabKey = (event: KeyboardEvent<HTMLDivElement>) => {
    const turned = getComputedStyle(event.currentTarget).direction === "rtl";
    const key =
      event.key === (turned ? "ArrowLeft" : "ArrowRight")
        ? "ArrowDown"
        : event.key === (turned ? "ArrowRight" : "ArrowLeft")
          ? "ArrowUp"
          : event.key;
    const next =
      event.key === "ArrowDown" || event.key === "ArrowUp" ? undefined : moved(key, tabs.indexOf(tab), tabs.length);
    if (next === undefined) return;
    event.preventDefault();
    open(tabs[next]);
    (event.currentTarget.children[next] as HTMLElement | undefined)?.focus();
  };

  /** Files from the device, into the app's folder, each chosen once it is there; those there is no room for stay out. */
  async function upload(brought: FileList | File[] | null) {
    if (!brought?.length || busy) return;
    if (confirmFile) {
      const file = brought[0];
      const valid = brought.length === 1 && confirmFile.extensions.includes(extension(file.name));
      setChosen([]);
      setLocal(valid ? file : undefined);
      setOver(valid ? "" : t("workspace.picker.chooseOneFormat", { formats }));
      return;
    }
    if (!uploadFolder) return;
    if (Array.from(brought).some((file) => !acceptsMedia(file.type, options.mediaTypes))) {
      setOver(t("workspace.picker.unsupportedMedia"));
      return;
    }
    const given = Array.from(brought).slice(0, room(options, held, brought.length));
    const skipped = brought.length - given.length;
    setOver(
      skipped
        ? options.multiple || !given.length
          ? t("workspace.picker.notUploaded", { count: skipped, limit: options.limit ?? 0 })
          : t("workspace.picker.oneOnly")
        : "",
    );
    if (!given.length) return;
    const entries = given.map((file) => ({
      key: crypto.randomUUID(),
      name: file.name,
      state: "uploading" as const,
      file,
    }));
    setSent((current) => [...current, ...entries]);
    await bring(entries);
  }

  /** One that did not arrive, again, if there is still room for it. */
  function again(entry: Uploading) {
    const fits = room(options, held, 1) > 0;
    setOver(fits ? "" : t("workspace.picker.limitReached", { limit: options.limit ?? 0 }));
    if (!fits) return;
    setSent((current) =>
      current.map((each) => (each.key === entry.key ? { ...each, state: "uploading", error: undefined } : each)),
    );
    void bring([entry]);
  }

  async function bring(entries: Uploading[]) {
    let target: string | null;
    try {
      target = await uploadFolder!();
    } catch (error) {
      const keys = new Set<string>(entries.map((entry) => entry.key));
      setSent((current) =>
        current.map((entry) => (keys.has(entry.key) ? { ...entry, state: "failed", error: reason(error) } : entry)),
      );
      return;
    }
    for (const entry of entries) {
      if (!live.current) return;
      try {
        const viewer = viewerFor({ name: entry.name, mediaType: entry.file.type });
        const preview =
          viewer === "image"
            ? await import("../thumbnails").then((thumbs) => thumbs.imageThumbnail(entry.file)).catch(() => undefined)
            : undefined;
        const made = await createFile("upload", target, {
          name: entry.name,
          blob: entry.file,
          ...(preview ? { preview } : {}),
        });
        setFiles((current) => [...(current ?? []).filter((file) => file.id !== made.id), made]);
        setSent((current) =>
          current.map((each) => (each.key === entry.key ? { ...each, state: "done", id: made.id } : each)),
        );
        setChosen((current) => (current.includes(made.id) ? current : toggle(current, made.id, options)));
      } catch (error) {
        setSent((current) =>
          current.map((each) => (each.key === entry.key ? { ...each, state: "failed", error: reason(error) } : each)),
        );
      }
    }
  }
  const drop = (event: DragEvent<HTMLDivElement>) => {
    event.preventDefault();
    setDragging(false);
    void upload(event.dataTransfer.files);
  };

  const why = (reason: ReturnType<typeof unchoosable>) =>
    reason === "protected"
      ? t("workspace.picker.protected")
      : reason === "already"
        ? t("workspace.picker.already")
        : reason === "limit"
          ? t("workspace.picker.limitReached", { limit: options.limit ?? 0 })
          : undefined;
  const where = (file: WorkspaceFile) =>
    file.driveId
      ? (byId.get(file.driveId)?.name ?? t("workspace.picker.drives"))
      : file.shared
        ? t("workspace.picker.shared")
        : isMine(file)
          ? t("workspace.picker.mine")
          : (file.owner?.name ?? "");

  // A function, not a component: a row keeps its element between renders, so a double click reaches it.
  const row = (file: WorkspaceFile, at: number) => {
    const container = opens(file);
    const reason = unchoosable(file, options, held);
    const selectable = !reason;
    const checked = chosen.includes(file.id) || reason === "already";
    const Icon =
      file.kind === "upload"
        ? uploadIcon(file)
        : file.kind === "project"
          ? FolderKanban
          : file.kind === "folder"
            ? Folder
            : undefined;
    const label = why(reason === "kind" ? undefined : reason);
    const mark = (size: number) => (
      <span className="fp-icon">
        {Icon ? (
          <Icon
            size={size}
            className={container ? "fp-folder" : `fp-tone-${uploadTone(file)}`}
            filled={container}
            aria-hidden
          />
        ) : (
          <ProductIcon kind={file.kind} size={size} />
        )}
      </span>
    );
    const location =
      searching || tab === "recent"
        ? where(file)
        : file.owner && !isMine(file)
          ? (file.owner.name ?? "")
          : t("workspace.picker.me");
    const when = formatWhen(file.openedAt ?? file.savedAt ?? file.modifiedAt, locale);
    const openFolder = container && (
      <button
        type="button"
        tabIndex={-1}
        className="fp-open"
        aria-label={t("workspace.picker.openFolder", { name: file.name })}
        title={t("workspace.picker.openFolder", { name: file.name })}
        onClick={(event) => {
          event.stopPropagation();
          enter(file);
        }}
      >
        <ChevronRight size={18} />
      </button>
    );
    return (
      // oxlint-disable-next-line jsx-a11y/click-events-have-key-events -- Keyboard activation is delegated to the file list to support virtualized rows.
      <li
        key={file.id}
        // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-to-interactive-role, jsx-a11y/prefer-tag-over-role -- The virtualized file list supports multiselection and keyboard navigation across unloaded rows.
        role="option"
        aria-posinset={at + 1}
        aria-setsize={rows?.length}
        aria-selected={checked}
        aria-disabled={!container && !selectable}
        className={`${grid ? "fp-card" : "fp-row"}${checked ? " is-chosen" : ""}${!container && !selectable ? " is-disabled" : ""}`}
        title={label ?? file.name}
        data-file={file.id}
        tabIndex={file.id === reached ? 0 : -1}
        onFocus={() => setCursor(file.id)}
        onClick={(event) => {
          if (confirmFile && event.detail > 1) return;
          if (container && !(file.kind === "folder" && options.folders && selectable)) enter(file);
          else choose(file);
        }}
        onDoubleClick={() =>
          container ? enter(file) : !confirmFile && !options.multiple && selectable && finish([file.id])
        }
      >
        {grid ? (
          <PickerCard file={file} selected={checked} icon={mark(20)} fallback={mark(40)}>
            {container ? (
              <>
                {t(file.kind === "project" ? "workspace.picker.drive" : "workspace.picker.path")}
                {openFolder}
              </>
            ) : (
              (label ?? (
                <>
                  <span title={location}>{location}</span>
                  <span>{when}</span>
                </>
              ))
            )}
          </PickerCard>
        ) : (
          <>
            <span className="fp-check" aria-hidden>
              {checked ? "✓" : ""}
            </span>
            {mark(20)}
            <span className="fp-name">
              <UserText>{file.name}</UserText>
              {container && (
                <span className="sr-only">
                  {t(file.kind === "project" ? "workspace.picker.drive" : "workspace.picker.path")}
                </span>
              )}
              {label && (
                <small className="fp-why">
                  {reason === "protected" && <Lock size={14} aria-hidden />}
                  {label}
                </small>
              )}
            </span>
            <span className="fp-where">{location}</span>
            <span className="fp-when">{when}</span>
            {openFolder}
          </>
        )}
      </li>
    );
  };

  const uploadTab = !searching && tab === "upload" && (!failed || !!confirmFile);
  const DeviceIcon = local ? uploadIcon(local) : UploadIcon;
  return (
    <Modal
      labelledBy={titleId}
      className="fp-dialog"
      focus={confirmFile && uploadTab ? browse : search}
      onClose={() => {
        if (!busy) onClose();
      }}
    >
      <header className="fp-head">
        <h2 id={titleId}>{title ?? t("workspace.picker.title")}</h2>
        <IconButton icon={X} disabled={busy} label={t("workspace.picker.close")} onClick={onClose} />
      </header>
      <PickerSearch
        input={search}
        label={t("workspace.picker.search")}
        query={query}
        disabled={busy}
        onChange={setQuery}
        onDown={() => {
          if (rows?.length) focusRow(reached);
        }}
      />
      <div
        tabIndex={-1}
        ref={setTabList}
        inert={busy}
        className="fp-tabs"
        role="tablist"
        aria-label={t("workspace.picker.places")}
        onKeyDown={onTabKey}
      >
        {tabs.map((each) => (
          <button
            key={each}
            type="button"
            role="tab"
            id={`${titleId}-${each}`}
            aria-controls={`${titleId}-panel`}
            aria-selected={!searching && tab === each}
            tabIndex={tab === each ? 0 : -1}
            className="fp-tab"
            onClick={() => open(each)}
          >
            {t(`workspace.picker.${each}`)}
          </button>
        ))}
      </div>
      {previews && !uploadTab && !!types.length && (
        <div className="fp-tools">
          <PickerTypes types={types} label={typeLabel} value={type} disabled={busy} onChange={setType} />
          <IconButton
            icon={grid ? List : LayoutGrid}
            label={t(grid ? "workspace.listView" : "workspace.gridView")}
            disabled={busy}
            onClick={() => setGrid(!grid)}
          />
        </div>
      )}
      {!searching && path.length > 0 && (
        <nav inert={busy} className="fp-path" aria-label={t("workspace.picker.path")}>
          <button type="button" onClick={() => setFolder(undefined)}>
            {t(`workspace.picker.${tab}`)}
          </button>
          {path.map((entry) => (
            <span key={entry.id}>
              <ChevronRight size={16} aria-hidden />
              <button
                type="button"
                onClick={() => setFolder(entry.id)}
                aria-current={entry.id === folder ? "location" : undefined}
              >
                <UserText>{entry.name}</UserText>
              </button>
            </span>
          ))}
        </nav>
      )}
      <div
        ref={body}
        inert={busy}
        className="fp-body"
        onScroll={onScroll}
        role="tabpanel"
        id={`${titleId}-panel`}
        {...(searching ? { "aria-label": t("workspace.picker.results") } : { "aria-labelledby": `${titleId}-${tab}` })}
      >
        {failed && !uploadTab && (
          <p role="alert" className="fp-status">
            {failed}{" "}
            <button type="button" className="fp-link" onClick={() => void load()}>
              {t("workspace.tryAgain")}
            </button>
          </p>
        )}
        {uploadTab ? (
          <div
            className={`fp-upload${dragging ? " is-dragging" : ""}`}
            onDragOver={(event) => {
              event.preventDefault();
              setDragging(true);
            }}
            onDragLeave={() => setDragging(false)}
            onDrop={drop}
          >
            {createElement(DeviceIcon, { size: 48, "aria-hidden": true })}
            <p>{local ? <UserText>{local.name}</UserText> : t("workspace.picker.dropHere")}</p>
            {confirmFile && (
              <p className="fp-formats">
                {local ? formatBytes(local.size) : t("workspace.picker.formats", { formats })}
              </p>
            )}
            <button ref={browse} type="button" className="fp-primary" onClick={() => device.current?.click()}>
              {t(local ? "workspace.picker.chooseAnother" : "workspace.picker.browse")}
            </button>
            <input
              ref={device}
              type="file"
              accept={accept}
              hidden
              multiple={Boolean(options.multiple)}
              aria-label={t("workspace.picker.browse")}
              onChange={(event) => {
                void upload(event.target.files);
                event.target.value = "";
              }}
            />
            {over && (
              <p className="fp-over">
                <output>{over}</output>
              </p>
            )}
            {sent.length > 0 && (
              <ul className="fp-sent" aria-label={t("workspace.picker.uploads")}>
                {sent.map((entry) => (
                  <li key={entry.key} data-state={entry.state}>
                    <UserText>{entry.name}</UserText>
                    {entry.state === "failed" && (
                      <span className="fp-again">
                        <button
                          type="button"
                          className="fp-link fp-again"
                          aria-label={t("workspace.picker.again", { name: entry.name })}
                          onClick={() => again(entry)}
                        >
                          <RefreshCw size={16} aria-hidden />
                          {t("workspace.tryAgain")}
                        </button>
                        {primaryAction && (
                          <IconButton
                            icon={X}
                            size="sm"
                            label={t("workspace.picker.removeUpload", { name: entry.name })}
                            onClick={() => setSent((current) => current.filter((each) => each.key !== entry.key))}
                          />
                        )}
                      </span>
                    )}
                    <span>
                      <output>
                        {entry.state === "uploading"
                          ? t("workspace.picker.uploading")
                          : entry.state === "done"
                            ? t("workspace.picker.uploaded")
                            : entry.error}
                      </output>
                    </span>
                  </li>
                ))}
              </ul>
            )}
          </div>
        ) : (
          !failed && (
            <>
              {!rows && <LoadingBar placement="overlay" label={t("workspace.picker.loading")} />}
              <ul
                ref={list}
                className={grid ? "fp-list fp-grid" : "fp-list"}
                // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-to-interactive-role, jsx-a11y/prefer-tag-over-role -- The virtualized file list supports multiselection and keyboard navigation across unloaded rows.
                role="listbox"
                aria-label={t(`workspace.picker.${searching ? "results" : tab}`)}
                aria-multiselectable={Boolean(options.multiple)}
                aria-busy={!rows}
                tabIndex={rows?.length ? -1 : 0}
                onKeyDown={onListKey}
              >
                {shown?.map(row)}
              </ul>
              {rows?.length === 0 && (
                <div className="fp-status">
                  <p>
                    <output>{t(searching || type ? "workspace.picker.noMatches" : "workspace.picker.empty")}</output>
                  </p>
                  {previews && (searching || type) && (
                    <Button
                      onClick={() => {
                        setType(undefined);
                        setQuery("");
                        search.current?.focus();
                      }}
                    >
                      {t("workspace.search.clearFilters")}
                    </Button>
                  )}
                </div>
              )}
            </>
          )
        )}
      </div>
      {failedUpload && !uploadTab && (
        <p className="fp-error" role="alert">
          <button type="button" className="fp-link" onClick={() => open("upload")}>
            {t("workspace.picker.reviewUploads")}
          </button>
        </p>
      )}
      {actionError && (
        <p className="fp-error" role="alert">
          {actionError}
        </p>
      )}
      <footer className={explicit ? "fp-foot fp-choice" : "fp-foot"}>
        <span className="fp-count">
          <output>{countLabel}</output>
        </span>
        {explicit && !!selected.length && (
          <div className="fp-selected">
            {selected.map((file) => (
              <button
                type="button"
                key={file instanceof File ? file.name : file.id}
                disabled={busy}
                title={file.name}
                aria-label={t("workspace.picker.remove", { name: file.name })}
                onClick={() => (file instanceof File ? setLocal(undefined) : choose(file))}
              >
                <UserText>{file.name}</UserText>
                <X size={16} aria-hidden />
              </button>
            ))}
          </div>
        )}
        <Button disabled={busy} onClick={onClose}>
          {t("workspace.cancel")}
        </Button>
        {!confirmFile && (
          <Button
            variant={primaryAction ? "outlined" : "filled"}
            disabled={!canFinish || busy}
            onClick={() => finish()}
          >
            {action ?? t("workspace.picker.select")}
          </Button>
        )}
        {explicit && (
          <Button
            variant="filled"
            {...primary.click(
              "confirm",
              async () => {
                setActionError("");
                try {
                  if (confirmFile) await confirmFile.run(selected[0]);
                  else await primaryAction?.run(selection);
                } catch (error) {
                  setActionError(reason(error));
                }
              },
              !canFinish,
            )}
          >
            {primaryAction ? primaryAction.label(selection.length) : action}
          </Button>
        )}
      </footer>
    </Modal>
  );
}
