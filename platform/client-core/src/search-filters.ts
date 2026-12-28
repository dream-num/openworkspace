import { emptyFileQuery, matchesFileQuery } from "@open-workspace/core/file-query";
import type { FileLocation } from "@open-workspace/core/file-query";
import { FILE_RESOURCE_TYPE, trashedIds } from "@open-workspace/core/files";
import type { KnowledgeSearchInput, PassageField } from "@open-workspace/core/knowledge";
import { addDays, createTimeService, epochMilliseconds } from "@open-workspace/intl/time";
import type { WorkspaceFile } from "./model";

export const datePresets = ["any", "today", "week", "month", "custom"] as const;
export type DatePreset = (typeof datePresets)[number];

export interface SearchFilters {
  type: string;
  field: PassageField | "";
  person: string;
  date: DatePreset;
  from: string;
  to: string;
  kind: string;
  location: FileLocation | "";
  owner: string;
  starred: boolean;
  titleOnly: boolean;
}

const fileDefaults = { kind: "", location: "", owner: "", starred: false, titleOnly: false } as const;
export const defaults: SearchFilters = {
  ...fileDefaults,
  type: "",
  field: "",
  person: "",
  date: "any",
  from: "",
  to: "",
};

export function changeFilters(current: SearchFilters, patch: Partial<SearchFilters>): SearchFilters {
  const next = { ...current, ...patch };
  // Moving away from Drive must also remove constraints that only its catalog can answer.
  if (patch.type !== undefined && patch.type !== FILE_RESOURCE_TYPE) Object.assign(next, fileDefaults);
  if (fileConstraints(next) || next.titleOnly) next.type = FILE_RESOURCE_TYPE;
  if (patch.date && patch.date !== "custom") next.from = next.to = "";
  if (patch.titleOnly || patch.kind === "folder") {
    next.person = "";
    next.field = "";
  }
  return next;
}

const clock = createTimeService();

export function searchRequest(query: string, filters: SearchFilters, zone: string, time = clock): KnowledgeSearchInput {
  const { type, field, person, date, from, to } = filters;
  const request: KnowledgeSearchInput = {
    query: query.trim(),
    ranking: "keyword",
    limit: 12,
    type: type || undefined,
    field: field || undefined,
    person: person.trim() || undefined,
  };
  if (date === "custom") {
    if (from) request.from = epochMilliseconds(time.dayBounds(from, zone).start);
    if (to) request.to = epochMilliseconds(time.dayBounds(to, zone).end);
  } else if (date !== "any") {
    const today = time.today(zone);
    const first = addDays(today, date === "today" ? 0 : date === "week" ? -6 : -29);
    request.from = epochMilliseconds(time.dayBounds(first, zone).start);
    request.to = epochMilliseconds(time.dayBounds(today, zone).end);
  }
  return request;
}

export const fileConstraints = (filters: SearchFilters) =>
  Boolean(filters.kind || filters.starred || filters.location || filters.owner);

// Both the title fallback and indexed content must agree with Drive about uploads, shared files and trash.
export function searchCatalog(files: WorkspaceFile[], filters: SearchFilters, zone: string) {
  const trash = trashedIds(files);
  const query = {
    ...emptyFileQuery(),
    type: filters.kind,
    location: filters.location || undefined,
    starred: filters.starred,
    owner: filters.owner === "-me" ? "me" : filters.owner,
    notOwner: filters.owner === "-me",
  };
  const catalog = new Map<string, WorkspaceFile>();
  const startOfDay = (day: string) => epochMilliseconds(clock.dayBounds(day, zone).start);
  for (const file of files) {
    if (matchesFileQuery(file, query, { trashed: trash.has(file.id), startOfDay })) catalog.set(file.id, file);
  }
  return catalog;
}
