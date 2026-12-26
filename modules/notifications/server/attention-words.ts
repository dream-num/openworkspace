import type { AttentionWords, NotificationAttentionInput } from "@open-workspace/core/attention";
import type { NotificationText } from "@open-workspace/core/notification";

/** The attention of a notice with every message in it written by `write`. Text the sender gave stays as it is. */
export function wordAttention(input: NotificationAttentionInput, write: (text: NotificationText) => string): NotificationAttentionInput<string> {
  const words = (value: AttentionWords) => typeof value === "string" ? value : write(value);
  const { levelReason, account, actions, facts, effect, secondLevelLinks, ...rest } = input;
  return {
    ...rest,
    ...(levelReason !== undefined && { levelReason: words(levelReason) }),
    ...(account !== undefined && { account: words(account) }),
    ...(actions && { actions: actions.map((action) => ({ ...action, label: words(action.label) })) }),
    ...(facts && { facts: { ...facts, summaryLines: facts.summaryLines.map(words) } }),
    ...(effect && { effect: { ...effect, summary: effect.summary === undefined ? undefined : words(effect.summary) } }),
    ...(secondLevelLinks && { secondLevelLinks: secondLevelLinks.map((link) => ({ ...link, label: words(link.label) })) }),
  };
}

/** The messages a notice's attention names, to load and check them before it is written for anyone. */
export function attentionMessages(input: NotificationAttentionInput | undefined): NotificationText[] {
  const found: NotificationText[] = [];
  if (input) wordAttention(input, (text) => { found.push(text); return ""; });
  return found;
}
