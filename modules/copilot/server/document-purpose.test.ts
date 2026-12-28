import assert from "node:assert/strict";
import { test } from "node:test";
import { approvedSynonyms, documentPurpose, fitsPurpose } from "./document-purpose.ts";
import { contradictedSources, direction, supportsResult } from "./document-relations.ts";

test("learning requires a supported outcome from each source and preserves the purpose", () => {
  const files = ["Rebate on settled invoices is 6%.", "Finance approval limit is 3200."];
  const prompt = "Check the rebate and approval limit for settled invoices.";
  const evidence = "The rebate for settled invoices is 6%. Finance approval limit is 3,200.";
  const learn = (answer: string) => documentPurpose("owner", prompt, answer, files);
  const purpose = learn(evidence);
  assert.ok(purpose);
  assert.equal(fitsPurpose("owner", "Verify the approval limit and rebate on settled invoices.", purpose), true);
  assert.equal(fitsPurpose("other", prompt, purpose), false);
  assert.equal(fitsPurpose("owner", "Verify shipping addresses for settled invoices.", purpose), false);
  assert.equal(fitsPurpose("owner", "Translate the approval limit and rebate on settled invoices.", purpose), false);
  assert.equal(learn("Rebate on settled invoices is 6%."), undefined);
  assert.equal(learn("I cannot confirm this. " + evidence), undefined);
  assert.equal(learn(evidence.replace("6%", "7%")), undefined);
  assert.equal(learn(evidence.replace("3,200", "32000")), undefined);
  assert.equal(documentPurpose("owner", prompt, evidence, [...files, files[1]]), undefined);
  assert.ok(!JSON.stringify(purpose).includes("rebate"));
});

test("a check binds amounts to the requested parties and the boundary in each source", () => {
  const transfer = "from vendors to distributors";
  const reverse = "from distributors to vendors";
  const docs = [
    "Rebate for settled invoices " + transfer + " is 6%. Rebate " + reverse + " is 9%.",
    "Finance approval is required above 3,200.",
  ];
  const prompt = "Check the rebate on settled invoices " + transfer + " and finance approval.";
  const answer = "Rebate for settled invoices " + transfer + " is 6%. Finance approval above 3200.";
  const learn = (result: string) => documentPurpose("a", prompt, result, docs);
  const purpose = learn(answer);
  assert.ok(purpose?.relation);
  assert.ok(!JSON.stringify(purpose).includes("vendors"));
  assert.equal(fitsPurpose("a", prompt.replace(transfer, "to distributors from vendors"), purpose), true);
  assert.equal(fitsPurpose("a", prompt.replace(transfer, reverse), purpose), false);
  assert.equal(fitsPurpose("a", prompt.replace(transfer, ""), purpose), false);
  assert.equal(fitsPurpose("a", prompt + " And " + reverse, purpose), false);
  assert.equal(learn(answer.replace("6%", "9%")), undefined);
  assert.equal(learn(answer.replace("above", "at least")), undefined);
  assert.equal(learn(answer.replace(transfer, reverse)), undefined);
  assert.deepEqual(contradictedSources(prompt, answer, docs), []);
  assert.deepEqual(contradictedSources(prompt, "Unable to determine the rebate.", docs), []);
  assert.deepEqual(contradictedSources(prompt, answer.replace("above", "below"), docs), [1]);
  assert.deepEqual(contradictedSources(prompt, answer.replace("6%", "9%"), docs), [0]);
  assert.equal(direction("vendors -> distributors"), direction(transfer));
});

test("a limit for one approver cannot establish another approver's threshold", () => {
  const docs = ["Finance approval applies above 3200. Legal approval applies above 6500."];
  const wrong = "Finance approval applies above 6500.";
  assert.equal(supportsResult(undefined, wrong, docs), false);
  assert.equal(supportsResult(undefined, "Legal approval applies above 6500.", docs), true);
  assert.deepEqual(contradictedSources("Check the limits.", wrong, docs), [0]);
  assert.equal(supportsResult(undefined, "财务审批超过6500元。", ["财务审批超过3200元。法务审批超过6500元。"]), false);
});

test("Chinese transfer direction and inclusive thresholds must agree with the source", () => {
  const request = direction("核对由供应商向经销商支付的返利和审批门槛。");
  assert.ok(request);
  const docs = ["由供应商向经销商支付的返利为６％。由经销商向供应商支付的返利为9%。", "至少3200元需要审批。"];
  const answer = "由供应商向经销商支付的返利为6%。大于等于3200元需要审批。";
  assert.equal(supportsResult(request, answer, docs), true);
  assert.equal(supportsResult(request, answer.replace("6%", "9%"), docs), false);
  assert.equal(supportsResult(request, answer.replace("大于等于", "超过"), docs), false);
  assert.equal(supportsResult(request, answer.replace("供应商向经销商", "经销商向供应商"), docs), false);
});

test("aliases cannot turn an ambiguous match or a substring into task evidence", () => {
  const aliases = [
    ["rebate", "discount"],
    ["discount", "deduction"],
  ];
  assert.equal(approvedSynonyms("Check the discounted total.", aliases).size, 0);
  assert.equal(approvedSynonyms("Check the discount limit.", aliases).size, 0);
  assert.equal(approvedSynonyms("Check the discount limit.", [aliases[0]]).has("rebat"), true);
});

test("Chinese purpose evidence distinguishes review, translation, writing and missing results", () => {
  assert.ok(approvedSynonyms("请核对折扣金额。", [["折扣", "返利"]]).has("返利"));
  const documents = ["销售返利按回款金额的6%计算。", "财务审批门槛为3200元。"];
  const prompt = "核对销售返利和财务审批门槛。";
  const result = "销售返利为6%，财务审批门槛为3200元。";
  const purpose = documentPurpose("owner", prompt, result, documents);
  assert.ok(purpose);
  assert.equal(fitsPurpose("owner", "请检查财务审批门槛和销售返利。", purpose), true);
  assert.equal(fitsPurpose("owner", "翻译销售返利和财务审批门槛。", purpose), false);
  assert.equal(fitsPurpose("owner", "核对销售返利和财务审批门槛并发送。", purpose), false);
  assert.equal(documentPurpose("owner", prompt, "信息不足。" + result, documents), undefined);
});
