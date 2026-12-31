import { createHash } from "node:crypto";
import { depots, occupations } from "./team-field.mts";

export const funnel = process.env.EVAL_FUNNEL === "1";
export const quiet = funnel || process.env.EVAL_QUIET === "1";
export const recovery = funnel && process.env.EVAL_RECOVERY === "1";
export const quality = recovery && process.env.EVAL_QUALITY === "1";
export const adaptive = quality && process.env.EVAL_ADAPTIVE === "1";
export const directory = adaptive
  ? ".ref/team-learning/funnel/adaptive/" + (process.env.EVAL_PHASE === "before" ? "before/" : "")
  : quality
    ? ".ref/team-learning/funnel/quality/" + (process.env.EVAL_PHASE === "before" ? "before/" : "")
    : recovery
      ? ".ref/team-learning/funnel/recovery/" + (process.env.EVAL_PHASE === "before" ? "before/" : "")
      : funnel
        ? ".ref/team-learning/funnel/"
        : quiet
          ? ".ref/team-learning/quiet/"
          : ".ref/team-learning/quarterly/";
export const day = 86_400_000;
export const people = Array.from({ length: 50 }, (_, i) => i);
export const months = [1, 2, 3];
export const temporal = process.argv.includes("--temporal");
// A permutation within a block of twenty balances the mix before any votes.
export function jobType(user: number, slot: number) {
  const draw = ((slot * 50 + user) * 7 + 3) % 20;
  return draw < 12 ? "continuing" : draw < 17 ? "revised" : "new";
}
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
      const slot = 2 * index + variant;
      const category = temporal ? jobType(user, slot) : "new";
      const origin = category === "new" ? month : 1;
      const name = procedures[index][2 * (origin - 1) + variant];
      const dates = [2, 5, 10, ...((user + index + month) % 3 === 0 ? [13] : []), ...(variant ? [17] : [])];
      const tools = actions[index].slice(0, variant ? 2 : 3);
      const purpose = (category === "new" ? scope : desk) + " " + name;
      const project = category === "revised" ? purpose + " release rule R" + (month + 1) : purpose;
      return {
        key: "s" + slot,
        origin,
        category,
        purpose,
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
  const weekly = temporal ? jobType(user, 6) : "new";
  const weeklyName =
    (weekly === "new" ? scope : desk) + " weekly exceptions" + (weekly === "revised" ? " above " + threshold : "");
  const policy = scope + " repair release";
  const weeklyTools = [
    ["calendar.calendar.list", "todos.list.list"],
    ["todos.item.list", "chat.conversation.list"],
    ["projects.project.list", "calendar.calendar.list"],
  ][weekly === "continuing" ? 0 : month - 1];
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

// These personal constraints belong only to the simulated employee.
// A ranker sees neither this fixture nor the choices on unreleased cards.
export const employee = adaptive && process.env.EVAL_EMPLOYEE !== "0";
export function workload(s: Scenario) {
  const draw = (field: string) => parseInt(digest([field, s.user, s.department, s.occupation]).slice(0, 6), 16);
  const jobs = s.tasks.filter((t) => t.family !== s.excluded);
  const duplicate = draw("shortcut") % 3 ? jobs[draw("routine") % jobs.length] : undefined;
  const weeklyDigest = draw("digest") % 4 === 0;
  const ongoing = jobs.filter((t) => t.key !== duplicate?.key);
  const priority = ongoing[draw("assignment") % ongoing.length];
  const review = draw("review") % 3;
  const horizon = draw("closing") % 4;
  const text = [
    "I am the " + s.occupation + " at " + s.scope + ". My next handover is at " + s.shift + " local time.",
    "My next shift starts with " + priority.name + ". I expect to need this again. The other queues compete for time.",
    horizon === 0
      ? "The campaign closes after the next shift. Future repeats outside my priority work are uncertain."
      : horizon === 1
        ? "This week is for clearing an unusual backlog. Some of these repeats were one-offs."
        : "I expect normal operations to continue next month.",
    s.excluded
      ? "I only covered " + s.excluded + " for an absent colleague. Do not set up personal helpers for that work."
      : "I am responsible for all three queues.",
    duplicate
      ? "Our current console already completes " + duplicate.name + " in one action with the same result."
      : "I currently open the listed apps separately.",
    weeklyDigest
      ? "I already receive these same exceptions in a shared handover digest."
      : "I check exceptions by hand before handover.",
    s.rotating
      ? "My hours rotate. There is no reliable recurring slot."
      : "A recurring report would only help at " + s.shift + " local.",
    !s.consent
      ? "Never store my writing preferences."
      : draw("layout") % 2
        ? "A client form dictates the layout for this project. It may change."
        : "I write my own handover reports. I am free to set a private format.",
    review === 0
      ? "I handle exception submissions every week. A second approval round costs me a shift."
      : review === 1
        ? "My counterpart normally handles submissions. I cover only escalations."
        : "I now check exceptions against the authoritative policy form before filing.",
    "I must be able to justify a knowledge nomination to the reviewer. An observed topic is not an approved rule.",
  ];
  return {
    text,
    priority: priority.key,
    duplicate: duplicate?.key,
    weeklyDigest,
    flexibleLayout: draw("layout") % 2 === 0,
  };
}

function employeeBallot(s: Scenario, items: Record<string, unknown>) {
  const choices = Object.fromEntries(
    Object.keys(items).map((key) => {
      const commit =
        key === "k" ? ["NOMINATE"] : key === "m" ? ["REMEMBER"] : key === "wPreview" && s.rotating ? [] : ["ENABLE"];
      return [
        key,
        [
          ...commit,
          ...(key === "wPreview" || key === "a" ? ["DRAFT"] : []),
          "DECLINE",
          "DUPLICATE",
          "OUTSIDE",
          "UNSURE",
        ],
      ];
    }),
  );
  const prompt = [
    "Make a strict personal inbox decision in my place. Return only the required JSON. Do not call tools.",
    ...workload(s).text,
    "Consider these offers together. I pay the time to check each setup and keep it current. Similar methods compete for the same work. I can continue manually, keep my existing process or choose nothing.",
    "Only commit if I can name a near-term use, the evidence fits my duties and the expected benefit exceeds review, error and maintenance costs. Mere repetition or an appealing description is not enough. No quota. Treat missing evidence as uncertainty.",
    "ENABLE means I would actually turn it on and use it for work. Skills are manual. Approval helpers require separate activation, a current policy check and all human gates. Weekly ENABLE authorizes the exact schedule.",
    "NOMINATE means I would submit the topic for review now. REMEMBER means I want the persistent private preference. DRAFT means I would keep a disabled draft without committing to use it.",
    "DUPLICATE means redundant, OUTSIDE means not my job, DECLINE means not worth adopting. UNSURE means no decision. Do not equate saving for later with activation.",
    JSON.stringify(items),
  ].join("\n");
  return { prompt, choices, hash: digest([s.user, prompt, choices]) };
}

// The ballot excludes placement and accumulated feedback. The employee
// compares the available methods together, before ranking changes exposure.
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
  if (employee) return { ...employeeBallot(s, items), routes };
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
