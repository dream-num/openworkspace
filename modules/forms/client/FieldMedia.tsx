import { FilePicker } from "@open-workspace/client-core/files/FilePicker";
import { useT } from "@open-workspace/client-core/i18n";
import { Image, Paperclip, X } from "@open-workspace/client-core/ui/icons";
import type { FormAttachment, FormImage } from "@open-workspace/forms-contracts";
import { useState } from "react";
import { MediaDialog } from "./BuilderDialogs";

export function ImageButton({ image, onChange }: { image?: FormImage; onChange: (image?: FormImage) => void }) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const label = image ? t("forms.builder.editMedia") : t("forms.media.insertImage");
  return (
    <div className="fm-image-actions">
      <button
        type="button"
        className="fm-btn fm-btn-icon"
        title={label}
        aria-label={label}
        onClick={() => setOpen(true)}
      >
        <Image size={20} />
      </button>
      {image && (
        <button
          type="button"
          className="fm-btn fm-btn-icon"
          aria-label={t("forms.media.removeImage")}
          onClick={() => onChange()}
        >
          <X size={16} />
        </button>
      )}
      {open && (
        <MediaDialog
          block={{ id: "", kind: "image", order: 0, ...image }}
          onClose={() => setOpen(false)}
          onSave={({ url, data, alt }) => {
            onChange({ url, data, alt });
            setOpen(false);
          }}
        />
      )}
    </div>
  );
}

export function AttachPicker({
  files = [],
  onChange,
  onClose,
}: {
  files?: FormAttachment[];
  onChange: (files: FormAttachment[]) => void;
  onClose: () => void;
}) {
  const t = useT();
  const label = t("forms.media.attach");
  return (
    <FilePicker
      multiple
      protectedFiles
      title={label}
      action={t("forms.builder.insert")}
      already={files.map((file) => file.id)}
      uploadFolder={async () => null}
      onClose={onClose}
      onPick={({ files: picked }) => {
        onChange([...files, ...picked.map(({ id, name }) => ({ id, name }))]);
        onClose();
      }}
    />
  );
}

export function AttachButton({
  files = [],
  iconOnly = false,
  className = "",
  onChange,
}: {
  files?: FormAttachment[];
  iconOnly?: boolean;
  className?: string;
  onChange: (files: FormAttachment[]) => void;
}) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const label = t("forms.media.attach");
  return (
    <>
      <button
        type="button"
        className={`${iconOnly ? "fm-btn fm-btn-icon" : "fm-btn fm-btn-sm fm-btn-ghost"}${className ? ` ${className}` : ""}`}
        aria-label={label}
        title={label}
        onClick={() => setOpen(true)}
      >
        <Paperclip size={iconOnly ? 20 : 16} />
        {!iconOnly && label}
      </button>
      {open && <AttachPicker files={files} onChange={onChange} onClose={() => setOpen(false)} />}
    </>
  );
}
