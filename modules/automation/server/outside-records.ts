import { isValidGithubRepository, normalizeCodePath } from "@open-workspace/core/outside-connections";
import { externalRecordLocator } from "@open-workspace/core/resource";
import type { ExternalRecordReference } from "@open-workspace/core/resource";
import { CONTEXT_MAX_RESOURCES } from "@open-workspace/core/surface";

function object(value: unknown): Record<string, unknown> | undefined {
  return value && typeof value === "object" && !Array.isArray(value) ? (value as Record<string, unknown>) : undefined;
}

function label(value: unknown) {
  return typeof value === "string" ? value.trim().slice(0, 300) || undefined : undefined;
}

interface GitHubCall {
  name: string;
  args: Record<string, unknown>;
}

function githubFile(repository: unknown, path: unknown, revision: string) {
  if (typeof repository !== "string" || !isValidGithubRepository(repository)) return;
  if (typeof path !== "string" || normalizeCodePath(path) !== path || /\p{Surrogate}/u.test(path)) return;
  const encoded = path.split("/").map(encodeURIComponent).join("/");
  return { href: "https://github.com/" + repository.trim() + "/blob/" + revision + "/" + encoded, label: path };
}

/** GitHub's compact issue and code search results omit the browser URL. */
function githubRecord(call: GitHubCall, row: Record<string, unknown>, resource: boolean) {
  if (resource) {
    if (typeof row.uri !== "string") return;
    const file = /^repo:\/\/([^/]+\/[^/]+)\/sha\/([0-9a-f]{40})\/contents\/([^?#]+)$/.exec(row.uri);
    if (!file) return;
    try {
      return githubFile(file[1], decodeURIComponent(file[3]), file[2]);
    } catch {
      return;
    }
  }
  const href = row.html_url ?? row.profile_url;
  if (typeof href === "string" && href.startsWith("https://github.com/")) {
    return { href, label: row.login ?? object(row.commit)?.message };
  }
  if (call.name === "search_code") return githubFile(row.repository, row.path, "HEAD");
  if (
    call.name === "list_issues" &&
    typeof row.number === "number" &&
    Number.isSafeInteger(row.number) &&
    row.number > 0
  ) {
    const { owner, repo } = call.args;
    if (typeof owner !== "string" || typeof repo !== "string") return;
    const repository = owner + "/" + repo;
    if (isValidGithubRepository(repository)) {
      return { href: "https://github.com/" + repository.trim() + "/issues/" + row.number };
    }
  }
}

/** Tool results can carry MCP resource links or ordinary records such as a CRM search result. */
export function outsideRecords(
  data: unknown,
  content: readonly unknown[] = [],
  github?: GitHubCall,
): ExternalRecordReference[] {
  const records = new Map<string, ExternalRecordReference>();
  function add(row: Record<string, unknown>, mcpResource: boolean) {
    if (records.size >= CONTEXT_MAX_RESOURCES) return;
    const source = github && githubRecord(github, row, mcpResource);
    const href = externalRecordLocator(
      source?.href ?? (mcpResource ? row.uri : (row.recordUrl ?? row.webUrl ?? row.url)),
      true,
    );
    const recordId = externalRecordLocator(mcpResource ? row.uri : (row.id ?? row.Id ?? row.objectId));
    if (!recordId && !href) return;
    const fields = object(row.properties);
    const name =
      label(row.title) ??
      label(row.name) ??
      label(row.Name) ??
      label(source?.label) ??
      label(fields?.dealname) ??
      label(fields?.name) ??
      label(recordId) ??
      label(href);
    if (!name) return;
    const record = { label: name, ...(recordId && { recordId }), ...(href && { href }) };
    records.set(JSON.stringify([recordId, href]), record);
  }
  for (const item of content) {
    const block = object(item);
    if (block?.type === "resource_link") add(block, true);
    if (block?.type === "resource") {
      const resource = object(block.resource);
      if (resource) add(resource, true);
    }
  }
  const outer = object(data);
  const envelope = object(outer?.data) ?? outer;
  const named = envelope?.records ?? envelope?.results ?? envelope?.items ?? (github && envelope?.issues);
  const collections = Object.values(envelope ?? {}).filter(Array.isArray);
  const page = Array.isArray(data)
    ? data
    : Array.isArray(outer?.data)
      ? outer.data
      : (named ?? (collections.length === 1 && !(github && envelope?.html_url) ? collections[0] : undefined));
  const rows = Array.isArray(page) ? page : [envelope];
  for (const item of rows) {
    if (records.size >= CONTEXT_MAX_RESOURCES) break;
    const row = object(item);
    if (row) add(row, false);
  }
  return [...records.values()];
}
