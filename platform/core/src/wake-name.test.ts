import assert from "node:assert/strict";
import { test } from "node:test";
import { addressedHost, addressedTask } from "./wake-name.ts";

test("a greeting can wake the host on its own or introduce a request in the same breath", () => {
  for (const words of ["Hey 小宇", "Hey小宇", "嘿，小宇。", "嘿小宇", "嗨 小宇！"]) {
    assert.equal(addressedHost("小宇", words), "");
  }
  assert.equal(addressedHost("Mochi", "Hey, Mochi."), "");
  assert.equal(addressedHost("Mochi", "嘿Mochi，帮我总结一下。"), "帮我总结一下。");
  assert.equal(addressedHost("Mochi", "HeyMochis"), undefined);
  assert.equal(addressedHost("小宇", "昨天小宇说过这件事。"), undefined);
});

test("meeting requests survive missing separators and a longer word in an earlier clause", () => {
  for (const request of ["发起投票", "下一个议程", "下一项", "延长五分钟", "公告由谁来写", "整理纪要", "發起投票"]) {
    assert.equal(addressedHost("Mochi", "秘书" + request), request);
    assert.equal(addressedTask("小宇", "小宇" + request), request);
  }
  assert.equal(addressedHost("Mochi", "秘书长来了，秘书，帮我记一下"), "帮我记一下");
  assert.equal(addressedHost("Mochi", "秘书 说一下结论"), "说一下结论");
  assert.equal(addressedHost("Mochi", "秘书在吗"), "在吗");
  assert.equal(addressedHost("Mochi", "秘书分两组讨论"), "分两组讨论");
  assert.equal(addressedTask("Mochi", "Mochis are sweet. Mochi, summarize."), "summarize.");
  for (const words of [
    "秘书长由谁担任",
    "秘书处发起投票",
    "秘书的公告由谁来写",
    "秘书 说过了",
    "Mochi is taking notes",
    "Mochi said yes",
  ]) {
    assert.equal(addressedHost("Mochi", words), undefined);
  }
  assert.equal(addressedTask("Mochi", "秘书发起投票"), undefined);
  assert.equal(addressedTask("Mochi", "Mochi, is taking notes allowed?"), "is taking notes allowed?");
});

test("addressedTask matches a direct address at the start of a clause in English and Chinese", () => {
  assert.equal(addressedTask("Mochi", "Mochi, what is on the agenda?"), "what is on the agenda?");
  assert.equal(addressedTask("Mochi", "Hey Mochi, summarize the Q3 plan."), "summarize the Q3 plan.");
  assert.equal(addressedTask("Mochi", "OK Mochi: mute Bob"), "mute Bob");
  assert.equal(addressedTask("Mochi", "Good point. Mochi, can you help?"), "can you help?");
  assert.equal(addressedTask("Mochi", "Mochi"), "");
  assert.equal(addressedTask("Mochi", "Hey Mochi."), "");
  assert.equal(addressedTask("Mochi", "I told Mochi about it yesterday."), undefined);
  assert.equal(addressedTask("Mochi", "Mochis are delicious."), undefined);
  assert.equal(addressedTask("Mochi", "Mochi's note is ready."), undefined);
  assert.equal(addressedTask("", "Hello everyone"), undefined);
  assert.equal(addressedTask("A.B", "AxB open the slides"), undefined);
  assert.equal(addressedTask("A.B", "A.B, open the slides"), "open the slides");
  assert.equal(
    addressedTask("\u5c0f\u5b87", "\u5c0f\u5b87\uff0c\u5e2e\u6211\u8bb0\u5f55\u4e00\u4e0b"),
    "\u5e2e\u6211\u8bb0\u5f55\u4e00\u4e0b",
  );
  assert.equal(
    addressedTask("\u5c0f\u5b87", "\u5c0f\u5b87\u8bf7\u56de\u7b54\u8fd9\u4e2a\u95ee\u9898"),
    "\u8bf7\u56de\u7b54\u8fd9\u4e2a\u95ee\u9898",
  );
  assert.equal(
    addressedTask("\u5c0f\u5b87", "\u90a3\u662f\u5c0f\u5b87\u6628\u5929\u53d1\u7684\u6587\u4ef6\u3002"),
    undefined,
  );
});

test("a name joined to a Chinese request without a comma is an address, and talk about somebody is not", () => {
  const asked = (name: string, text: string) => addressedTask(name, text);
  // "Echo" + "divide everybody into two groups", "I misspoke just now", "who has a hand up".
  assert.equal(
    asked("Echo", "Echo\u628a\u5927\u5bb6\u5206\u6210\u4e24\u7ec4"),
    "\u628a\u5927\u5bb6\u5206\u6210\u4e24\u7ec4",
  );
  assert.equal(asked("Echo", "Echo\u521a\u624d\u8bf4\u9519\u4e86"), "\u521a\u624d\u8bf4\u9519\u4e86");
  assert.equal(
    asked("Echo", "\u597d\u3002Echo\u770b\u770b\u8c01\u4e3e\u624b\u4e86"),
    "\u770b\u770b\u8c01\u4e3e\u624b\u4e86",
  );
  // "Echo's microphone", "Echo said so", "Echo is here", "Echo and Grace".
  for (const about of ["\u7684\u9ea6\u514b\u98ce", "\u8bf4\u8fc7\u4e86", "\u5728\u8fd9\u91cc", "\u548c Grace"])
    assert.equal(asked("Echo", "Echo" + about), undefined);
  // "secretary" + "mute Grace", "start the recording"; "secretariat" and "secretary general" are other words.
  assert.equal(addressedHost("Echo", "\u79d8\u4e66\u628a Grace \u9759\u97f3"), "\u628a Grace \u9759\u97f3");
  assert.equal(addressedHost("Echo", "\u79d8\u4e66\u5f00\u59cb\u5f55\u5236"), "\u5f00\u59cb\u5f55\u5236");
  assert.equal(addressedHost("Echo", "\u79d8\u4e66\u5904\u6765\u7535\u8bdd\u4e86"), undefined);
  assert.equal(addressedHost("Echo", "\u79d8\u4e66\u957f\u5df2\u7ecf\u5230\u4e86"), undefined);
});
