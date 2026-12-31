import { errorText } from "@open-workspace/client-core/shell";
import { attachmentText, READ_SIZE } from "@open-workspace/client-core/storage";
import type { TextSource } from "@open-workspace/client-core/storage";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { pdfForPreview, viewerFor } from "@open-workspace/client-core/uploads";
import type { MailAttachment } from "@open-workspace/mail-contracts";
import { useEffect, useState } from "react";
import { blobOf, mailApi } from "./api";

export type AttachmentTarget = {
  mailbox: string;
  message: string;
  file: MailAttachment;
  part?: string;
  opener?: HTMLElement;
  read?: () => Promise<Blob>;
};

export async function attachmentBlob({ mailbox, message, file, part }: AttachmentTarget): Promise<Blob> {
  const answer = part
    ? await mailApi.part(mailbox, message, file.blobId, part)
    : await mailApi.attachment(mailbox, message, file);
  const blob = blobOf(answer.content, answer.type);
  if (viewerFor({ name: file.name, mediaType: blob.type }) === "pdf") {
    return (await pdfForPreview(blob)) ?? blob.slice(0, blob.size, "application/octet-stream");
  }
  return blob;
}

/** A user-initiated read of this specific message and file. Revoke its object URL as soon as the consumer closes. */
export function useAttachment(target: AttachmentTarget, text = false) {
  const [source, setSource] = useState<TextSource>();
  const [loaded, setLoaded] = useState<{ blob: Blob; url: string; type: string }>();
  const [error, setError] = useState("");
  const { mailbox, message, file, read, part: nested } = target;
  useEffect(
    () =>
      scheduleLoad(() => {
        let active = true,
          url: string | undefined;
        const controller = new AbortController();
        setSource(undefined);
        setLoaded(undefined);
        setError("");
        if (text) {
          const part = async (offset: number, length: number, signal: AbortSignal) => {
            const response = await mailApi.attachmentPart(
              mailbox,
              message,
              file.blobId,
              offset,
              length,
              signal,
              nested,
            );
            if (response.blobId !== file.blobId || response.part !== nested) throw new Error("Unexpected attachment.");
            return response;
          };
          void part(0, READ_SIZE, controller.signal)
            .then((first) => {
              if (!controller.signal.aborted) setSource(attachmentText(first, part));
            })
            .catch((failure) => {
              if (!controller.signal.aborted) setError(errorText(failure));
            });
          return () => controller.abort();
        }
        void (read ? read() : attachmentBlob(target))
          .then((blob) => {
            if (!active) return;
            url = URL.createObjectURL(blob);
            setLoaded({ blob, url, type: blob.type });
          })
          .catch((failure) => {
            if (active) setError(errorText(failure));
          });
        return () => {
          active = false;
          if (url) URL.revokeObjectURL(url);
        };
      }),
    [mailbox, message, file.blobId, file.name, read, text, nested],
  );
  return { loaded, source, error };
}
