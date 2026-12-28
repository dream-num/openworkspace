import assert from "node:assert/strict";
import { test } from "node:test";
import { discussionKind, projectSignals } from "./project-digest.ts";

test("discussion extracts distinguish progress, conditions and unresolved risks from routine conversation", () => {
  assert.equal(discussionKind("The migration was completed."), "progress");
  assert.equal(discussionKind("Deploy only if the guide is ready."), "difference");
  assert.equal(discussionKind("The guide is not ready."), "risk");
  assert.equal(discussionKind("No known risks."), undefined);
  assert.equal(discussionKind("The issue has been resolved."), undefined);
  assert.equal(discussionKind("Thanks!"), undefined);
  assert.equal(discussionKind("\u8865\u9f50\u6307\u5357\u540e\u518d\u53d1\u5e03"), "difference");
  assert.equal(discussionKind("\u98ce\u9669\u5df2\u89e3\u9664"), undefined);
});

test("a private brief links a resolution to its source and shows a later recurrence", () => {
  const old = { room: "chat", href: "#a", text: "Payment gateway risk is high.", at: 1 };
  const update = { ...old, href: "#b", text: "Payment gateway risk resolved.", at: 2 };
  const other = { ...old, href: "#c", text: "Search cluster risk is high." };
  const signals = projectSignals([update, old, other], [{ index: 1, kind: "risk", text: "Stale" }]);
  assert.deepEqual(
    signals.map((s) => [s.kind, s.href]),
    [
      ["progress", "#b"],
      ["risk", "#c"],
    ],
  );
  assert.equal(signals[0].evidence?.href, "#a");
  const again = projectSignals([old, update, { ...old, at: 3, href: "#d" }]);
  assert.equal(again.length, 1);
  assert.equal(again[0].evidence?.relation, "reopens");
  assert.equal(again[0].kind, "risk");
  for (const change of [
    { room: "elsewhere" },
    { text: "Payment gateway risk resolved?" },
    { text: "Risk resolved." },
    { text: "Payment gateway risk resolved, but still blocked." },
  ]) {
    assert.ok(projectSignals([old, { ...update, ...change }]).some((row) => row.href === old.href));
  }
  assert.ok(!projectSignals([update])[0].evidence);
  const withFooter = [
    { ...old, text: old.text + " See daily log." },
    { ...update, text: "Other gateway risk resolved. See daily log." },
  ];
  assert.equal(projectSignals(withFooter).length, 2);
  assert.equal(projectSignals([old, { ...old, href: "#other" }, update]).length, 3);
  assert.equal(projectSignals([old, { ...update, at: old.at }]).length, 2);
});

test("a later concrete Chinese update supersedes the matching blocker only", () => {
  const old = { room: "team", at: 10, href: "#old", text: "客户侧还缺少生产白名单，周三的联调有延期风险。" };
  const update = { room: "team", at: 20, href: "#new", text: "生产白名单已开通，延期风险已解除。核对结果已更新。" };
  const [result, other] = projectSignals([update, old]);
  assert.equal(result.kind, "progress");
  assert.equal(result.evidence?.href, old.href);
  assert.equal(other, undefined);
  assert.ok(!("room" in result));
  assert.equal(
    projectSignals([old, { ...update, text: "如果生产白名单已开通，延期风险已解除？" }]).at(-1)?.href,
    old.href,
  );
});

test("a second subject in the same update cannot retire an unrelated warning", () => {
  for (const [warning, mixed] of [
    ["Gateway risk is high.", "Gateway risk remains open. Billing risk resolved."],
    ["Gateway risk is high.", "Gateway risk remains open, Billing risk resolved."],
    ["Gateway risk is high.", "Gateway risk remains open and billing risk resolved."],
    ["网关配置有延期风险。", "网关配置风险持续，账单风险已解除。"],
    ["Payment gateway risk is high. Billing risk is high.", "Payment gateway risk resolved."],
  ]) {
    const old = { room: "team", href: "#old", at: 1, text: warning };
    const update = { room: "team", href: "#new", at: 2, text: mixed };
    const signals = projectSignals([old, update]);
    assert.deepEqual(
      signals.map((item) => item.href),
      [update.href, old.href],
    );
    assert.ok(signals.every((item) => !item.evidence));
  }
});

test("reporting an unblocked task is progress, and only the matching warning can be closed", () => {
  const warning = { room: "room", text: "数据迁移被阻塞，请先开通权限。", at: 1, href: "#old" };
  const update = { room: "room", text: "数据迁移阻塞已解除。", at: 2, href: "#new" };
  const [signal, other] = projectSignals([warning, update]);
  assert.equal(signal.kind, "progress");
  assert.equal(signal.evidence?.href, warning.href);
  assert.equal(other, undefined);
  const mixed = projectSignals([warning, { ...update, text: "权限已开通，回归通过，解除阻塞。" }]);
  assert.deepEqual(
    mixed.map((item) => item.kind),
    ["progress", "risk"],
  );
  for (const text of ["等确认后再解除阻塞。", "如果权限恢复，解除阻塞？", "数据迁移仍有风险，其他阻塞已解除。"]) {
    assert.equal(projectSignals([warning, { ...update, text }]).at(-1)?.href, warning.href);
  }
  assert.equal(discussionKind("请补充失败后的恢复步骤。"), undefined);
  assert.equal(discussionKind("测试失败，请补充失败后的恢复步骤。"), "risk");
});
