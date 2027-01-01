import { createHash } from "node:crypto";
import type { Transcript, TranscriptDriveFile } from "@open-workspace/core/call-artifacts";
import type { ExecutionContext } from "@open-workspace/core/context";
import { isWorkspaceError, WorkspaceError } from "@open-workspace/core/errors";
import { fileRef } from "@open-workspace/core/files";
import type { WorkspaceRole } from "@open-workspace/core/organization";
import type { Authorization } from "@open-workspace/server-core/authorization";
import type { CallMeetingInfo } from "@open-workspace/server-core/call-agents";
import { callerOf } from "@open-workspace/server-core/documents";
import type { Caller, Documents } from "@open-workspace/server-core/documents";
import type { Memberships } from "@open-workspace/server-core/memberships";
import { speakerLabels } from "./subtitles.ts";

/*
 * Filing a finished meeting transcript as a document in Drive (BP27):
 * - Saved in the owner's My Drive › "Meet Recordings" folder (same deterministic folder as Meet Recordings).
 * - Contains timestamped speaker lines in a valid Univer Doc snapshot and searchable preview.
 * - Optionally shares viewer access with invited active organization members (never guests automatically).
 * - The reader preserves edits. Explicit refiling can replace the snapshot with the corrected transcript.
 */

const RECORDINGS_FOLDER = "Meet Recordings";
const GENERATIONS = 50;

const ofOrganization = (role: WorkspaceRole | undefined) => role === "owner" || role === "admin" || role === "member";

function stableId(...parts: string[]) {
  const hex = createHash("sha256").update(parts.join("\n")).digest("hex");
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-8${hex.slice(13, 16)}-${((parseInt(hex[16], 16) & 3) | 8).toString(16)}${hex.slice(17, 20)}-${hex.slice(20, 32)}`;
}

function formatOffset(ms: number) {
  const totalSeconds = Math.max(0, Math.floor(ms / 1000));
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;
  const pad = (n: number) => String(n).padStart(2, "0");
  return hours > 0 ? `${pad(hours)}:${pad(minutes)}:${pad(seconds)}` : `${pad(minutes)}:${pad(seconds)}`;
}

/** Renders transcript passages into readable timestamped lines for the filed Drive document. */
export function formatTranscriptDocument(title: string, transcript: Transcript, names: ReadonlyMap<string, string>) {
  const lines: string[] = [title, ""];
  if (!transcript.segments.length) {
    lines.push("(No speech segments recorded.)");
  } else {
    const label = speakerLabels(transcript.segments);
    for (const seg of transcript.segments) {
      const speaker = (seg.speaker.confirmedUserId ? names.get(seg.speaker.confirmedUserId) : undefined) ?? label(seg);
      const text = seg.text.trim() || (seg.evidence?.marks?.includes("inaudible") ? "[inaudible]" : "");
      if (!text) continue;
      lines.push(`[${formatOffset(seg.startMs)}] ${speaker}: ${text}`);
    }
  }
  return lines.join("\n");
}

function docSnapshot(id: string, title: string, text: string) {
  // Native paragraph edits need an identity and an initial style, including blank lines.
  const paragraphs = [];
  const normalized = text.replace(/\r\n/g, "\n").replace(/\r/g, "\n");
  const dataStream = `${normalized.replace(/\n/g, "\r")}\r\n`;
  for (let i = 0; i < dataStream.length; i++) {
    if (dataStream[i] === "\r")
      paragraphs.push({ startIndex: i, paragraphId: `para_${paragraphs.length}`, paragraphStyle: { lineSpacing: 1 } });
  }
  return {
    id,
    title,
    body: {
      dataStream,
      textRuns: [],
      paragraphs,
      sectionBreaks: [{ startIndex: dataStream.length - 1, sectionId: "section_0" }],
    },
    documentStyle: {},
  };
}

export interface TranscriptDriveOptions {
  documents?: Documents;
  authorization?: Authorization;
  memberships?: Memberships;
  meetingInfo?: () => CallMeetingInfo | undefined;
  now?: () => number;
}

export interface FiledTranscriptResult {
  driveFile: TranscriptDriveFile;
  link: string;
  shared: { user: string; role: "viewer" | "editor" }[];
}

export function createTranscriptDriveFiling(options: TranscriptDriveOptions) {
  const now = options.now ?? Date.now;

  async function folderOf(documents: Documents, owner: Caller) {
    for (let generation = 0, raced = 0; generation < GENERATIONS; generation++) {
      const id = stableId("recording.folder", owner.workspace, owner.user, String(generation));
      const entry = await documents.entry(owner.workspace, id);
      if (entry) {
        if (entry.kind === "folder" && !entry.inTrash && (await documents.allowed(owner, id, "create_child")))
          return id;
        continue;
      }
      try {
        await documents.create(owner, { id, kind: "folder", name: RECORDINGS_FOLDER, parentId: null, ifAbsent: true });
        return id;
      } catch (error) {
        if (raced++ < 3 && (await documents.entry(owner.workspace, id))) {
          generation--;
          continue;
        }
        throw error;
      }
    }
    throw new WorkspaceError("unavailable", `No "${RECORDINGS_FOLDER}" folder could be created in Drive.`);
  }

  async function rolesOf(workspace: string, users: string[]) {
    const map = new Map<string, WorkspaceRole>();
    if (!users.length || !options.memberships) return map;
    if (options.memberships.roles) return options.memberships.roles(workspace, users);
    for (const user of users) {
      const found = (await options.memberships.of(user)).find((entry) => entry.id === workspace);
      if (found) map.set(user, found.role);
    }
    return map;
  }

  async function fileTranscript(
    context: ExecutionContext,
    transcript: Transcript,
    callId: string,
    opts: { shareWithInvitees?: boolean; preserveExisting?: boolean } = {},
  ): Promise<FiledTranscriptResult> {
    const { documents, authorization, memberships } = options;
    if (!documents)
      throw new WorkspaceError("not_configured", "Filing transcripts in Drive requires the Drive module.");

    const info = await options
      .meetingInfo?.()
      ?.forCall(context.workspace, callId)
      .catch(() => undefined);
    const speakerIds = [
      ...new Set(transcript.segments.map((seg) => seg.speaker.confirmedUserId).filter((v): v is string => Boolean(v))),
    ];
    const people =
      speakerIds.length && memberships ? await memberships.people(context.workspace, speakerIds).catch(() => []) : [];
    const names = new Map(people.map((person) => [person.id, person.name]));
    const baseTitle = info?.title?.trim() ? `${info.title.trim()} — Transcript` : "Meeting Transcript";
    const text = formatTranscriptDocument(baseTitle, transcript, names);
    const preview = text.slice(0, 280);

    const caller = callerOf(context);
    let resolvedFolder = transcript.driveFile?.folder;

    const original = stableId("transcription.drive", context.workspace, transcript.id);
    let fileId = transcript.driveFile?.file ?? original;
    let existingEntry = await documents.entry(context.workspace, fileId);
    // Filing may have succeeded before the transcript recorded the file link.
    if (!opts.preserveExisting && (!existingEntry || existingEntry.inTrash) && fileId !== original) {
      fileId = original;
      existingEntry = await documents.entry(context.workspace, fileId);
    }
    if (existingEntry && !existingEntry.inTrash) {
      if (!(await documents.allowed(caller, fileId, "read")))
        throw new WorkspaceError(
          "forbidden",
          "You do not have permission to access the existing Drive file for this transcript.",
        );
      // An editor opening a document, or an automatic retry, must not publish a new snapshot.
      if (!opts.preserveExisting && (await documents.allowed(caller, fileId, "edit"))) {
        const current = await documents.read(caller, fileId);
        await documents.save(
          caller,
          fileId,
          { snapshot: docSnapshot(fileId, existingEntry.name, text), preview },
          current.revision,
        );
      }
      resolvedFolder = existingEntry.parentId ?? resolvedFolder;
    } else {
      if (opts.preserveExisting && (transcript.driveFile || existingEntry?.inTrash))
        throw new WorkspaceError("not_found", "The transcript document is unavailable.");
      const folder = await folderOf(documents, caller);
      if (existingEntry?.inTrash)
        fileId = stableId("transcription.drive", context.workspace, transcript.id, String(now()));
      try {
        // Automatic filing and the first manual open can both reach this point before either writes.
        existingEntry = await documents.create(
          caller,
          { id: fileId, kind: "smartdoc", name: baseTitle, parentId: folder, ifAbsent: true },
          { snapshot: docSnapshot(fileId, baseTitle, text), preview },
        );
      } catch (error) {
        if (!isWorkspaceError(error) || error.code !== "conflict") throw error;
        const winner = await documents.find(caller, fileId);
        if (!winner || (winner.kind !== "doc" && winner.kind !== "smartdoc")) throw error;
        existingEntry = winner;
      }
      resolvedFolder = existingEntry.parentId ?? undefined;
    }

    const shared: { user: string; role: "viewer" | "editor" }[] = [];
    if (opts.shareWithInvitees && authorization && info) {
      const candidates = [...new Set([info.host, ...info.invitees])].filter((user) => user !== context.actor.id);
      const roles = await rolesOf(context.workspace, candidates);
      for (const user of candidates) {
        if (!ofOrganization(roles.get(user))) continue;
        try {
          await authorization.grant(context, fileRef(context.workspace, fileId), { kind: "user", id: user }, "viewer");
          shared.push({ user, role: "viewer" });
        } catch {
          // Only report invitees whose viewer grant actually succeeded.
        }
      }
    }

    const driveFile: TranscriptDriveFile = {
      file: fileId,
      ...(resolvedFolder ? { folder: resolvedFolder } : {}),
      name: existingEntry?.name ?? baseTitle,
      at: now(),
    };
    return { driveFile, link: `#/file/${fileId}`, shared };
  }

  return { fileTranscript };
}
