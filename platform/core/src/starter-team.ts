import { memberPicture, memberPortraitIds } from "./member-portraits.ts";
import { getSimulatedCompany, SIMULATED_COMPANY } from "./simulated-company.ts";
import { starterTeams } from "./starter-team-catalog.ts";
import type { StarterPackDefinition, StarterPackId } from "./starter-packs.ts";

export function starterTeamSize(packId: StarterPackId) {
  if (packId === "blank") return 0;
  const team = starterTeams[packId];
  return (team.leads ?? SIMULATED_COMPANY.people).length + team.colleagues.length;
}

/** The preview and the installed team tell the same story, regardless of the interface language. */
export function starterTeamScenario(pack: StarterPackDefinition, locale?: string) {
  if (pack.id === "blank") throw new Error("Clean Slate has no sample team.");
  const team = starterTeams[pack.id];
  const lang = locale?.toLowerCase().startsWith("zh") ? "zh-CN" : "en";
  const say = (en: string, zh: string) => lang === "en" ? en : zh;
  const review = pack.review;
  const marker = say("Demo", "模拟");
  const leads = team.leads && review ? team.leads.map((name, i) => ({
    id: pack.id + "-" + name.en, name: name[lang], title: review.roles[i].title[lang],
    department: pack.departments.find(d => d.code === review.roles[i].department)?.name[lang],
  })) : getSimulatedCompany(lang).people.map(person => ({
    id: person.id, name: person.name, title: person.title,
    department: pack.departments.find(d => d.key === person.departmentId)?.name[lang],
  }));
  // Keep portrait keys stable across languages and avoid showing the same face twice in a room.
  const portraits = new Set<string>();
  const people = [...leads, ...team.colleagues.map(person => ({
    id: pack.id + "-" + person.name.en, name: person.name[lang], title: person.title[lang],
    department: pack.departments.find(d => d.code === person.department)?.name[lang],
  }))].map(person => {
    for (let suffix = 0; suffix < memberPortraitIds.length; suffix++) {
      const id = suffix ? person.id + "-" + suffix : person.id;
      const picture = memberPicture(id, undefined);
      if (!picture || portraits.has(picture)) continue;
      portraits.add(picture);
      return { ...person, id };
    }
    return person;
  });
  const brief = team.brief[lang];
  const title = review?.title[lang] ?? say("Globex renewal", "Globex 续约");
  const question = review?.question[lang] ?? say("Can we invoice Globex in October?", "Globex 的 10 月账单能发吗？");
  const evidence = review?.evidence[lang] ?? say(
    "The order says October 1. The signed addendum says November 1.",
    "订单写的是 10 月 1 日，签字版补充协议写的是 11 月 1 日。",
  );
  const decision = review?.decision[lang] ?? say(
    "Hold the invoice until Legal confirms the start date in writing.",
    "先别开票，等法务书面确认生效日。",
  );
  const check = review?.check[lang] ?? say(
    "Check the 250 seats with the customer before the billing run.",
    "出账前再跟客户核一下 250 席的数量。",
  );
  const owner = review?.owner[lang] ?? say(
    "Sales will ask Globex to confirm the seat count. Finance will check the start date with Legal.",
    "销售向 Globex 确认席位，财务找法务核对生效日期。",
  );
  const handoff = review?.handoff[lang] ?? say(
    "Attach the signed confirmation to the order before releasing the invoice.",
    "把签字确认函附到订单上，再通知开票。",
  );
  const comparison = review
    ? say("I ran both options. ", "我算了一下两种方案。") + review.metric[lang]
      + "  " + review.before.toLocaleString("en-US") + " → " + review.after.toLocaleString("en-US")
    : say("At 250 seats, moving the date by a month shifts $13,750. At 300 seats, that becomes $16,500.",
      "按 250 席算，差一个月就是 13,750 美元。如果增到 300 席，就差 16,500 美元。");
  return {
    people, marker, title, question, evidence, brief,
    comments: team.comments.map(({ speaker, at, text }) => {
      const note = { speaker, text: text[lang] };
      if (typeof at === "object") return { ...note, kind: "doc" as const, quote: at[lang] };
      if (at === "question" || at === "decision" || at === "handoff") {
        return { ...note, kind: "doc" as const, quote: { question, decision, handoff }[at] };
      }
      return { ...note, kind: "sheet" as const, cell: at };
    }),
    greeting: say("Welcome! ", "欢迎加入！") + brief,
    spreadsheet: say("Here’s the spreadsheet. ", "表格发你了。") + (review
      ? review.focus[lang] + say(" is on row 3. Try editing F3 and compare the totals.", "在第 3 行，试着改一下 F3，对比最后一行的合计。")
      : say("Try putting 300 in B3 and check the invoice difference in H3.", "把 B3 改成 300 看看，H3 会算出开票差额。")),
    slides: team.meetings[0][lang] + say(" · Slides for our discussion", " · 会前演示稿"),
    group: [
      { speaker: 0, text: owner },
      { speaker: 2, text: handoff },
      { speaker: 1, text: team.tasks[2][lang] + say(" — I’ll take this one.", "，这件事我来跟进。") },
    ],
    discussion: [
      { speaker: 4, text: brief },
      { speaker: 0, text: question },
      { speaker: 1, text: evidence },
      ...team.colleagues.map((person, index) => ({ speaker: leads.length + index, text: person.line[lang] })),
      { speaker: 2, text: comparison },
      { speaker: 3, text: decision },
      { speaker: 0, text: owner },
      { speaker: 4, text: check },
      {
        speaker: 0,
        text: team.share[lang],
        files: ["doc", "sheet", "slide"] as const,
      },
    ],
    meetings: [
      { title: team.meetings[0][lang], description: [question, owner, check].join("\n") },
      { title: team.meetings[1][lang], description: [decision, handoff, check].join("\n") },
    ],
    summary: [question, evidence, decision, check].join("\n"),
    steps: [
      { title: team.tasks[0][lang], notes: evidence },
      { title: team.tasks[1][lang], notes: decision },
      { title: team.tasks[2][lang], notes: check },
    ],
    workflow: team.workflow[lang],
  };
}
