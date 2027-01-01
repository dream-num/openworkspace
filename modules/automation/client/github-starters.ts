import type { FlowDocument } from "@open-workspace/automation-contracts";
import { INCOMING_WEBHOOK_STARTER_KEY } from "@open-workspace/automation-contracts/incoming-webhooks";
import type { JsonSchema } from "@open-workspace/core/capability";
import templates from "./github-events.json" with { type: "json" };

// Shared with the desktop client. These are incoming webhook templates, not MCP subscriptions.
interface GithubStarter {
  id: string;
  label: "flows.webhook.githubIssue" | "flows.webhook.githubPull" | "flows.webhook.githubPush";
  schema: JsonSchema;
}
export const githubStarters = templates as GithubStarter[];

export function githubStarter(definition: FlowDocument) {
  const meta = definition.document.metadata?.[INCOMING_WEBHOOK_STARTER_KEY] as { preset?: string } | undefined;
  return githubStarters.find((entry) => entry.id === meta?.preset);
}

export function startWithGithub(definition: FlowDocument, entry: (typeof githubStarters)[number]): FlowDocument {
  const metadata = {
    ...definition.document.metadata,
    [INCOMING_WEBHOOK_STARTER_KEY]: { enabled: true, preset: entry.id },
  };
  const next = { ...definition, document: { ...definition.document, metadata } };
  delete next.schedule;
  next.input = { schema: { format: "json", document: entry.schema } };
  return next;
}
