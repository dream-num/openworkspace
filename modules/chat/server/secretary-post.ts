import { matchesPostText, postText } from "@open-workspace/chat-contracts";
import type { ChatPost } from "@open-workspace/chat-contracts";
import { MAX_MESSAGE_LINKS } from "./resource-cards.ts";

export const postInstruction =
  'Draft a rich message card. Return only JSON shaped like {"title":"...","lead":"...","points":[{"label":"...","detail":"..."}],"resources":[0,1]}. ' +
  "Write a title (up to 60 characters), a one-sentence lead, and 1-6 points with a short label (up to 32) and a single concise detail. " +
  "Extract only stated facts. Do not add conditions, incentives or assumptions. Avoid repeating points in the lead. " +
  "Match the requested points in order. Keep exact dates, times, deadlines and locations from the source. Use plain text without HTML, Markdown, URLs or line breaks. " +
  "In resources, return only the integer index of each relevant supplied resource, in the requested order. Use [] if none apply.";

export function wantsPost(prompt: string) {
  return /(?:图文(?:消息|卡片|邀请|通知|公告|简报)|(?:邀请|通知|公告|简报|活动|周报|富文本)卡片)|\b(?:rich|announcement|invitation|event|summary|newsletter)\s+(?:message\s+)?card\b/iu.test(
    prompt,
  );
}

function line(value: unknown, limit: number) {
  if (typeof value !== "string") return;
  const text = value.trim();
  if (!text || text.length > limit || /(?:[^\x20-\x7e\u0080-\u{10ffff}]|[<>])|\w+:\/\/|www\.|#\//iu.test(text)) return;
  return text;
}

export function parsePost(text: string, resources: readonly string[]) {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    return;
  }
  return preparePost(value, resources);
}

// Only the workspace can supply URLs. The model cannot set a destination, image source, permission or action.
export function preparePost(value: unknown, resources: readonly string[]) {
  if (!value || typeof value !== "object") return;
  const fields = value as Record<string, unknown>;
  const title = line(fields.title, 60);
  const lead = line(fields.lead, 400);
  if (!title || !lead || !Array.isArray(fields.points) || !fields.points.length || fields.points.length > 6) return;
  const points: ChatPost["points"] = [];
  for (const item of fields.points) {
    const label = line(item?.label, 32);
    const detail = line(item?.detail, 240);
    if (!label || !detail) return;
    points.push({ label, detail });
  }
  const indexes = fields.resources ?? [];
  if (!Array.isArray(indexes) || indexes.length > MAX_MESSAGE_LINKS) return;
  const links: string[] = [];
  for (const index of indexes) {
    if (!Number.isSafeInteger(index) || index < 0 || index >= resources.length) return;
    const link = resources[index];
    if (!links.includes(link)) links.push(link);
  }
  const post: ChatPost = { version: 1, title, lead, points };
  return { post, text: [postText(post), ...links].join("\n") };
}

// Never let presentation metadata hide a different body or a URL that has no corresponding card.
export function publishedPost(value: ChatPost, text: string, links: readonly { url: string }[] = []) {
  if (value.version !== 1) return;
  const prepared = preparePost(value, []);
  if (prepared && matchesPostText(prepared.post, text, links)) return prepared.post;
}
