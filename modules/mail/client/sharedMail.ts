import type { SharedMail } from "@open-workspace/client-core/apps";
import { translate } from "@open-workspace/client-core/i18n";
import { canAttachCopy } from "@open-workspace/client-core/model";
import { fileAsNow, readUpload } from "@open-workspace/client-core/storage";
import { MAIL_ATTACHMENTS_LIMIT } from "@open-workspace/mail-contracts";
import { base64Of, mailApi } from "./api";
import type { DraftCard, DraftFile } from "./drafts";

let pending: (SharedMail & { address: string; key: string }) | undefined;

export async function composeShared(mail: SharedMail) {
  const mailbox = (await mailApi.mailboxes()).find((box) => box.rights.sendAs && box.state !== "reconnect");
  if (!mailbox) throw new Error(translate("workspace.send.noMailbox"));
  const key = crypto.randomUUID();
  pending = { ...mail, key, address: mailbox.address };
  location.hash = `#/mail/${encodeURIComponent(mailbox.address)}/inbox?shared=${key}`;
}

export function takeSharedMail(key: string, user: string, workspace: string, address: string) {
  const item = pending;
  if (item?.key !== key) return;
  pending = undefined;
  if (item.user !== user || item.workspace !== workspace || item.address !== address) return;
  const file = item.file;
  const card = file && { file: file.id, name: file.name, kind: file.kind };
  return {
    draft: { subject: item.subject, text: item.text, cards: card && !item.asAttachment ? [card] : [] },
    attachment: item.asAttachment ? card : undefined,
  };
}

export const attachmentLimit = (limit?: number) => (limit && limit > 0 ? limit : MAIL_ATTACHMENTS_LIMIT);

export async function attachmentOf(name: string, blob: Blob, mediaType?: string): Promise<DraftFile> {
  return {
    name,
    type: blob.type || mediaType || "application/octet-stream",
    size: blob.size,
    content: await base64Of(blob),
  };
}

/** A menu or a saved draft can be stale. Recheck Drive access and limit the actual bytes before encoding. */
export async function driveAttachment(card: DraftCard, limit: number, used = 0): Promise<DraftFile> {
  const failed = () => new Error(translate("mail.compose.copyFailed", undefined, { name: card.name }));
  const checkSize = (size: number) => {
    if (used + size > limit)
      throw new Error(translate("mail.compose.tooLarge", undefined, { megabytes: Math.round(limit / 1024 / 1024) }));
  };
  const file = await fileAsNow(card.file).catch(() => undefined);
  if (!file || !canAttachCopy(file)) throw failed();
  if (file.size !== undefined) checkSize(file.size);
  const blob = await readUpload(file.id).catch(() => undefined);
  if (!blob) throw failed();
  checkSize(blob.size);
  return attachmentOf(file.name, blob, file.mediaType);
}
