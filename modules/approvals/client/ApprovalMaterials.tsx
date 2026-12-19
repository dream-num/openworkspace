import { useEffect, useId, useState } from "react";
import type { ApprovalHubItem } from "@open-workspace/core/approvals";
import type { ApprovalMaterialsProps } from "@open-workspace/client-core/apps";
import { FilePicker } from "@open-workspace/client-core/files/FilePicker";
import { useT } from "@open-workspace/client-core/i18n";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import { errorText, Modal } from "@open-workspace/client-core/shell";
import { listFiles } from "@open-workspace/client-core/storage";
import { UserText } from "@open-workspace/client-core/text";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { CircleCheckBig, ExternalLink, Eye, Paperclip, X } from "@open-workspace/client-core/ui/icons";
import { approvalsApi } from "./api";
import "./materials.css";

export function AttachFiles({ already, disabled, limit, onPick }: {
  limit?: number;
  already: string[];
  disabled?: boolean;
  onPick: (files: WorkspaceFile[]) => void;
}) {
  const t = useT();
  const [open, setOpen] = useState(false);
  return <>
    <button type="button" className="am-action" disabled={disabled || (limit !== undefined && already.length >= limit)} onClick={() => setOpen(true)}>
      <Paperclip size={18}/>{t("approvals.materials.attach")}
    </button>
    {open && <FilePicker multiple limit={limit} already={already} acceptsFile={file => !file.source} uploadFolder={async () => null}
      onClose={() => setOpen(false)} onPick={({ files }) => { setOpen(false); onPick(files); }}/>}
  </>;
}

function ApprovalPicker({ selected, exclude, onClose, onPick }: {
  selected: string[];
  exclude?: string;
  onClose: () => void;
  onPick: (items: ApprovalHubItem[]) => void;
}) {
  const t = useT();
  const heading = useId();
  const [items, setItems] = useState<ApprovalHubItem[]>();
  const [error, setError] = useState("");
  const [query, setQuery] = useState("");
  const [chosen, setChosen] = useState<string[]>([]);
  useEffect(() => {
    let live = true;
    void approvalsApi.listHub({ view: "all", kind: "template", limit: 200 }).then(
      result => { if (live) setItems(result.items); },
      cause => { if (live) setError(errorText(cause)); },
    );
    return () => { live = false; };
  }, []);
  const match = query.trim().toLocaleLowerCase();
  const visible = items?.filter(item => item.id !== exclude && !selected.includes(item.id)
    && [item.title, item.requester.name].some(text => text.toLocaleLowerCase().includes(match)));
  return <Modal className="am-picker" labelledBy={heading} onClose={onClose}>
    <header><h2 id={heading}>{t("approvals.materials.link")}</h2>
      <IconButton icon={X} label={t("workspace.close")} onClick={onClose}/>
    </header>
    <input type="search" aria-label={t("approvals.materials.search")} placeholder={t("approvals.materials.search")}
      value={query} onChange={e => setQuery(e.target.value)}/>
    <div className="am-options">
      {error ? <p role="alert">{error}</p> : !visible ? <p role="status">{t("approvals.loading")}</p>
        : !visible.length ? <p role="status">{t("approvals.materials.empty")}</p>
          : visible.map(item => <label key={item.id}>
            <Checkbox checked={chosen.includes(item.id)} onChange={e => setChosen(e.target.checked
              ? [...chosen, item.id] : chosen.filter(id => id !== item.id))}/>
            <span><UserText>{item.title}</UserText>
              <small><UserText>{item.requester.name}</UserText> · {t(`approvals.status.${item.status}`)}</small>
            </span>
          </label>)}
    </div>
    <footer className="dialog-actions">
      <button type="button" className="text-button" onClick={onClose}>{t("workspace.cancel")}</button>
      <button type="button" className="primary" disabled={!chosen.length} onClick={() =>
        onPick((items ?? []).filter(item => chosen.includes(item.id)))}>{t("approvals.materials.add", { count: chosen.length })}</button>
    </footer>
  </Modal>;
}

export default function ApprovalMaterials({ files, requestIds, catalog, onPreview, previewFileId, excludeFileId, excludeRequestId, disabled, onChange }: ApprovalMaterialsProps) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const [names, setNames] = useState<Map<string, string>>();
  const [titles, setTitles] = useState<Record<string, string | null>>({});
  const lookup = !catalog && files.some(file => !file.name);
  useEffect(() => {
    if (!lookup) return;
    let live = true;
    void listFiles().then(visible => {
      if (live) setNames(new Map(visible.filter(file => !file.trashedAt).map(file => [file.id, file.name])));
    }, () => { if (live) setNames(new Map()); });
    return () => { live = false; };
  }, [lookup]);

  // A linked request contributes no copied title or form data to another request.
  useEffect(() => {
    let live = true;
    async function resolveTitles() {
      for (const id of requestIds) {
        if (Object.hasOwn(titles, id)) continue;
        const title = await approvalsApi.getRequest(id).then(request => request.title, () => null);
        if (!live) return;
        setTitles(prev => ({ ...prev, [id]: title }));
      }
    }
    void resolveTitles();
    return () => { live = false; };
  }, [requestIds]);

  if (!onChange && !files.length && !requestIds.length) return null;
  function row(key: string, name: string, href: string, remove: () => void, preview?: WorkspaceFile) {
    const current = preview && preview.id === previewFileId;
    return <div className="am-row" key={key}>
      {preview && onPreview ? (
        <button type="button" className="am-preview" aria-current={current || undefined} onClick={() => onPreview(preview)}>
          <UserText>{name}</UserText><Eye size={16} aria-hidden/>
        </button>
      ) : href ? (
        <a href={href} target="_blank" rel="noopener noreferrer"><UserText>{name}</UserText><ExternalLink size={16} aria-hidden/></a>
      ) : <span>{name}</span>}
      {onChange && <IconButton icon={X} label={t("approvals.materials.remove", { name })} disabled={disabled} onClick={remove}/>}
    </div>;
  }
  return <section className="am-materials" aria-label={t("approvals.materials.heading")}>
    {!files.length && !requestIds.length ? <strong>{t("approvals.materials.heading")}</strong> : (
      <div className="am-groups">
        {files.length > 0 && <div className="am-group">
          <strong><Paperclip size={18} aria-hidden/>{t("approvals.materials.files", { count: files.length })}</strong>
          {files.map(({ fileId, name, versionNumber }, index) => {
            const available = catalog?.find(item => item.id === fileId && !item.trashedAt);
            const title = name || available?.name || names?.get(fileId);
            const version = versionNumber ? "?viewSnapshot=1&docVersion=" + versionNumber : "";
            const label = title && versionNumber ? title + " · " + t("approvals.versionBadge", { version: versionNumber }) : title;
            return row(fileId + version, label || t(catalog || names ? "approvals.materials.hiddenFile" : "workspace.picker.loading"),
              title ? "#/file/" + encodeURIComponent(fileId) + version : "",
              () => onChange?.(files.filter((_, i) => i !== index), requestIds),
              !available?.protected && !versionNumber ? available : undefined);
          })}
        </div>}
        {requestIds.length > 0 && <div className="am-group">
          <strong><CircleCheckBig size={18} aria-hidden/>{t("approvals.materials.requests", { count: requestIds.length })}</strong>
          {requestIds.map(id => row(id, titles[id] || t(titles[id] === null ? "approvals.materials.hiddenRequest" : "approvals.loading"),
            titles[id] ? "#/approvals/" + encodeURIComponent(id) : "",
            () => onChange?.(files, requestIds.filter(other => other !== id))))}
        </div>}
      </div>
    )}
    {onChange && <>
      <div className="am-buttons">
        <AttachFiles already={[...files.map(file => file.fileId), ...(excludeFileId ? [excludeFileId] : [])]} disabled={disabled}
          onPick={picked => onChange([...files, ...picked.map(file => ({ fileId: file.id, name: file.name }))], requestIds)}/>
        <button type="button" className="am-action" disabled={disabled} onClick={() => setOpen(true)}>
          <CircleCheckBig size={18}/>{t("approvals.materials.link")}
        </button>
      </div>
      {(files.length > 0 || requestIds.length > 0) && <small>{t(excludeFileId ? "approvals.materials.driveAccess" : "approvals.materials.access")}</small>}
      {open && <ApprovalPicker selected={requestIds} exclude={excludeRequestId} onClose={() => setOpen(false)}
        onPick={picked => {
          setOpen(false);
          setTitles(prev => ({ ...prev, ...Object.fromEntries(picked.map(item => [item.id, item.title])) }));
          onChange(files, [...requestIds, ...picked.map(item => item.id)]);
        }}/>}
    </>}
  </section>;
}
