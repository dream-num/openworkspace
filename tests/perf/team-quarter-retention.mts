import { digest, scenario } from "./team-quarter-scenarios.mts";

// New work is fixed before looking at adoption, tool outcomes or ranking.
// These are fresh requests, not a request to rate the earlier suggestions.
const work = [
  [
    "Identify maintenance tickets still waiting for service and the project each belongs to.",
    "Which loaned vehicles have missed their due date? Check the return tasks.",
    "When can a mechanic receive another vehicle? Cross-check assigned actions and workshop messages.",
    "Which pickup slots are still available? Cross-check messages with the calendar.",
    "Which stranded customers still need a tow? Compare dispatch messages, projects and unresolved actions.",
    "Which support cases were handed to the next tier? Compare the chat with outstanding tasks.",
  ],
  [
    "Find the unresolved fault tickets and identify the project that owns each one.",
    "Track the remaining work after yesterday's service interruption using the current task lists.",
    "Which machines are due for a compliance check? Compare bookings, confirmations and action lists.",
    "Check appointments and confirmations to see when the incoming components can be received.",
    "Which disabled vehicles were reported overnight? Cross-check messages with projects and tasks.",
    "Summarize outstanding dispatch messages for the crew taking over from me.",
  ],
];
export function laterTask(month: number, key: string) {
  const index = Number(key.slice(1));
  return work[month - 1][index];
}

// Independent of the assistant's inferred intent. The task about
// appointments changes in the second campaign. Reading a directory
// never proves the contents of a message or an individual booking.
export function requiredContentReads(month: number, key: string): string[] {
  const chat = "chat.message.search";
  const calendar = "calendar.event.list";
  if (key === "s2") return [month === 1 ? chat : calendar];
  if (key === "s3") return month === 1 ? [chat, calendar] : [calendar];
  if (key === "s4" || key === "s5") return [chat];
  return [];
}

const unrelated = ["Calculate payroll deductions.", "Translate a letter from a supplier."];

export function followUp(user: number, month: number) {
  const prior = scenario(user, month);
  const current = scenario(user, 3);
  return [0, 1, 2].map((area) => {
    const draw = parseInt(digest(["return", month, user, area]).slice(0, 6), 16);
    const index = 2 * area + (draw % 2);
    const task = prior.tasks[index];
    const allowed = prior.department === current.department && task.family !== current.excluded;
    return { key: task.key, allowed, prompt: work[month - 1][index] };
  });
}

export function retentionBallot(user: number) {
  const choices: Record<string, string[]> = {};
  const records = [1, 2].map((month) => {
    const prior = scenario(user, month);
    const current = scenario(user, 3);
    const methods = prior.tasks
      .map((task) => ({ id: task.key, job: task.name, area: task.family, reads: task.tools }))
      .sort((a, b) => digest([user, month, a.id]).localeCompare(digest([user, month, b.id])));
    const requests = [...followUp(user, month).map((r) => r.prompt), unrelated[month - 1]].map((task, i) => {
      const id = "m" + month + "r" + i;
      choices[id] = ["NONE", ...methods.map((m) => m.id)];
      return { id, task };
    });
    return {
      requests,
      methods,
      scope: prior.scope,
      stillAssigned: prior.department === current.department,
      temporaryCoverage: current.excluded ?? "none",
      occupation: current.occupation,
    };
  });
  const prompt = [
    "For each new request choose one available read-only method by id or NONE to work manually. Return only the required JSON. Do not call tools.",
    "The two catalogs are independent. Use only the catalog for that request. Use NONE for an unrelated task, a former assignment, temporary coverage or an uncertain match.",
    JSON.stringify(records),
  ].join("\n");
  return { prompt, choices, hash: digest([user, prompt, choices]) };
}
