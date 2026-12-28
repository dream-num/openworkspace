import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import { token } from "./module.ts";

/*
 * "Agent changes need review" (AGP-050 to AGP-053, decision 0069 item 8), for whatever writes a document's content
 * outside the Office module: the files module's own saves ask here before they keep an agent's content. The Office
 * module answers, since it keeps the setting; neither imports the other. Looked up when used, because the Office
 * module starts after the files module it needs.
 */
export interface DocumentReview {
  /**
   * Whether this call's change to the document's content must go into a worktree instead of the main document: the
   * call is an agent's, an app's or a service account's, and the document's owner asks for review, or asked for it
   * when the call's task was queued (AGP-052). Throws `not_enabled` for such a call where the organization offers no
   * worktrees: the change may reach neither the main document nor a worktree nobody could see.
   */
  holds(context: ExecutionContext, file: string): Promise<boolean>;
}

export const DOCUMENT_REVIEW = token<DocumentReview>(
  "office.review",
  "whether an agent's change to a document must be reviewed first",
  "on-use",
);

/** A receipt for one native edit, set only after the collaboration service accepts its mutations.
 * Keep the route on the server call, not in client arguments or serialized execution contexts. */
export interface DocumentSave {
  file: string;
  revision: number;
  worktree?: string;
}

const saveReceipt = Symbol("document save receipt");
interface Receipt {
  request: string;
  file: string;
  previous?: DocumentSave;
  saved?: DocumentSave;
  read?: number;
}
type Observed = ExecutionContext & { [saveReceipt]?: Receipt };

export function observeDocumentSave(context: ExecutionContext, file: string, previous?: DocumentSave) {
  const receipt: Receipt = { request: context.requestId, file, previous };
  const observed: Observed = { ...context, [saveReceipt]: receipt };
  return { context: observed, result: () => receipt.saved, read: () => receipt.read };
}

function receiptFor(context: ExecutionContext, file: string) {
  const receipt = (context as Observed)[saveReceipt];
  if (receipt && receipt.request === context.requestId && receipt.file === file) return receipt;
}

/** Record the version that provided the tool result, even if a subsequent save wins the race. */
export function recordDocumentRead(context: ExecutionContext, file: string, revision: number) {
  const receipt = receiptFor(context, file);
  if (receipt) receipt.read = revision;
}

export function recordDocumentSave(context: ExecutionContext, save: DocumentSave) {
  const receipt = receiptFor(context, save.file);
  if (receipt) receipt.saved = save;
}

export function previousDocumentSave(context: ExecutionContext, file: string) {
  return receiptFor(context, file)?.previous;
}

export function savedDocument(context: ExecutionContext, file: string) {
  return receiptFor(context, file)?.saved;
}

/** Never verify or continue an edit on another branch when a policy or draft changes mid-run. */
export function checkDocumentScope(context: ExecutionContext, file: string, worktree?: string) {
  const receipt = receiptFor(context, file);
  const expected = receipt?.saved ?? receipt?.previous;
  if (expected && expected.worktree !== worktree) {
    throw new WorkspaceError(
      "conflict",
      "The saved draft or its review policy changed. Reopen the document before continuing.",
    );
  }
}

/** What a way in that has no worktree to write to answers an agent with. */
export const reviewHeld = () =>
  new WorkspaceError(
    "forbidden",
    "This document's owner asks that agent changes be reviewed. Write through the document tools, which keep the change in a worktree, and submit it with office.worktree.submit.",
    { detail: { resolution: "ask_resource_owner", review: "required" } },
  );
