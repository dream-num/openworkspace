import { appById } from "@open-workspace/client-core/apps";
import type { ApprovalMaterialsProps } from "@open-workspace/client-core/apps";
import { formatSize, typeLabel } from "@open-workspace/client-core/FileDetails";
import { FilePicker } from "@open-workspace/client-core/files/FilePicker";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { can, displayDate } from "@open-workspace/client-core/model";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import { ProductIcon } from "@open-workspace/client-core/shell";
import { listFiles } from "@open-workspace/client-core/storage";
import { UserText } from "@open-workspace/client-core/text";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { CircleCheckBig, Download, ExternalLink, Eye, Paperclip, X } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import type { ApprovalRequestDetail } from "@open-workspace/core/approvals";
import { Suspense, useEffect, useState } from "react";
import { approvalsApi } from "./api";
import { ApprovalPicker, LinkedRequest } from "./ApprovalPicker";
import { requestAmount } from "./RequestFields";
import "./materials.css";

export function AttachFiles({
  already,
  disabled,
  limit,
  onPick,
}: {
  limit?: number;
  already: string[];
  disabled?: boolean;
  onPick: (files: WorkspaceFile[]) => void;
}) {
  const t = useT();
  const [open, setOpen] = useState(false);
  return (
    <>
      <button
        type="button"
        className="am-action"
        disabled={disabled || (limit !== undefined && already.length >= limit)}
        onClick={() => setOpen(true)}
      >
        <Paperclip size={18} />
        {t("approvals.materials.attach")}
      </button>
      {open && (
        <FilePicker
          multiple
          limit={limit}
          already={already}
          acceptsFile={(file) => !file.source}
          uploadFolder={async () => null}
          onClose={() => setOpen(false)}
          onPick={({ files }) => {
            setOpen(false);
            onPick(files);
          }}
        />
      )}
    </>
  );
}

export default function ApprovalMaterials({
  files,
  requestIds,
  catalog,
  onPreview,
  previewFileId,
  excludeFileId,
  excludeRequestId,
  disabled,
  onChange,
}: ApprovalMaterialsProps) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const locale = useLocale();
  const [visible, setVisible] = useState<WorkspaceFile[]>();
  const [requests, setRequests] = useState<Record<string, ApprovalRequestDetail | null>>({});
  const [preview, setPreview] = useState("");
  const [linked, setLinked] = useState("");
  const [downloading, setDownloading] = useState(false);
  const [failed, setFailed] = useState(false);
  const drive = appById("drive");
  const Viewer = drive?.fileReview;
  const lookup = !catalog && files.length > 0;
  useEffect(() => {
    if (!lookup) return;
    let live = true;
    void listFiles().then(
      (result) => {
        if (live) setVisible(result);
      },
      () => {
        if (live) setVisible([]);
      },
    );
    return () => {
      live = false;
    };
  }, [lookup]);

  // Resolve links under the reader's own permissions. Never persist their titles or form data.
  const references = JSON.stringify(requestIds);
  useEffect(() => {
    let live = true;
    async function resolveRequests() {
      for (const id of requestIds) {
        if (!live) return;
        const value = await approvalsApi.getRequest(id).catch(() => null);
        if (live) setRequests((prev) => ({ ...prev, [id]: value }));
      }
    }
    void resolveRequests();
    return () => {
      live = false;
    };
  }, [references]);

  if (!onChange && !files.length && !requestIds.length) return null;
  const available = catalog ?? visible;
  const entries = files.map((item) => ({
    ...item,
    file: available?.find((file) => file.id === item.fileId && !file.trashedAt),
  }));
  const versions = Object.fromEntries(
    entries.flatMap((item) => (item.versionNumber ? [[item.fileId, item.versionNumber] as const] : [])),
  );
  const reviewable = entries.flatMap(({ file }) => (file && !file.protected && !file.source ? [file] : []));
  const downloadable = reviewable.filter((file) => can(file, "canDownload"));
  async function downloadFiles() {
    if (!drive?.downloadArchive || downloading) return;
    setDownloading(true);
    setFailed(false);
    try {
      await drive.downloadArchive(downloadable, versions);
    } catch {
      setFailed(true);
    } finally {
      setDownloading(false);
    }
  }
  return (
    <section className="am-materials" aria-label={t("approvals.materials.heading")}>
      {!files.length && !requestIds.length ? (
        <strong>{t("approvals.materials.heading")}</strong>
      ) : (
        <div className="am-groups">
          {files.length > 0 && (
            <div className="am-group">
              <strong>
                <Paperclip size={18} aria-hidden />
                {t("approvals.materials.files", { count: files.length })}
              </strong>
              {entries.map(({ fileId, name, versionNumber, file }, index) => {
                const title = file?.name ?? (onChange ? name : undefined);
                const version = versionNumber ? "?viewSnapshot=1&docVersion=" + versionNumber : "";
                const label =
                  title && versionNumber
                    ? title + " · " + t("approvals.versionBadge", { version: versionNumber })
                    : title;
                const canPreview = file && reviewable.includes(file) && (onPreview || Viewer);
                const body = (
                  <>
                    {file && <ProductIcon kind={file.kind} size={20} />}
                    <span className="am-info">
                      <UserText>{label ?? ""}</UserText>
                      {file && (
                        <small>
                          {typeLabel(file, t)}
                          {file.size !== undefined && " · " + formatSize(file.size)}
                        </small>
                      )}
                    </span>
                  </>
                );
                return (
                  <div className="am-row" key={fileId + version}>
                    {file && canPreview ? (
                      <button
                        type="button"
                        className="am-preview"
                        aria-label={title}
                        aria-current={fileId === previewFileId || undefined}
                        onClick={() => (onPreview ? onPreview(file, reviewable) : setPreview(file.id))}
                      >
                        {body}
                        <Eye size={16} aria-hidden />
                      </button>
                    ) : label ? (
                      <a
                        href={"#/file/" + encodeURIComponent(fileId) + version}
                        target="_blank"
                        rel="noopener noreferrer"
                      >
                        {body}
                        <ExternalLink size={16} aria-hidden />
                      </a>
                    ) : (
                      <span>{t(available ? "approvals.materials.hiddenFile" : "workspace.picker.loading")}</span>
                    )}
                    {onChange && (
                      <IconButton
                        icon={X}
                        label={t("approvals.materials.remove", { name: label ?? t("approvals.detail.file") })}
                        disabled={disabled}
                        onClick={() =>
                          onChange(
                            files.filter((_, i) => i !== index),
                            requestIds,
                          )
                        }
                      />
                    )}
                  </div>
                );
              })}
            </div>
          )}
          {requestIds.length > 0 && (
            <div className="am-group">
              <strong>
                <CircleCheckBig size={18} aria-hidden />
                {t("approvals.materials.requests", { count: requestIds.length })}
              </strong>
              {requestIds.map((id) => {
                const request = requests[id];
                const amount = request && requestAmount(request);
                const fallback = t(request === null ? "approvals.materials.hiddenRequest" : "approvals.loading");
                return (
                  <div className="am-row" key={id}>
                    {request ? (
                      <button
                        type="button"
                        className="am-preview"
                        aria-label={request.title}
                        onClick={() => setLinked(id)}
                      >
                        <span className="am-info">
                          <UserText>{request.title}</UserText>
                          <small>
                            {t(`approvals.status.${request.status}`)} · <UserText>{request.requesterName}</UserText>
                          </small>
                          <small>
                            {displayDate(request.createdAt, locale, { dateStyle: "medium" })}
                            {amount && " · " + amount}
                          </small>
                        </span>
                        <Eye size={16} aria-hidden />
                      </button>
                    ) : (
                      <span>{fallback}</span>
                    )}
                    {onChange && (
                      <IconButton
                        icon={X}
                        label={t("approvals.materials.remove", { name: request?.title ?? fallback })}
                        disabled={disabled}
                        onClick={() =>
                          onChange(
                            files,
                            requestIds.filter((other) => other !== id),
                          )
                        }
                      />
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}
      {!onChange && drive?.downloadArchive && downloadable.length > 1 && (
        <div className="am-buttons">
          <button type="button" className="am-action" onClick={downloadFiles} disabled={downloading}>
            <Download size={16} />
            {t(downloading ? "approvals.materials.packing" : "approvals.materials.download", {
              count: downloadable.length,
            })}
          </button>
          {downloadable.length < files.length && <small>{t("approvals.materials.skipped")}</small>}
          {failed && <small role="alert">{t("approvals.materials.downloadFailed")}</small>}
        </div>
      )}
      {onChange && (
        <>
          <div className="am-buttons">
            <AttachFiles
              already={[...files.map((file) => file.fileId), ...(excludeFileId ? [excludeFileId] : [])]}
              disabled={disabled}
              onPick={(picked) =>
                onChange([...files, ...picked.map((file) => ({ fileId: file.id, name: file.name }))], requestIds)
              }
            />
            <button type="button" className="am-action" disabled={disabled} onClick={() => setOpen(true)}>
              <CircleCheckBig size={18} />
              {t("approvals.materials.link")}
            </button>
          </div>
          {(files.length > 0 || requestIds.length > 0) && (
            <small>{t(excludeFileId ? "approvals.materials.driveAccess" : "approvals.materials.access")}</small>
          )}
          {open && (
            <ApprovalPicker
              selected={requestIds}
              exclude={excludeRequestId}
              onClose={() => setOpen(false)}
              onPick={(picked) => {
                setOpen(false);
                onChange(files, [...requestIds, ...picked.map((item) => item.id)]);
              }}
            />
          )}
        </>
      )}
      {linked && <LinkedRequest id={linked} onClose={() => setLinked("")} />}
      {preview && Viewer && (
        <Suspense fallback={<LoadingBar label={t("approvals.loading")} />}>
          <Viewer
            files={reviewable}
            versions={onChange && !Object.keys(versions).length ? undefined : versions}
            initialId={preview}
            onClose={() => setPreview("")}
          />
        </Suspense>
      )}
    </section>
  );
}
