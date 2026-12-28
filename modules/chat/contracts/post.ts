/** A message's optional presentation. Its readable text remains the provider and search fallback. */
export interface ChatPost {
  version: 1;
  title: string;
  lead: string;
  points: { label: string; detail: string }[];
}

export function postText(post: ChatPost): string {
  return [post.title, post.lead, ...post.points.map((point) => "- " + point.label + " · " + point.detail)].join("\n");
}

/** A card may replace the text only when it accounts for the entire message, including every link in order. */
export function matchesPostText(post: ChatPost, text: string, links: readonly { url?: string }[] = []) {
  return links.every((link) => !!link.url) && [postText(post), ...links.map((link) => link.url)].join("\n") === text;
}
