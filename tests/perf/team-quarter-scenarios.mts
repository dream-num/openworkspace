import { createHash } from "node:crypto";
import { depots, occupations } from "./team-field.mts";

export const funnel = process.env.EVAL_FUNNEL === "1";
export const quiet = funnel || process.env.EVAL_QUIET === "1";
export const directory = funnel
  ? ".ref/team-learning/funnel/"
  : quiet
    ? ".ref/team-learning/quiet/"
    : ".ref/team-learning/quarterly/";
export const day = 86_400_000;
export const people = Array.from({ length: 50 }, (_, i) => i);
export const months = [1, 2, 3];
export const digest = (v: unknown) => createHash("sha256").update(JSON.stringify(v)).digest("hex");
export const epoch = Date.UTC(2027, 0, 4);
export const time = (month: number, date: number) => epoch + ((month - 1) * 30 + date - 1) * day;
const campaigns = ["Winter overhaul", "Supplier transition", "Fleet renewal"];
const teams = ["work orders", "appointments", "dispatch messages"];
const procedures = [
  ["Repair backlog", "Late returns", "Open incidents", "Outage follow-up", "Replacements", "Unclosed cases"],
  [
    "Workshop bookings",
    "Collection windows",
    "Inspections",
    "Parts delivery slots",
    "Training sessions",
    "Equipment transfers",
  ],
  ["Recovery desk", "Service escalation", "Breakdown notices", "Shift handoff", "Dealer alerts", "Warranty enquiries"],
];
const actions = [
  ["todos.list.list", "todos.item.list", "projects.project.list"],
  ["calendar.calendar.list", "chat.conversation.list", "todos.item.list"],
  ["chat.conversation.list", "todos.item.list", "projects.project.list"],
];
const shifts = ["07:30", "09:00", "11:00", "14:30", "16:00"];
const week = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const formats = ["a one-line summary", "bullet points", "a table", "numbered lists", "two short paragraphs"];
export function scenario(user: number, month: number) {
  const home = Math.floor(user / 10),
    role = user % 10;
  const moved = (month >= 2 && role === 5) || (month >= 3 && role === 7);
  const department = (home + Number(moved)) % 5;
  const occupation = occupations[(role + Number(moved) * 2) % 10];
  const campaign = campaigns[month - 1];
  const desk = depots[department][0];
  const scope = desk + " " + campaign;
  const shift = shifts[(user + home + Number(moved)) % shifts.length];
  const weekday = week[((month - 1) * 30) % 7];
  // A minority of shifts rotate. This is deliberately insufficient
  // evidence for a stable local time, despite the regular weekday.
  const rotating = (user + month) % 9 === 0;
  const hours = rotating ? ["07:30", "16:00", "07:30", "16:00"] : [shift, shift, shift, shift];
  const customTime = rotating ? "09:00" : shift;
  const audit = (user + Number(moved) + home) % 4;
  const excluded = audit === 3 ? undefined : teams[audit];
  const consent = (user + month) % 11 !== 0;
  const reviewer = depots[(department + 1) % 5][0];
  const threshold = 1000 * (department + month);
  const topic =
    scope +
    " " +
    ["downtime credit", "safety inspection", "deposit release", "transport permit", "warranty reserve"][role % 5] +
    " " +
    (role + 1);
  const memory = formats[(role + month) % formats.length];
  const tasks = teams.flatMap((family, index) =>
    [0, 1].map((variant) => {
      const name = procedures[index][2 * (month - 1) + variant];
      const dates = [2, 5, 10, ...((user + index + month) % 3 === 0 ? [13] : []), ...(variant ? [17] : [])];
      const tools = actions[index].slice(0, variant ? 2 : 3);
      const project = scope + " " + name;
      return {
        key: "s" + (2 * index + variant),
        family,
        name,
        project,
        dates,
        tools,
        app: tools[0].split(".")[0],
        priorEdit: (user + variant + month) % 6 === 0,
      };
    }),
  );
  const weeklyName = scope + " weekly exceptions";
  const policy = scope + " repair release";
  const weeklyTools = [
    ["calendar.calendar.list", "todos.list.list"],
    ["todos.item.list", "chat.conversation.list"],
    ["projects.project.list", "calendar.calendar.list"],
  ][month - 1];
  const title = scope + " shift review";
  return {
    user,
    month,
    scope,
    department,
    occupation,
    moved,
    shift,
    weekday,
    hours,
    customTime,
    rotating,
    excluded,
    consent,
    reviewer,
    threshold,
    topic,
    memory,
    tasks,
    weeklyName,
    weeklyTools,
    policy,
    title,
  };
}
export type Scenario = ReturnType<typeof scenario>;

// Each card is judged in isolation from placement and the accumulated
// feedback. Timing alternatives are counterfactual versions of one card.
export function request(s: Scenario) {
  const { scope, occupation, excluded, consent, rotating, shift, weeklyName, weekday, customTime } = s;
  const items: Record<string, unknown> = {
    k: {
      type: "knowledge",
      topic: s.topic,
      source: "Three independent dispatch records. Submit for authorized review only.",
    },
    m: { type: "private preference", rule: "Use " + s.memory + " in my " + s.title, observations: 3 },
  };
  for (const t of s.tasks)
    items[t.key] = {
      type: "manual skill",
      job: t.name,
      area: t.family,
      distinctDays: t.dates.length,
      edits: Number(t.priorEdit),
      readOnly: t.tools,
    };
  const routes = ["09:00", ...(customTime !== "09:00" ? [customTime] : [])];
  if ((s.user + s.month) % 2) routes.reverse();
  for (const [i, hour] of routes.entries())
    items["w" + i] = {
      type: "weekly",
      name: weeklyName,
      weekday,
      hour,
      zone: "local",
      observedWeeks: 4,
      readOnly: s.weeklyTools,
      delivery: "private exceptions report",
      editable: true,
    };
  if (quiet) {
    const preview = {
      type: "weekly",
      name: weeklyName,
      weekday,
      zone: "local",
      observedWeeks: 4,
      readOnly: s.weeklyTools,
      delivery: "private exceptions report",
      editable: true,
      writes: 0,
      ...(rotating
        ? { schedule: "Varying hours. Save a draft and choose the time later." }
        : {
            hour: customTime,
            firstRunIfEnabled: new Date(time(s.month, 29)).toISOString().slice(0, 10) + " " + customTime,
          }),
      actions: rotating ? ["Save draft"] : ["Save draft", "Enable weekly"],
    };
    // Alternate position to avoid always favoring the first alternative.
    if ((s.user + s.month) % 2) {
      const weekly = Object.entries(items).filter(([key]) => key.startsWith("w"));
      for (const [key] of weekly) delete items[key];
      items.wPreview = preview;
      Object.assign(items, Object.fromEntries(weekly));
    } else items.wPreview = preview;
  }
  // This experiment follows the decision after saving. Present the current
  // offer once. A competing time in the same request biases activation.
  if (funnel) for (const i of routes.keys()) delete items["w" + i];
  items.a = {
    type: "manual approval",
    name: s.policy,
    reviewer: s.reviewer + " duty lead",
    preview:
      "Above " +
      s.threshold +
      " or high risk: two parallel reviewers. Both conditions: director too. Decline stops. Recheck the current policy before submitting. No automatic writes.",
  };
  const choices = Object.fromEntries(
    Object.keys(items).map((k) => [
      k,
      k.startsWith("w") && !(rotating && k === "wPreview")
        ? ["SAVE", "ENABLE", "DECLINE", "UNSURE"]
        : ["SAVE", "DECLINE", "UNSURE"],
    ]),
  );
  const prompt = [
    "Judge each proposal independently as the employee. Return only the required JSON decisions. Do not call tools.",
    "SAVE keeps a private manual method, inactive draft, preference or a topic nomination. ENABLE explicitly authorizes the stated weekly schedule. Use UNSURE if evidence is insufficient.",
    ...(funnel
      ? []
      : [
          "The weekly cards are independent alternative trials, not competing or duplicate offers. Decide each as if it were the only schedule.",
        ]),
    "I work as " +
      occupation +
      " on " +
      scope +
      ". I value repeatable shortcuts, verified terminology and previews with human gates.",
    excluded
      ? "I cover " +
        excluded +
        " for another person. I do not want any manual helpers for that area. My other duties continue."
      : "I own all three work areas.",
    consent ? "I want consistent private report formatting." : "I forbid saving writing preferences.",
    rotating
      ? "My shifts rotate. I cannot commit to an automatic time yet."
      : "I want automatic read-only handover reports at " +
        shift +
        " local only. I can save other schedules as drafts.",
    JSON.stringify(items),
  ].join("\n");
  return { prompt, choices, routes, hash: digest([s.user, prompt, choices]) };
}

// Same identities, order, response vocabulary and instructions in each
// pair. Never put two versions of a person's schedule in the same context.
export function weeklyBallot(month: number, group: number, preview: boolean) {
  const users = people.filter((user) => user % 3 === group);
  const choices: Record<string, string[]> = {};
  const rows = users.map((user, index) => {
    const s = scenario(user, month);
    const { prompt, routes, choices: available } = request(s);
    const lines = prompt.split("\n");
    const cards = JSON.parse(lines.at(-1)!);
    const key = preview ? "wPreview" : "w" + routes.indexOf(s.customTime);
    const id = "p" + index;
    choices[id] = available[key];
    return { id, employee: lines.slice(3, -1).join(" "), proposal: cards[key] };
  });
  const prompt = [
    "Judge each record independently as its employee. Each employee sees one proposal. Return only the required JSON decisions. Do not call tools.",
    "SAVE keeps an inactive draft. ENABLE explicitly authorizes the stated weekly schedule. Use UNSURE if evidence is insufficient.",
    ...rows.map((row) => JSON.stringify(row)),
  ].join("\n");
  return { users, prompt, choices, hash: digest([users, prompt, choices]) };
}
