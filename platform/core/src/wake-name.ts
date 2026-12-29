/*
 * Wake-name matching (MA3; docs/design/agent-host.md, section 4 and 14): checks whether an utterance addresses an
 * agent by name at the start of a clause and extracts the task that follows it. Shared by
 * Meet's own-microphone listener on the page and Copilot's live call loop on the server.
 */

const LATIN_END = /\p{Script=Latin}$/u;
const HAN = /^\p{Script=Han}/u;
/** Of somebody: 's, says, is, is in, and, too, already, did not. */
const ABOUT = /^[\u7684\u8bf4\u8aaa\u662f\u5728\u548c\u8ddf\u4e0e\u8207\u4e5f\u5df2\u6ca1\u6c92]/u;
/** What a Chinese request begins with: please, help, make, for, let, you, me, now, start, stop, show, note, who, what. */
const REQUEST = new RegExp(
  "^(?:" +
    [
      "\u8bf7",
      "\u8acb",
      "\u5e2e",
      "\u5e6b",
      "\u628a",
      "\u7ed9",
      "\u7d66",
      "\u5c06",
      "\u5c07",
      "\u8ba9",
      "\u8b93",
      "\u4f60",
      "\u6211",
      "\u73b0\u5728",
      "\u73fe\u5728",
      "\u5f00\u59cb",
      "\u958b\u59cb",
      "\u505c\u6b62",
      "\u6682\u505c",
      "\u66ab\u505c",
      "\u7ee7\u7eed",
      "\u7e7c\u7e8c",
      "\u7ed3\u675f",
      "\u7d50\u675f",
      "\u6253\u5f00",
      "\u6253\u958b",
      "\u5173\u95ed",
      "\u95dc\u9589",
      "\u5c55\u793a",
      "\u8bb0",
      "\u8a18",
      "\u603b\u7ed3",
      "\u7e3d\u7d50",
      "\u770b\u770b",
      "\u67e5",
      "\u7ffb\u8bd1",
      "\u7ffb\u8b6f",
      "\u8c01",
      "\u8ab0",
      "\u4ec0\u4e48",
      "\u4ec0\u9ebc",
      "\u4e3a\u4ec0\u4e48",
      "\u70ba\u4ec0\u9ebc",
      "\u600e\u4e48",
      "\u600e\u9ebc",
      "\u54ea",
    ].join("|") +
    ")",
  "u",
);

/** A direct address can start a new clause in a final utterance. */
export function addressedTask(name: string, utterance: string): string | undefined {
  const words = utterance.trim().normalize("NFC");
  const literalName = name
    .trim()
    .normalize("NFC")
    .replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  if (!literalName) return undefined;
  const clause = "(?:^|[,;.!?\\u060c\\u061b\\u061f\\u3001\\u3002\\uff0c\\uff01\\uff1f\\uff1b]\\s*)";
  const address = new RegExp(clause + "(?:(?:hey|hi|okay|ok)[\\s,]+)?" + literalName, "iu").exec(words);
  if (!address) return undefined;
  const rest = words.slice(address.index + address[0].length);
  if (!rest) return "";
  const separator = /^[\s,:;.!?\u060c\u061b\u061f\u3001\u3002\uff0c\uff01\uff1f\uff1a\uff1b]+/u.exec(rest);
  if (separator) return rest.slice(separator[0].length).trim();
  // Chinese recognizers join the name to what follows it without a space or a comma. After a name in Latin letters
  // the script ends it, and what is left out is only what is said about somebody. After a name in the same script a
  // request begins with one of the words requests begin with: a longer word may begin with the name.
  const joined = LATIN_END.test(literalName) ? HAN.test(rest) && !ABOUT.test(rest) : REQUEST.test(rest);
  return joined ? rest : undefined;
}

/** What the agent that hosts a call is called by its work, in Chinese and English. A call has one host agent. */
const hostNames = ["\u79d8\u4e66", "\u79d8\u66f8", "\u52a9\u624b", "secretary", "assistant"];

/** The one of them a recognizer is told to expect: the others are ordinary words it knows, or are written like it. */
export const heardHostName = hostNames[0];

/** What the agent that hosts a call is called by: its own name, and its work. */
export const callNames = (name: string): string[] => [name, ...hostNames];

/**
 * As `addressedTask`, for the agent that hosts a call. People who do not know its name, or whose recognizer
 * misses a foreign one, call it by its work.
 */
export function addressedHost(name: string, utterance: string): string | undefined {
  for (const each of callNames(name)) {
    const task = addressedTask(each, utterance);
    if (task !== undefined) return task;
  }
  return undefined;
}
