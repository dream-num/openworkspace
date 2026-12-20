import type { PassageAnchor } from "@open-workspace/core/knowledge";

// The compatibility tests round-trip old bookmarks. Projects never fetches their targets.
export type DecisionAnchor = Extract<PassageAnchor, { kind: "decision" }>;

export interface DecisionAnchorTarget {
  decisionId: string;
  optionId?: string;
  version?: number;
  evidenceId?: string;
  revision?: string;
  passageId?: string;
  anchor: boolean;
}

function safeDecode(raw: string): string | undefined {
  try {
    const decoded = decodeURIComponent(raw).trim();
    return decoded || undefined;
  } catch {
    return undefined;
  }
}

export function decisionAnchorHref(
  anchor: DecisionAnchor,
  options?: { revision?: string; evidenceId?: string; passageId?: string },
): string {
  const params = new URLSearchParams();
  if (anchor.optionId) params.set("option", anchor.optionId);
  if (anchor.version !== undefined && Number.isInteger(anchor.version) && anchor.version >= 1) {
    params.set("version", String(anchor.version));
  }
  if (options?.revision?.trim()) params.set("revision", options.revision.trim());
  if (options?.evidenceId?.trim()) params.set("evidence", options.evidenceId.trim());
  if (options?.passageId?.trim()) params.set("passage", options.passageId.trim());
  params.set("anchor", "1");
  return `#/projects/${encodeURIComponent(anchor.decisionId)}?${params.toString()}`;
}

export function parseDecisionAnchorRoute(route: string): DecisionAnchorTarget | undefined {
  const normalized = route.replace(/^#/, "");
  const [rawPath, rawQuery = ""] = normalized.split("?", 2);
  const parts = rawPath.split("/").filter(Boolean);
  if (parts[0] !== "projects") return undefined;

  const params = new URLSearchParams(rawQuery);
  let decisionId: string | undefined;
  if (
    parts[1]
    && parts[1] !== "records"
    && parts[1] !== "p"
    && parts[1] !== "proposals"
    && parts[1] !== "new"
    && parts[1] !== "my-inferred"
    && parts[1] !== "precedents"
    && parts[1] !== "policies"
  ) {
    decisionId = safeDecode(parts[1]);
  } else {
    decisionId = params.get("decision")?.trim() || undefined;
  }
  if (!decisionId) return undefined;

  const optionId = params.get("option")?.trim() || undefined;
  const rawVer = params.get("version")?.trim();
  const parsedVer = rawVer ? Number(rawVer) : undefined;
  const version = parsedVer !== undefined && Number.isInteger(parsedVer) && parsedVer >= 1 ? parsedVer : undefined;
  const evidenceId = params.get("evidence")?.trim() || undefined;
  const revision = params.get("revision")?.trim() || undefined;
  const passageId = params.get("passage")?.trim() || undefined;
  const anchor =
    params.get("anchor") === "1"
    || Boolean(optionId)
    || version !== undefined
    || Boolean(evidenceId)
    || Boolean(passageId)
    || Boolean(params.get("decision"));

  return {
    decisionId,
    ...(optionId ? { optionId } : {}),
    ...(version !== undefined ? { version } : {}),
    ...(evidenceId ? { evidenceId } : {}),
    ...(revision ? { revision } : {}),
    ...(passageId ? { passageId } : {}),
    anchor,
  };
}
