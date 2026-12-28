import type {
  AttentionAction,
  AttentionEffect,
  AttentionSecondLevelLink,
  AttentionWords,
  NotificationAttentionInput,
} from "@open-workspace/core/attention";
import type { NotificationText } from "@open-workspace/core/notification";
import type { PendingChangeComputedFacts } from "@open-workspace/core/pending-changes";

/** The attention of a notice with every message in it written by `write`. Text the sender gave stays as it is. */
export function wordAttention(
  input: NotificationAttentionInput,
  write: (text: NotificationText) => string,
): NotificationAttentionInput<string> {
  const words = (value: AttentionWords) => (typeof value === "string" ? value : write(value));
  const { levelReason, account, actions, facts, effect, secondLevelLinks, ...rest } = input;
  return {
    ...rest,
    ...(levelReason !== undefined && { levelReason: words(levelReason) }),
    ...(account !== undefined && { account: words(account) }),
    ...(actions && { actions: actions.map((action) => ({ ...action, label: words(action.label) })) }),
    ...(facts && { facts: { ...facts, summaryLines: facts.summaryLines.map(words) } }),
    ...(effect && { effect: { ...effect, summary: effect.summary === undefined ? undefined : words(effect.summary) } }),
    ...(secondLevelLinks && {
      secondLevelLinks: secondLevelLinks.map((link) => ({ ...link, label: words(link.label) })),
    }),
  };
}

/** The messages a notice's attention names, to load and check them before it is written for anyone. */
export function attentionMessages(input: NotificationAttentionInput | undefined): NotificationText[] {
  const found: NotificationText[] = [];
  if (input)
    wordAttention(input, (text) => {
      found.push(text);
      return "";
    });
  return found;
}

/** The messages an item's words were written from. What the sender gave as text is not among them. */
export interface KeptWords {
  account?: NotificationText;
  effect?: NotificationText;
  /** By the place of the line in the summary. */
  lines?: Record<number, NotificationText>;
  /** By the action's id. */
  actions?: Record<string, NotificationText>;
  /** By the link's address. */
  links?: Record<string, NotificationText>;
}

const messages = <Key extends string | number>(entries: [Key, AttentionWords][]) => {
  const found = entries.filter((entry): entry is [Key, NotificationText] => typeof entry[1] === "object");
  return found.length ? (Object.fromEntries(found) as Record<Key, NotificationText>) : undefined;
};

/** What to keep of a notice so that its item can be written again in another language, and nothing where it has no message. */
export function wordsToKeep(input: NotificationAttentionInput | undefined): KeptWords | undefined {
  if (!input) return undefined;
  const lines = messages((input.facts?.summaryLines ?? []).map((line, index) => [index, line]));
  const actions = messages((input.actions ?? []).map(({ id, label }) => [id, label]));
  const links = messages((input.secondLevelLinks ?? []).map(({ href, label }) => [href, label]));
  const kept: KeptWords = {
    ...(typeof input.account === "object" && { account: input.account }),
    ...(typeof input.effect?.summary === "object" && { effect: input.effect.summary }),
    ...(lines && { lines }),
    ...(actions && { actions }),
    ...(links && { links }),
  };
  return Object.keys(kept).length ? kept : undefined;
}

/** The words of an item for somebody else: the messages they were written from where they are kept, and the text elsewhere. */
export function wordsForAnother(
  item: {
    account?: string;
    actions: AttentionAction[];
    facts?: PendingChangeComputedFacts;
    effect?: AttentionEffect;
    links: AttentionSecondLevelLink[];
  },
  kept: KeptWords | undefined,
): Pick<NotificationAttentionInput, "account" | "actions" | "facts" | "effect" | "secondLevelLinks"> {
  const account = kept?.account ?? item.account;
  return {
    ...(account && { account }),
    actions: item.actions.map((action) => ({ ...action, label: kept?.actions?.[action.id] ?? action.label })),
    ...(item.facts && {
      facts: {
        ...item.facts,
        summaryLines: item.facts.summaryLines.map((line, index) => kept?.lines?.[index] ?? line),
      },
    }),
    ...(item.effect && { effect: { ...item.effect, summary: kept?.effect ?? item.effect.summary } }),
    secondLevelLinks: item.links.map((link) => ({ ...link, label: kept?.links?.[link.href] ?? link.label })),
  };
}
