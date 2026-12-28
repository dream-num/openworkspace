import { documentRoute } from "@open-workspace/core/navigation";
import { useEffect, useState } from "react";
import { appName, appOfKind, describe, kindById } from "../apps";
import { CapabilityRefusal } from "../capabilities";
import { FilePicker } from "../files/FilePicker";
import { loadLocale, nounParams, translate, useT } from "../i18n";
import { can } from "../model";
import type { Kind, WorkspaceFile } from "../model";
import {
  createFile,
  createFromUpload,
  deleteFile,
  filesChanged,
  openForCollaboration,
  readUpload,
  saveContent,
  sharingHere,
  updateFile,
} from "../storage";
import { embedded } from "../text";
import { Snackbar } from "../ui/Snackbar";
import { convertFile } from "./convert-file";
import type { Exchange } from "./session";

const canImport = (file: WorkspaceFile) => can(file, "canDuplicate");

async function snapshot(kind: Kind, source: File, exchange?: Exchange) {
  let data: unknown;
  if (exchange) {
    data = await exchange.importFile?.(source);
  } else {
    const product = await kindById(kind)?.editor?.();
    if (product) {
      await loadLocale();
      const now = Date.now();
      data = await convertFile(
        product,
        {
          id: crypto.randomUUID(),
          kind,
          name: source.name,
          parentId: null,
          createdAt: now,
          modifiedAt: now,
        },
        source,
      );
    }
  }
  if (!data) throw new Error(translate("workspace.theFileCouldNotBeImported"));
  return data;
}

/** Keep a failed conversion from leaving an empty file in the catalog. */
async function fill(created: WorkspaceFile, write: () => Promise<void>) {
  try {
    await write();
    return created;
  } catch (error) {
    await updateFile(created.id, { trashedAt: Date.now() }).catch(() => undefined);
    await deleteFile(created.id).catch(() => undefined);
    throw error;
  }
}

async function importFile(kind: Kind, parentId: string | null, source: File | WorkspaceFile, exchange?: Exchange) {
  const name = source.name.replace(/\.[^.]+$/, "") || source.name;
  const serverImport = sharingHere() && kindById(kind)?.serverImport;
  if (source instanceof File) {
    if (exchange?.importToFile) return exchange.importToFile(source, parentId);
    if (!serverImport) {
      const data = await snapshot(kind, source, exchange);
      const created = await createFile(kind, parentId, { name });
      return fill(created, () => saveContent(created.id, data, ""));
    }
  }

  // Drive authorizes a copy beside the original. Read only the new file, and leave PDF bytes on the server.
  const copy =
    source instanceof File
      ? await createFile(kind, parentId, { name, blob: source, importName: source.name })
      : await createFromUpload(source.id, kind);
  return fill(copy, async () => {
    let data: unknown;
    if (!serverImport) {
      const bytes = await readUpload(copy.id);
      if (!bytes) throw new Error(translate("workspace.theFileCouldNotBeImported"));
      data = await snapshot(kind, new File([bytes], source.name), exchange);
    }
    await openForCollaboration(copy.id, data);
    filesChanged();
  });
}

/** Keep the result on the page when a resize replaces the editor session. */
export function useImportNotice() {
  const t = useT();
  const [result, setResult] = useState<{ id: string; name: string }>();
  useEffect(() => {
    if (!result) return;
    const timer = window.setTimeout(() => setResult(undefined), 6000);
    return () => window.clearTimeout(timer);
  }, [result]);
  return {
    setResult,
    view: result && (
      <Snackbar
        className="toast fp-import-result"
        message={t("workspace.fileImport.created", { name: embedded(result.name) })}
        actionLabel={t("workspace.openInNewTab")}
        onAction={() => {
          window.open("#" + documentRoute(result.id), "_blank", "noopener,noreferrer");
          setResult(undefined);
        }}
      />
    ),
  };
}

/** Import leaves the source view mounted. Only the person's click on the result opens another tab. */
export function useFileImport(
  kind: Kind,
  parentId: string | null,
  notice: ReturnType<typeof useImportNotice>,
  exchange?: Exchange,
) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const app = appOfKind(kind);
  const extensions = kindById(kind)?.converts ?? exchange?.imports;

  async function run(source: File | WorkspaceFile) {
    try {
      const created = await importFile(kind, parentId, source, exchange);
      setOpen(false);
      notice.setResult({ id: created.id, name: source.name });
    } catch (error) {
      if (error instanceof CapabilityRefusal && error.code === "invalid_input")
        throw new Error(t("workspace.theFileCouldNotBeImported"));
      throw error;
    }
  }

  return {
    active: open,
    open: extensions?.length
      ? () => {
          notice.setResult(undefined);
          setOpen(true);
        }
      : undefined,
    view:
      open && extensions ? (
        <FilePicker
          title={t("workspace.fileImport.title", { app: app ? appName(app) : kind })}
          action={t("workspace.fileImport.create", nounParams(describe(kind).label))}
          initialTab="upload"
          kinds={["upload"]}
          acceptsFile={canImport}
          confirmFile={{ extensions, pending: t("workspace.importing"), run }}
          onClose={() => setOpen(false)}
        />
      ) : (
        notice.view
      ),
  };
}
