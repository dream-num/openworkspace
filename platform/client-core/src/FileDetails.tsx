import { Fragment, lazy, Suspense } from "react";
import { describe } from "./apps";
import type { DetailsDialogProps } from "./FileDetailsDialog";
import { useLocale, useT } from "./i18n";
import { ancestry, displayDate, formatBytes } from "./model";
import type { WorkspaceFile } from "./model";
import { LoadingBar } from "./ui/LoadingBar";
import { extension, uploadFormatLabel, viewerFor } from "./uploads";

/** Sizes from a gigabyte up are given in GB, as storage is; smaller ones as `formatBytes` gives them. */
export const formatSize = (bytes: number) =>
  bytes >= 1024 ** 3 ? `${(bytes / 1024 ** 3).toFixed(bytes >= 10 * 1024 ** 3 ? 0 : 1)} GB` : formatBytes(bytes);

/** "PNG image" for an uploaded picture, the product's file name otherwise. */
export function typeLabel(file: WorkspaceFile, t: (id: string, params?: Record<string, string>) => string) {
  if (file.kind !== "upload") return describe(file.kind).label;
  const suffix = uploadFormatLabel(file) ?? extension(file.name).toUpperCase();
  const viewer = viewerFor(file);
  const id =
    viewer === "image"
      ? "workspace.upload.image"
      : viewer === "video"
        ? "workspace.upload.video"
        : viewer === "audio"
          ? "workspace.upload.audio"
          : "workspace.upload.file";
  return suffix ? t(id, { type: suffix }) : t("workspace.file");
}

const FileDetailsDialog = lazy(() => import("./FileDetailsDialog"));

/** File information is loaded when opened. The file lists only need the labels and sizes above. */
export function DetailsDialog(props: DetailsDialogProps) {
  return (
    <Suspense fallback={<LoadingBar placement="dialog" />}>
      <FileDetailsDialog {...props} />
    </Suspense>
  );
}

/** The same file facts in a standalone dialog or alongside a document preview. */
export function FileFacts({
  file,
  files,
  ownerLabel,
  rootLabel,
}: {
  file: WorkspaceFile;
  files: WorkspaceFile[];
  ownerLabel?: string;
  rootLabel?: string;
}) {
  const t = useT();
  const locale = useLocale();
  const when = (time?: number) => (time ? displayDate(time, locale, { dateStyle: "medium", timeStyle: "short" }) : "—");
  const path = ancestry(files, file);
  const root = path[0]?.kind === "project" ? [] : [rootLabel ?? t("workspace.myFiles")];
  const rows: [string, string][] = [
    ["workspace.details.type", typeLabel(file, t)],
    ...(file.kind === "upload" ? [["workspace.details.size", formatSize(file.size ?? 0)] as [string, string]] : []),
    ["workspace.details.location", [...root, ...path.map((parent) => parent.name)].join(" / ")],
    ["workspace.details.owner", ownerLabel ?? t("workspace.me")],
    ["workspace.details.modified", when(file.modifiedAt)],
    ["workspace.details.opened", when(file.openedAt)],
    ["workspace.details.created", when(file.createdAt)],
  ];
  return (
    <dl>
      {rows.map(([label, value]) => (
        <Fragment key={label}>
          <dt>{t(label)}</dt>
          <dd>{value}</dd>
        </Fragment>
      ))}
    </dl>
  );
}
