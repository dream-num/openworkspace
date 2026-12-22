/** A message's optional presentation. Its readable text remains the provider and search fallback. */
export interface ChatPost {
  version: 1;
  title: string;
  lead: string;
  points: { label: string; detail: string }[];
}

export function postText(post: ChatPost): string {
  return [post.title, post.lead, ...post.points.map(point => "- " + point.label + " · " + point.detail)].join("\n");
}
