/*
 * Server- and client-shared validation for BP56 Forms & BP55 Approvals.
 * Re-exported from the shared form engine in `@open-workspace/core/forms`.
 */
export {
  assertSafeRegex,
  baseFieldTypeForQuestion,
  formatAnswerForSheet,
  formatAnswerForTable,
  isEmptyAnswer,
  isSafeHttpUrl,
  neutralizeSpreadsheetFormula,
  validateAllReachableAnswers,
  validateQuestionAnswer,
  type ValidationIssue,
} from "@open-workspace/core/forms";

import { isSafeHttpUrl, validateFormStructure as validateEngine } from "@open-workspace/core/forms";
import type { ValidationIssue } from "@open-workspace/core/forms";
import { templateById } from "./templates.ts";
import { textSizes } from "./types.ts";
import type { FormFormat, FormImage, FormQuestion, FormSection, FormTheme } from "./types.ts";

export function validImageData(data: unknown): data is string {
  return (
    typeof data === "string" &&
    data.length <= 512 * 1024 &&
    /^data:image\/(?:webp|png|jpeg);base64,[A-Za-z0-9+/]+=*$/u.test(data)
  );
}

/** Standard Google Forms file-upload type categories mapped to disjoint file extensions. */
export const formUploadFileCategories = [
  { id: "document", extensions: ["doc", "docx", "odt", "rtf", "txt", "md"] },
  { id: "presentation", extensions: ["ppt", "pptx", "odp", "key"] },
  { id: "spreadsheet", extensions: ["xls", "xlsx", "ods", "csv", "tsv"] },
  { id: "drawing", extensions: ["svg", "drawio", "ai", "eps", "psd"] },
  { id: "pdf", extensions: ["pdf"] },
  { id: "image", extensions: ["png", "jpg", "jpeg", "gif", "webp", "bmp", "heic", "tif", "tiff"] },
  { id: "video", extensions: ["mp4", "mov", "webm", "avi", "mkv", "m4v"] },
  { id: "audio", extensions: ["mp3", "wav", "m4a", "ogg", "flac", "aac"] },
] as const;

export type FormUploadFileCategoryId = (typeof formUploadFileCategories)[number]["id"];
export const formUploadMaxFileCounts = [1, 5, 10] as const;
export const formUploadMaxFileSizesMb = [1, 5, 10, 25, 50, 100] as const;

export function normalizeAllowedExtensions(allowedExtensions?: readonly string[]): string[] {
  if (!allowedExtensions?.length) return [];
  const out: string[] = [];
  for (const raw of allowedExtensions) {
    const clean = raw.trim().toLowerCase().replace(/^\./, "");
    if (clean && !out.includes(clean)) out.push(clean);
  }
  return out;
}

export function selectedUploadCategories(allowedExtensions?: readonly string[]): FormUploadFileCategoryId[] {
  const allowed = new Set(normalizeAllowedExtensions(allowedExtensions));
  if (!allowed.size) return [];
  return formUploadFileCategories.filter((cat) => cat.extensions.some((ext) => allowed.has(ext))).map((cat) => cat.id);
}

export function toggleUploadCategory(
  allowedExtensions: readonly string[] | undefined,
  categoryId: FormUploadFileCategoryId,
  checked: boolean,
): string[] | undefined {
  const category = formUploadFileCategories.find((cat) => cat.id === categoryId);
  if (!category) return normalizeAllowedExtensions(allowedExtensions);
  const current = new Set(normalizeAllowedExtensions(allowedExtensions));
  if (checked) {
    for (const ext of category.extensions) current.add(ext);
  } else {
    for (const ext of category.extensions) current.delete(ext);
  }
  const next = [...current];
  return next.length ? next : undefined;
}

export function acceptAttributeForExtensions(allowedExtensions?: readonly string[]): string | undefined {
  const normalized = normalizeAllowedExtensions(allowedExtensions);
  return normalized.length ? normalized.map((ext) => `.${ext}`).join(",") : undefined;
}

function validFormat(format: FormFormat | undefined, lists: boolean) {
  if (format === undefined) return true;
  return (
    Array.isArray(format) &&
    format.every(
      (line) =>
        (line?.list === undefined || (lists && (line.list === "ul" || line.list === "ol"))) &&
        Array.isArray(line?.runs) &&
        line.runs.every(
          (run, index, runs) =>
            Number.isSafeInteger(run?.end) &&
            run.end > (runs[index - 1]?.end ?? 0) &&
            [run.bold, run.italic, run.underline].every((v) => v === undefined || typeof v === "boolean") &&
            (run.link === undefined || isSafeHttpUrl(run.link)),
        ),
    )
  );
}

export function validateFormStructure(
  form: {
    sections: readonly FormSection[];
    questions: readonly FormQuestion[];
    theme?: FormTheme;
  },
  messages?: { invalidImage: string; invalidFormat: string; invalidFiles: string; invalidStyle: string },
): ValidationIssue[] {
  const issues = validateEngine(form);
  if (issues.length) return issues;
  const checkImage = (image: FormImage) => {
    if (
      !(image?.data ? validImageData(image.data) && !image.url : isSafeHttpUrl(image?.url)) ||
      (image.alt !== undefined && typeof image.alt !== "string")
    ) {
      issues.push({ field: "image", message: messages?.invalidImage ?? "Invalid form image." });
    }
  };
  const checkCopy = (copy: NonNullable<FormTheme["header"]>) => {
    if (!validFormat(copy.titleFormat, false) || !validFormat(copy.descriptionFormat, true)) {
      issues.push({ field: "format", message: messages?.invalidFormat ?? "Invalid form text formatting or link." });
    }
    if (
      copy.attachments !== undefined &&
      (!Array.isArray(copy.attachments) ||
        !copy.attachments.every(
          (file) => typeof file?.id === "string" && file.id && typeof file.name === "string" && file.name,
        ))
    ) {
      issues.push({ field: "attachments", message: messages?.invalidFiles ?? "Expected Drive file IDs and names." });
    }
  };
  const artwork = form.theme?.headerArtwork;
  if (artwork != null && !templateById(artwork)) {
    issues.push({ field: "theme.headerArtwork", message: messages?.invalidImage ?? "Unknown form artwork." });
  }
  const image = form.theme?.headerImageData;
  if (image != null && !validImageData(image)) {
    issues.push({ field: "theme.headerImageData", message: messages?.invalidImage ?? "Invalid header image." });
  }
  const position = form.theme?.headerPosition;
  if (
    position != null &&
    ![position.x, position.y].every((value) => Number.isInteger(value) && value >= 0 && value <= 100)
  ) {
    issues.push({ field: "theme.headerPosition", message: messages?.invalidImage ?? "Invalid header image position." });
  }
  if (form.theme?.header) checkCopy(form.theme.header);
  for (const style of Object.values(form.theme?.typography ?? {})) {
    if (
      !style ||
      (style.size !== undefined && !textSizes.some((size) => size === style.size)) ||
      (style.font !== undefined && !["default", "formal", "playful"].includes(style.font))
    ) {
      issues.push({ field: "theme", message: messages?.invalidStyle ?? "Invalid form text style." });
    }
  }
  for (const section of form.sections) {
    checkCopy(section);
    for (const block of section.layoutBlocks ?? []) {
      checkCopy(block);
      if (block.data !== undefined) checkImage(block);
    }
  }
  for (const question of form.questions) {
    checkCopy(question);
    if (question.image !== undefined) checkImage(question.image);
    for (const option of question.options ?? []) {
      if (option.image !== undefined) checkImage(option.image);
    }
  }
  return issues;
}
