import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { setImmediate } from "node:timers/promises";
import type { Caption } from "@open-workspace/core/call-agent";
import { lecturePhrases } from "@open-workspace/core/call-presentation";
import { interfaceLanguages } from "@open-workspace/core/localization";
import { messageLocalization } from "@open-workspace/server-core/localization";
import { callAgentLoop } from "./call-loop.ts";
import {
  decideTurn,
  lectureQuestion,
  parseSpokenHostCommand,
  requestPauseMs,
  spokenCalculation,
  SpeakingTracker,
  splitSentences,
} from "./call-turn.ts";

const caption = (overrides: Partial<Caption> = {}): Caption => ({
  id: "c1",
  participant: "p-bob",
  text: "Mochi, what is on the agenda?",
  final: true,
  startAt: 1000,
  ...overrides,
});

describe("call turn-taking rules", () => {
  it("waits for the request when the name is finalized during a second voice segment", () => {
    const limits = { pauseMs: 700, bargeInMs: 200 };
    assert.equal(requestPauseMs("", 1200, 1100, limits), 200);
    assert.equal(requestPauseMs("", 1200, 3400, limits), 2000);
    assert.equal(requestPauseMs("", 1200, 1300, limits), 700);
    assert.equal(requestPauseMs("", 1200, 3400, { ...limits, pauseMs: 900 }), 900);
    assert.equal(requestPauseMs("出勤率是多少。", 3600, 3400, limits), 200);
    for (const part of ["What if we moved it,", "how many", "How many.", "请问", "请问。", "如何", "能不能"]) {
      assert.equal(requestPauseMs(part, 3600, 3400, limits), 700, part);
    }
    assert.equal(requestPauseMs(undefined, 3600, 3400, limits), 700);
    assert.equal(requestPauseMs("What time?", 3600, undefined, limits), 700);
  });

  it("waits for a spoken correction on retry but releases the finished question immediately", () => {
    const limits = { pauseMs: 700, bargeInMs: 200 };
    const earlier = "1小时有多少分钟？不对。";
    const corrected = earlier + "我问的是2分钟有多少秒。";
    const end = 3000;
    const final = end + 1566;
    assert.ok(end + requestPauseMs(earlier, end - 2119, end, limits) > final);
    assert.ok(end + requestPauseMs(corrected, final, end, limits) <= final);
    assert.equal(requestPauseMs(earlier, end - 100, end, limits), 700);
    assert.equal(requestPauseMs(undefined, end - 2119, end, limits), 700);
    assert.equal(requestPauseMs(earlier, end - 2119, end, { ...limits, pauseMs: 900 }), 900);
  });

  it("keeps host actions and incomplete calculations on the ordinary path", () => {
    for (const question of [
      "20 人中 5 人请假，出勤率是多少？",
      "下午两点开会，开九十分钟，几点结束。",
      "How many hours are in 3 days?",
    ]) {
      assert.ok(spokenCalculation(question), question);
    }
    for (const request of [
      "请安排两个会议，看看有多少",
      "20 人中 5 人请假。",
      "查一下文件里有多少",
      "刚才提到的预算是多少？",
      "How many files are in folder 2?",
    ]) {
      assert.ok(!spokenCalculation(request), request);
    }
  });

  it("distinguishes explaining a slide from walking through a deck on either side of a wake", () => {
    assert.equal(parseSpokenHostCommand("Hey Mochi，请讲解一下这页幻灯片。", "Mochi"), "narrate");
    assert.equal(parseSpokenHostCommand("Hey Mochi，帮我讲解一下这个 PPT。", "Mochi"), "lecture");
    assert.equal(parseSpokenHostCommand("Mochi, please explain this slide.", "Mochi"), "narrate");
    assert.equal(parseSpokenHostCommand("walk us through this deck", "Mochi", true), "lecture");
    assert.equal(parseSpokenHostCommand("请讲一下当前页", "Mochi", true), "narrate");
    assert.equal(parseSpokenHostCommand("开始演讲。", "Mochi", true), "lecture");
    for (const text of [
      "请讲解这页",
      "Mochi，不要讲解这页",
      "Mochi，请讲解这页吗？",
      "Mochi, explain this slide later",
      "Mochi，讲解预算.ppt",
    ]) {
      assert.equal(parseSpokenHostCommand(text, "Mochi"), undefined, text);
    }
  });

  it("accepts only directly addressed lecture commands in every interface language", () => {
    for (const { tag, direction } of interfaceLanguages) {
      const phrases = lecturePhrases[tag];
      assert.ok(phrases, tag);
      const name = direction === "rtl" ? "Mochi، " : "Mochi, ";
      for (const action of ["lecture", "pauseLecture", "resumeLecture", "stopLecture"] as const) {
        const command = phrases[action];
        assert.equal(parseSpokenHostCommand(name + command + ".", "Mochi"), action, tag);
        assert.equal(parseSpokenHostCommand(command, "Mochi"), undefined, tag);
        assert.equal(parseSpokenHostCommand(name + command, "Someone else"), undefined, tag);
        assert.equal(parseSpokenHostCommand(name + command + "?", "Mochi"), undefined, tag);
        assert.equal(parseSpokenHostCommand(name + command + " later", "Mochi"), undefined, tag);
      }
    }
    assert.equal(parseSpokenHostCommand("Mochi, reprends l'exposé", "Mochi"), "resumeLecture");
    assert.equal(parseSpokenHostCommand("Mochi، أوقف الشرح مؤقتا", "Mochi"), "pauseLecture");
    assert.equal(parseSpokenHostCommand("Mochi, ne commence pas l’exposé", "Mochi"), undefined);
  });

  it("ignores captions when held, from an agent, partial, or empty", () => {
    const base = {
      agentName: "Mochi",
      held: false,
      quiet: false,
      expectingReply: false,
      presenting: false,
      speakingShare: 0,
      maxSpeakingShare: 25,
    };
    assert.deepEqual(decideTurn({ ...base, held: true, caption: caption() }), { action: "ignore", reason: "held" });
    assert.deepEqual(decideTurn({ ...base, caption: caption({ byAgent: true }) }), {
      action: "ignore",
      reason: "agent",
    });
    // Even when expecting a reply or directly named by another agent, an agent caption never starts a turn (AGH-027, HAT-14).
    assert.deepEqual(
      decideTurn({
        ...base,
        expectingReply: true,
        caption: caption({ participant: "p-pico", byAgent: true, text: "Mochi, can you answer my question?" }),
      }),
      { action: "ignore", reason: "agent" },
    );
    assert.deepEqual(decideTurn({ ...base, caption: caption({ final: false }) }), {
      action: "ignore",
      reason: "partial",
    });
    assert.deepEqual(decideTurn({ ...base, caption: caption({ text: "   " }) }), { action: "ignore", reason: "empty" });
  });

  it("speaks immediately when addressed by name, even in quiet mode or over speaking share", () => {
    const decision = decideTurn({
      agentName: "Mochi",
      caption: caption({ text: "Mochi, please mute Bob" }),
      held: false,
      quiet: true,
      expectingReply: false,
      presenting: false,
      speakingShare: 80,
      maxSpeakingShare: 25,
    });
    assert.deepEqual(decision, { action: "speak", task: "please mute Bob", addressed: true });
  });

  it("respects quiet mode, expectingReply, speaking share, and falls back to ask_model", () => {
    const base = {
      agentName: "Mochi",
      held: false,
      quiet: false,
      expectingReply: false,
      presenting: false,
      speakingShare: 10,
      maxSpeakingShare: 25,
    };
    const unaddressed = caption({ text: "Let's review the Q3 numbers." });
    assert.deepEqual(decideTurn({ ...base, quiet: true, caption: unaddressed }), { action: "ignore", reason: "quiet" });
    assert.deepEqual(decideTurn({ ...base, expectingReply: true, caption: unaddressed }), {
      action: "speak",
      task: "Let's review the Q3 numbers.",
      addressed: false,
    });
    assert.deepEqual(decideTurn({ ...base, speakingShare: 30, caption: unaddressed }), {
      action: "ignore",
      reason: "speaking_share",
    });
    assert.deepEqual(decideTurn({ ...base, speakingShare: 30, presenting: true, caption: unaddressed }), {
      action: "ask_model",
      text: "Let's review the Q3 numbers.",
    });
    assert.deepEqual(decideTurn({ ...base, caption: unaddressed }), {
      action: "ask_model",
      text: "Let's review the Q3 numbers.",
    });
  });

  it("tracks speaking share and splits English and CJK sentences", () => {
    const tracker = new SpeakingTracker();
    assert.equal(tracker.share(), 0);
    tracker.recordHuman(3000);
    tracker.recordAgent(1000);
    assert.equal(tracker.share(), 25);

    assert.deepEqual(splitSentences("Hello team! Ready to begin? Let's go."), [
      "Hello team!",
      "Ready to begin?",
      "Let's go.",
    ]);
    assert.deepEqual(splitSentences("\u7b2c\u4e00\u53e5\u3002\u7b2c\u4e8c\u53e5\uff1f"), [
      "\u7b2c\u4e00\u53e5\u3002",
      "\u7b2c\u4e8c\u53e5\uff1f",
    ]);
  });

  it("parses spoken host commands and confirmations in English and Chinese", () => {
    assert.equal(parseSpokenHostCommand("Mochi, hold on, I'll take it from here", "Mochi"), "hold");
    assert.equal(parseSpokenHostCommand("I'll take over", "Mochi"), "hold");
    assert.equal(parseSpokenHostCommand("Mochi, resume hosting", "Mochi"), "resume");
    assert.equal(parseSpokenHostCommand("Mochi, stop hosting", "Mochi"), "stop");
    assert.equal(parseSpokenHostCommand("Mochi, leave the call", "Mochi"), "stop");
    assert.equal(parseSpokenHostCommand("Mochi, stop", "Mochi"), "stop");
    assert.equal(parseSpokenHostCommand("stop", "Mochi"), undefined);
    assert.equal(parseSpokenHostCommand("Mochi, start the lecture", "Mochi"), "lecture");
    assert.equal(
      parseSpokenHostCommand("Mochi\uff0c\u7ee7\u7eed\u521a\u624d\u7684\u6f14\u8bb2\u3002", "Mochi"),
      "resumeLecture",
    );
    assert.equal(parseSpokenHostCommand("Mochi, pause lecture", "Mochi"), "pauseLecture");
    assert.equal(parseSpokenHostCommand("Mochi, stop lecture", "Mochi"), "stopLecture");
    assert.equal(parseSpokenHostCommand("start the lecture", "Mochi"), undefined);
    assert.equal(parseSpokenHostCommand("Mochi, do not start the lecture", "Mochi"), undefined);
    assert.equal(parseSpokenHostCommand("Yes, go ahead", "Mochi"), "approve");
    assert.equal(parseSpokenHostCommand("Mochi, approve", "Mochi"), "approve");
    assert.equal(parseSpokenHostCommand("No, cancel", "Mochi"), "decline");
    assert.equal(parseSpokenHostCommand("Mochi, don't do that", "Mochi"), "decline");
    // Chinese phrases (\u escapes in code)
    assert.equal(parseSpokenHostCommand("Mochi\uff0c\u6211\u6765\u63a5\u7ba1", "Mochi"), "hold");
    assert.equal(parseSpokenHostCommand("Mochi\uff0c\u7ee7\u7eed\u4e3b\u6301", "Mochi"), "resume");
    assert.equal(parseSpokenHostCommand("Mochi\uff0c\u505c\u6b62\u4e3b\u6301", "Mochi"), "stop");
    assert.equal(parseSpokenHostCommand("\u597d\u7684\uff0c\u540c\u610f", "Mochi"), "approve");
    assert.equal(parseSpokenHostCommand("\u4e0d\u8981", "Mochi"), "decline");
    // Ordinary speech is not matched
    assert.equal(parseSpokenHostCommand("Let's review the Q3 roadmap.", "Mochi"), undefined);
    assert.equal(parseSpokenHostCommand("Mochi, summarize the notes so far.", "Mochi"), undefined);
  });

  it("uses the caller's locale when no language was chosen and expires the wake after ten seconds", async (t) => {
    const greetings: unknown[] = [];
    const errors: unknown[] = [];
    const loop = callAgentLoop({
      now: () => 1000,
      localize: async ({ user }) => messageLocalization(user === "bob" ? "ja-JP" : "en-US"),
      configuration: { value: async (key: string) => (key === "copilot.callTurnPauseMs" ? 0 : undefined) } as any,
      registry: {
        execute: async (id: string, input: unknown) => {
          if (id === "meet.agent.get") return { settings: { quiet: true } };
          if (id === "meet.agent.say") {
            greetings.push(input);
            return { playedMs: 100 };
          }
          return {};
        },
      } as any,
      runs: { background: async () => assert.fail("The expired wake must not start a host task") },
      models: {} as any,
      log: (error) => errors.push(error),
    });
    await loop.run({
      workspace: "default",
      call: { id: "call", origin: { type: "meet.meeting", id: "meeting" } },
      participant: { id: "agent" },
      delegation: { id: "dlg", appointedBy: "ada", agent: { id: "mochi", name: "Mochi" } },
      signal: AbortSignal.timeout(3000),
      held: () => false,
      listening: () => true,
      acting: async () => ({ workspace: "default", actor: { id: "ada", kind: "person" } }),
      roster: async () => [{ id: "p-bob", user: { id: "bob", name: "Bob" }, admission: "admitted" }],
      state() {},
      timed() {},
      async *voices() {},
      async *spoken() {},
      captionsAfter: async () => [],
      async *captions() {
        yield caption({ text: "Hey, Mochi.", language: "en" });
        await t.waitFor(() => assert.equal(greetings.length, 1));
        yield caption({ id: "next", text: "This is for my colleagues.", startAt: 11_000 });
        await setImmediate();
        yield caption({ id: "late", text: "Hey Mochi.", startAt: 2000 });
        await setImmediate();
      },
    } as any);
    assert.deepEqual(errors, []);
    assert.deepEqual(greetings, [{ call: "call", language: "ja-JP", text: "はい、何をお手伝いしましょうか？" }]);
  });

  it("waits for the correction when both voice intervals precede the first final on retry", async (t) => {
    let at = 1000;
    let ended = false;
    const questions: string[] = [];
    const replies: string[] = [];
    const errors: unknown[] = [];
    const loop = callAgentLoop({
      now: () => at,
      configuration: { value: async (key: string) => (key === "copilot.callTurnPauseMs" ? 0 : undefined) } as any,
      registry: {
        execute: async (id: string, input: { text: string }) => {
          if (id === "meet.agent.get") return { settings: { quiet: true } };
          if (id === "meet.agent.say") {
            replies.push(input.text);
            return { playedMs: 100 };
          }
        },
      } as any,
      runs: {
        background: async (input) => {
          questions.push(input.shared!.turn.said.text);
          return { id: "run", state: "done", said: "120 minutes." } as never;
        },
      },
      models: {} as any,
      log: (error) => errors.push(error),
    });
    await loop.run({
      workspace: "default",
      call: { id: "call" },
      participant: { id: "agent" },
      delegation: { id: "dlg", appointedBy: "ada", agent: { id: "mochi", name: "Mochi" } },
      signal: AbortSignal.timeout(3000),
      held: () => false,
      listening: () => true,
      acting: async () => ({ workspace: "default", actor: { id: "ada", kind: "person" } }),
      roster: async () => [{ id: "p-bob", user: { id: "bob", name: "Bob" }, admission: "admitted" }],
      state() {},
      timed() {},
      started() {},
      async *voices() {
        for (const start of [1000, 1580]) {
          at = start;
          yield { participant: "p-bob", speaking: true, at };
          at += 400;
          yield { participant: "p-bob", speaking: false, at };
        }
        ended = true;
      },
      async *spoken() {},
      captionsAfter: async () => [],
      async *captions() {
        await t.waitFor(() => assert.ok(ended));
        at = 2466;
        yield caption({ text: "Mochi, how many minutes in one hour?" });
        await setImmediate();
        assert.equal(questions.length, 0);
        at = 2868;
        yield caption({ id: "second", text: "No, two hours.", startAt: 1580 });
        await t.waitFor(() => assert.equal(replies.length, 1));
      },
    } as any);
    assert.deepEqual(errors, []);
    assert.deepEqual(questions, ["Mochi, how many minutes in one hour? No, two hours."]);
    assert.deepEqual(replies, ["120 minutes."]);
  });

  it("speaks once if a calculation fails before dispatch or a requested slide is missing", async (t) => {
    const replies: string[] = [];
    const errors: unknown[] = [];
    let runs = 0;
    const loop = callAgentLoop({
      now: () => 1000,
      localize: async () => messageLocalization("zh-CN"),
      configuration: { value: async (key: string) => (key === "copilot.callTurnPauseMs" ? 0 : undefined) } as any,
      registry: {
        execute: async (id: string, input: { text: string }) => {
          if (id === "meet.agent.get") return { settings: { quiet: true } };
          if (id === "meet.present.narrate") assert.fail("There is no file to explain");
          if (id === "meet.agent.say") {
            replies.push(input.text);
            return { playedMs: 100 };
          }
        },
      } as any,
      skills: {
        forRole: async () => ({
          source: "workspace",
          role: "host",
          id: "host",
          name: "Host",
          slug: "host",
          description: "",
          instructions: "",
        }),
      },
      runs: {
        background: async (input) => {
          assert.ok(input.spokenQuestion);
          assert.equal(input.shared?.turn.instructs, false);
          if (++runs === 2) input.spokenQuestion.onDelta?.("run", "Three days. More");
          return { id: "run", state: "failed", said: "", error: "Service busy" } as never;
        },
      },
      models: {} as any,
      log: (error) => errors.push(error),
    });
    await loop.run({
      workspace: "default",
      call: { id: "call" },
      participant: { id: "agent" },
      delegation: { id: "dlg", appointedBy: "bob", agent: { id: "mochi", name: "Mochi" } },
      signal: AbortSignal.timeout(3000),
      held: () => false,
      listening: () => true,
      acting: async () => ({ workspace: "default", actor: { id: "bob", kind: "person" } }),
      roster: async () => [{ id: "p-bob", user: { id: "bob", name: "Bob" }, admission: "admitted" }],
      state() {},
      timed() {},
      started() {},
      async *voices() {},
      async *spoken() {},
      captionsAfter: async () => [],
      async *captions() {
        yield caption({ text: "Mochi，请讲解一下这页幻灯片。" });
        await t.waitFor(() => assert.equal(replies.length, 1));
        const question = { text: "Mochi, how many hours are in 3 days?", language: "en" };
        yield caption({ ...question, id: "q1", startAt: 2000 });
        await t.waitFor(() => assert.equal(replies.length, 2));
        yield caption({ ...question, id: "q2", startAt: 3000 });
        await t.waitFor(() => assert.equal(runs, 2));
        await setImmediate();
      },
    } as any);
    assert.deepEqual(errors, []);
    assert.deepEqual(replies, [
      "请先在会议里演示文件，我就可以为大家讲解了。",
      "That didn't work. Please say it once more.",
      "Three days.",
    ]);
  });

  it("returns to a lecture only after an audible answer with an uninterrupted quiet window", async () => {
    assert.ok(lectureQuestion("为什么这么做"));
    assert.ok(lectureQuestion("Can we start?"));
    assert.ok(!lectureQuestion("let me speak"));
    for (const scenario of ["answered", "silent", "interrupted", "follow-up", "held", "unknown", "consent withdrawn"]) {
      let returns = 0,
        answers = 0;
      const errors: unknown[] = [];
      const loop = callAgentLoop({
        runs: {
          background: async () => ({
            id: "run",
            state: "done",
            said: scenario === "follow-up" ? "Which slide?" : scenario === "unknown" ? "I don't know." : "In May.",
          }),
        } as any,
        presentations: () =>
          ({
            afterQuestion: () => () => {
              returns++;
            },
          }) as any,
        registry: {
          execute: async (id: string) => {
            if (id === "meet.agent.get") return { settings: { quiet: true } };
            if (id === "meet.present.get")
              return {
                presentation: {
                  presenter: { kind: "person" },
                  narration: { lecture: "paused", ended: "barge_in" },
                },
              };
            if (id === "meet.agent.say") {
              answers++;
              return {
                playedMs: scenario === "silent" ? 0 : 90,
                interrupted: scenario === "interrupted" ? "voice" : undefined,
              };
            }
          },
        } as any,
        models: {} as any,
        configuration: { value: async (key: string) => (key === "copilot.callTurnPauseMs" ? 0 : undefined) } as any,
        log: (error) => errors.push(error),
      });
      await loop.run({
        workspace: "default",
        call: { id: "call" },
        participant: { id: "agent" },
        delegation: { id: "dlg", appointedBy: "ada", agent: { id: "mochi", name: "Mochi" } },
        listening: () => !answers || scenario !== "consent withdrawn",
        held: () => answers > 0 && scenario === "held",
        signal: AbortSignal.timeout(3000),
        acting: async () => ({ workspace: "default", actor: { id: "ada", kind: "person" } }),
        roster: async () => [{ id: "p-bob", user: { id: "bob", name: "Bob" }, admission: "admitted" }],
        state() {},
        started() {},
        timed() {},
        async *voices() {},
        async *spoken() {},
        captionsAfter: async () => [],
        async *captions() {
          yield caption({ text: "Mochi, present Q4 Brief" });
          yield caption({ text: "Mochi, when is the launch?" });
          await new Promise((resolve) => setTimeout(resolve, 30));
        },
      } as any);
      assert.deepEqual(errors, []);
      assert.equal(answers, 1, scenario);
      assert.equal(returns, scenario === "answered" ? 1 : 0, scenario);
    }
  });

  it("executes spoken host commands and confirmations only from authorized speaker tracks (AGH-171, AGH-175)", async () => {
    const executed: { capability: string; input: Record<string, unknown>; actorId: string }[] = [];
    let isHeld = false;
    let pending: { id: string; capability: string }[] = [{ id: "req-1", capability: "rtc.participant.remove" }];

    const captionQueue: Caption[] = [
      // Non-host participant ("cho") tries to approve, hold, and stop -> MUST ALL BE IGNORED!
      { id: "c-1", participant: "p-cho", text: "Yes, go ahead", final: true, startAt: 100 },
      { id: "c-2", participant: "p-cho", text: "Mochi, I'll take over", final: true, startAt: 200 },
      { id: "c-3", participant: "p-cho", text: "Mochi, stop hosting", final: true, startAt: 300 },
      // Appointer ("ada") approves pending confirmation -> MUST EXECUTE workspace.request.decide approve!
      { id: "c-4", participant: "p-ada", text: "Yes, go ahead", final: true, startAt: 400 },
      // Co-host ("bob") takes over -> MUST EXECUTE meet.agent.hold!
      { id: "c-5", participant: "p-bob", text: "Mochi, take over", final: true, startAt: 500 },
      // Co-host ("bob") tries to resume -> MUST BE IGNORED (only appointer resumes)!
      { id: "c-6", participant: "p-bob", text: "Mochi, resume hosting", final: true, startAt: 600 },
      // Appointer ("ada") resumes -> MUST EXECUTE meet.agent.resume!
      { id: "c-7", participant: "p-ada", text: "Mochi, resume hosting", final: true, startAt: 700 },
      { id: "c-x", participant: "p-cho", text: "Mochi, start the lecture", final: true, startAt: 720 },
      { id: "c-y", participant: "p-bob", text: "Mochi, resume lecture", final: true, startAt: 730 },
      { id: "c-z", participant: "p-ada", text: "Mochi, start the lecture", final: true, startAt: 740 },
      { id: "c-r", participant: "p-ada", text: "Mochi, continue the lecture", final: true, startAt: 750 },
      { id: "c-m", participant: "p-cho", text: "Mochi，请讲解一下这页幻灯片。", final: true, startAt: 760 },
      { id: "c-n", participant: "p-ada", text: "Mochi，请讲解一下这页幻灯片。", final: true, startAt: 770 },
      // Appointer ("ada") stops -> MUST EXECUTE meet.agent.stop!
      { id: "c-8", participant: "p-ada", text: "Mochi, stop hosting", final: true, startAt: 800 },
    ];

    const controller = new AbortController();
    const loop = callAgentLoop({
      runs: { background: async () => ({ id: "run-1", said: "" }) } as any,
      registry: {
        execute: async (capability: string, input: Record<string, unknown>, context: { actor: { id: string } }) => {
          if (capability === "meet.present.get") return { presentation: { file: { id: "deck" } } };
          executed.push({ capability, input, actorId: context.actor.id });
          if (capability === "meet.agent.get") return { pending, settings: { quiet: true } };
          if (capability === "workspace.request.decide") {
            pending = [];
            return { id: input.id, state: "approved" };
          }
          if (capability === "meet.agent.hold") {
            isHeld = true;
            return { state: "held" };
          }
          if (capability === "meet.agent.resume") {
            isHeld = false;
            return { state: "idle" };
          }
          if (capability === "meet.agent.stop") {
            controller.abort("stopped");
            return {};
          }
          return {};
        },
      } as any,
      models: { available: async () => false, generate: async () => ({ text: "" }) } as any,
      configuration: { value: async () => undefined } as any,
      log: () => {},
    });

    const session = {
      workspace: "default",
      call: { id: "call-1" },
      delegation: { id: "dlg-1", appointedBy: "ada", agent: { id: "agent-1", name: "Mochi" } },
      listening: () => true,
      participant: { id: "p-agent" },
      signal: controller.signal,
      held: () => isHeld,
      acting: async () => ({
        workspace: "default",
        actor: { id: "ada", name: "Ada", kind: "person" },
        scopes: ["read", "write"],
        channel: "mcp",
        requestId: "r-0",
      }),
      roster: async () => [
        { id: "p-ada", user: { id: "ada", name: "Ada" }, role: "host", admission: "admitted" },
        { id: "p-bob", user: { id: "bob", name: "Bob" }, role: "cohost", admission: "admitted" },
        { id: "p-cho", user: { id: "cho", name: "Cho" }, role: "participant", admission: "admitted" },
        { id: "p-agent", user: { id: "agent-1", name: "Mochi" }, kind: "agent", role: "cohost", admission: "admitted" },
      ],
      state: () => {},
      started: () => {},
      timed: () => {},
      voices: async function* () {},
      spoken: async function* () {},
      captionsAfter: async () => [],
      captions: async function* () {
        for (const item of captionQueue) {
          yield item;
        }
      },
    } as any;

    await loop.run(session);

    const commands = executed.filter(
      (entry) => entry.capability !== "meet.agent.get" && entry.capability !== "meet.agenda.get",
    );
    assert.deepEqual(commands, [
      { capability: "workspace.request.decide", input: { id: "req-1", decision: "approve" }, actorId: "ada" },
      { capability: "meet.agent.hold", input: { call: "call-1" }, actorId: "bob" },
      { capability: "meet.agent.resume", input: { call: "call-1" }, actorId: "ada" },
      {
        capability: "meet.present.narrate",
        input: { call: "call-1", file: "deck", action: "lecture", resumeAfterQuestions: true },
        actorId: "ada",
      },
      { capability: "meet.present.narrate", input: { call: "call-1", action: "resume" }, actorId: "ada" },
      {
        capability: "meet.present.narrate",
        input: { call: "call-1", file: "deck", action: "narrate" },
        actorId: "ada",
      },
      { capability: "meet.agent.stop", input: { call: "call-1" }, actorId: "ada" },
    ]);
  });

  it("ignores spoken commands from non-admitted co-hosts and skips spoken approval when multiple requests are pending", async () => {
    const executed: { capability: string; input: Record<string, unknown>; actorId: string }[] = [];
    const controller = new AbortController();
    const loop = callAgentLoop({
      runs: { background: async () => ({ id: "run-2", said: "" }) } as any,
      registry: {
        execute: async (capability: string, input: Record<string, unknown>, context: { actor: { id: string } }) => {
          executed.push({ capability, input, actorId: context.actor.id });
          if (capability === "meet.agent.get") {
            return {
              pending: [
                { id: "req-a", capability: "rtc.participant.remove" },
                { id: "req-b", capability: "rtc.call.update" },
              ],
              settings: { quiet: true },
            };
          }
          return {};
        },
      } as any,
      models: { available: async () => false, generate: async () => ({ text: "" }) } as any,
      configuration: { value: async () => undefined } as any,
      log: () => {},
    });

    const session = {
      workspace: "default",
      call: { id: "call-2" },
      delegation: { id: "dlg-2", appointedBy: "ada", agent: { id: "agent-1", name: "Mochi" } },
      participant: { id: "p-agent" },
      signal: controller.signal,
      held: () => false,
      acting: async () => ({
        workspace: "default",
        actor: { id: "ada", name: "Ada", kind: "person" },
        scopes: ["read", "write"],
        channel: "mcp",
        requestId: "r-0",
      }),
      roster: async () => [
        { id: "p-ada", user: { id: "ada", name: "Ada" }, role: "host", admission: "admitted" },
        { id: "p-bob-left", user: { id: "bob", name: "Bob" }, role: "cohost", admission: "left" },
        { id: "p-eve-wait", user: { id: "eve", name: "Eve" }, role: "cohost", admission: "waiting" },
      ],
      state: () => {},
      started: () => {},
      timed: () => {},
      voices: async function* () {},
      spoken: async function* () {},
      captionsAfter: async () => [],
      captions: async function* () {
        yield { id: "c-1", participant: "p-bob-left", text: "Mochi, take over", final: true, startAt: 100 };
        yield { id: "c-2", participant: "p-eve-wait", text: "Mochi, stop hosting", final: true, startAt: 200 };
        yield { id: "c-3", participant: "p-ada", text: "Yes, go ahead", final: true, startAt: 300 };
        yield { id: "c-4", participant: "p-ada", text: "No, cancel", final: true, startAt: 400 };
      },
    } as any;

    await loop.run(session);

    const commands = executed.filter(
      (entry) => entry.capability !== "meet.agent.get" && entry.capability !== "meet.agenda.get",
    );
    assert.deepEqual(commands, [], "neither non-admitted co-hosts nor ambiguous multi-pending approvals execute");
  });
});

it("a question asked of a lecture is known in Chinese without its mark", () => {
  for (const words of [
    "\u8fd9\u4e2a\u7248\u672c\u54ea\u5929\u53d1\u5e03",
    "\u516c\u544a\u7531\u8c01\u6765\u5199\u3002",
    "\u4eca\u5929\u80fd\u53d1\u5417",
    "Why Friday",
  ])
    assert.equal(lectureQuestion(words), true, words);
  for (const words of ["\u597d\u7684", "\u8fd9\u4e00\u9875\u5f88\u6e05\u695a\u3002", "Go on."])
    assert.equal(lectureQuestion(words), false, words);
});
