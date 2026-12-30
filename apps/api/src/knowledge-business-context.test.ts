import assert from "node:assert/strict";
import { test } from "node:test";
import { flowDslVersion } from "@open-workspace/automation-server/flows";
import type {
  EntityNeighbourhood,
  EntitySearchResult,
  GraphContext,
  OntologyDescription,
} from "@open-workspace/core/knowledge";
import { installed } from "./modules.ts";
import { accountsServerOn } from "./testing.ts";

for (const engine of ["sqlite", "postgres"] as const)
  test(engine + ": governed business context through Knowledge and Studio without a model", async (t) => {
    const api = await accountsServerOn(
      t,
      engine,
      {
        WORKSPACE_TESTING: "1",
        WORKSPACE_WORKER: "embedded",
        WORKSPACE_WORKER_INTERVAL: "50",
      },
      installed,
    );
    const ada = await api.person("ada", "owner");
    const bob = await api.person("bob", "member");
    const ok = async <T>(id: string, args: object, actor = ada): Promise<T> => {
      const out = await api.capability(id, args, actor);
      assert.equal(out.status, 200, id + " " + JSON.stringify(out.body));
      return out.body as T;
    };
    const context = (input: object, actor = ada) => ok<GraphContext>("knowledge.graph.context", input, actor);
    const task = await ok<{ id: string }>("todos.item.create", { title: "Juniper cutover", due: "2020-05-03" });
    await t.waitFor(
      async () => {
        const page = await context({ query: "Juniper" });
        assert.ok(page.relations.some((edge) => edge.type === "owns"));
        assert.equal(page.risks.find((item) => item.reason === "overdue")?.resource.id, task.id);
        assert.ok(page.reads.includes("todos.item.get"));
        assert.ok(page.events.includes("todos.item.completed"));
      },
      { timeout: 15_000 },
    );
    assert.deepEqual((await context({ query: "Juniper" }, bob)).entities, []);
    assert.deepEqual(
      (await context({})).risks.map((item) => item.reason),
      ["overdue"],
    );
    const recommendation = async () =>
      (await ok<{ templates: { id: string; definition?: object }[] }>("automation.template.list", {})).templates.find(
        (template) => template.id === "business-review",
      );
    const review = await recommendation();
    assert.ok(review?.definition);
    const flow = await ok<{ id: string; draftRevision: number }>("automation.flow.create", {
      definition: review.definition,
    });
    const verify = await ok<{ findings: { severity: string }[] }>("automation.flow.verify", {
      id: flow.id,
      revision: flow.draftRevision,
    });
    assert.deepEqual(
      verify.findings.filter((entry) => entry.severity === "error"),
      [],
    );
    const policy = (await ok<{ key: string; version: number }[]>("copilot.policy.get", {})).find(
      (item) => item.key === "copilot.agentProactive",
    )!;
    await ok("copilot.policy.update", { key: policy.key, expectedVersion: policy.version, value: false });
    assert.equal(await recommendation(), undefined);
    const app = await api.app("Business review", ada, "read");
    const result = await api.mcp(
      "tools/call",
      { name: "knowledge_graph_context", arguments: { query: "Juniper" } },
      app.headers,
    );
    assert.equal(result.body.result?.isError ?? false, false, JSON.stringify(result.body));
    assert.match(JSON.stringify(result.body.result), /overdue/);

    await ok("automation.flow.turnon", { id: flow.id, revision: flow.draftRevision });
    async function runReview() {
      const { run: id } = await ok<{ run: string }>("automation.flow.run", { id: flow.id, mode: "live" });
      await t.waitFor(
        async () => {
          const result = await ok<{ state: string; error?: unknown }>("automation.run.get", { id });
          assert.equal(result.state, "done", JSON.stringify(result.error));
        },
        { timeout: 15_000 },
      );
      return (await ok<{ items: { id: string }[] }>("todos.item.list", { view: "open" })).items.map((item) => item.id);
    }
    const open = await runReview();
    assert.equal(open.length, 2);
    await ok("todos.item.complete", { item: task.id });
    assert.deepEqual(
      await runReview(),
      open.filter((id) => id !== task.id),
    );

    const draft = (expectedRevision: number, mappings: object[]) => ({
      expectedWorkspace: "default",
      expectedRevision,
      action: "draft",
      mappings,
    });
    const mapping = {
      id: "org.Deal",
      source: "Customer",
      kind: "type",
      aliases: ["Pipeline"],
      description: "Deal in CRM",
      states: ["Blocked", "Signed"],
      watchStates: ["Blocked"],
      outside: { connectionId: "missing", recordType: "Opportunity" },
    };
    const describe = () => ok<OntologyDescription>("knowledge.ontology.describe", {});
    await ok("knowledge.ontology.change", draft(0, [mapping]));
    await ok("knowledge.ontology.change", { expectedWorkspace: "default", expectedRevision: 1, action: "publish" });
    assert.equal(
      (await describe()).types.some((type) => type.id === mapping.id),
      false,
    );
    assert.deepEqual((await context({ query: "Pipeline" })).types, []);
    assert.equal(
      (await api.capability("knowledge.ontology.change", draft(2, [mapping, { ...mapping, id: "org.Other" }]), ada))
        .status,
      400,
    );
    assert.equal(
      (await api.capability("knowledge.ontology.change", draft(2, [{ ...mapping, watchStates: ["Unknown"] }]), ada))
        .status,
      400,
    );

    await api.database.accounts.addAdministrator("ada@example.com", Date.now());
    await api.database.accounts.claimAdministrator("ada@example.com", "ada");
    const connection = await ok<{ id: string; version: number }>("automation.admin.connection.create", {
      name: "CRM",
      address: "http://127.0.0.1:9123",
      proof: { kind: "signed" },
      operations: [{ name: "opportunity.get", method: "GET", path: "/opportunities" }],
      users: { everyone: false, people: ["ada"], groups: [] },
      data: { kinds: ["input", "outside"] },
      approval: { firstUse: false },
    });
    const outside = { ...mapping.outside, connectionId: connection.id };
    const reference = {
      ...outside,
      systemName: "CRM",
      recordId: "A123",
      displayLabel: "Evergreen",
      lastSeenStatus: "Blocked",
    };
    const saved = await ok<{ id: string }>("automation.externalRef.upsert", reference);
    await ok("knowledge.ontology.change", draft(2, [{ ...mapping, outside }]));
    const search = () => ok<EntitySearchResult>("knowledge.entity.search", { query: "Evergreen", type: "org.Deal" });
    assert.deepEqual((await search()).entities, []);
    await ok("knowledge.ontology.change", { expectedWorkspace: "default", expectedRevision: 3, action: "publish" });
    const found = (await search()).entities;
    assert.equal(found.length, 1);
    assert.equal(found[0].resource?.id, saved.id);
    await t.waitFor(
      async () => {
        const connected = await context({ entity: found[0].id });
        assert.equal(connected.risks[0]?.reason, "watchState");
        assert.equal(
          connected.entities.some((entity) => entity.resource?.type === "projects.decision"),
          false,
        );
      },
      { timeout: 15_000 },
    );
    const pipeline = await context({ query: "Pipeline" });
    assert.deepEqual(pipeline.types, ["org.Deal"]);
    assert.ok(pipeline.events.includes("automation.externalRef.observed"));
    assert.deepEqual((await context({ starter: "automation.externalRef.observed" })).types, ["org.Deal"]);
    assert.deepEqual((await context({ query: "Evergreen" }, bob)).entities, []);
    assert.equal((await api.capability("knowledge.entity.get", { id: found[0].id }, bob)).status, 404);
    const observed = async (lastSeenStatus: string) => {
      const scope = { kind: "observation", type: mapping.id, state: "Blocked" };
      const saved = await ok<{ id: string; draftRevision: number }>("automation.flow.create", {
        definition: {
          document: {
            dsl: flowDslVersion,
            namespace: "default",
            name: "check-observation",
            version: "1.0.0",
            metadata: { businessScope: scope },
          },
          schedule: {
            on: { one: { with: { type: "automation.externalRef.observed", data: { ...outside, lastSeenStatus } } } },
          },
          do: [{ review: { call: "knowledge.graph.context:1@default", with: { entity: found[0].id } } }],
        },
      });
      return async () => {
        const report = await ok<{ findings: { code: string; severity: string }[] }>("automation.flow.verify", {
          id: saved.id,
          revision: saved.draftRevision,
        });
        return report.findings.filter((finding) => finding.severity === "error").map((finding) => finding.code);
      };
    };
    const checkMapping = await observed("Blocked");
    assert.deepEqual(await checkMapping(), []);
    const changedFilter = await observed("Signed");
    assert.ok((await changedFilter()).includes("business_scope"));
    await ok("automation.externalRef.upsert", { ...reference, lastSeenStatus: "Signed" });
    assert.deepEqual((await context({ entity: found[0].id })).risks, []);
    await ok("automation.admin.connection.update", {
      id: connection.id,
      enabled: false,
      expectedVersion: connection.version,
    });
    assert.equal(
      (await describe()).types.some((type) => type.id === mapping.id),
      false,
    );
    assert.ok((await checkMapping()).includes("business_scope"));
    assert.equal((await api.capability("knowledge.entity.get", { id: found[0].id }, ada)).status, 404);
    assert.deepEqual((await search()).entities, []);

    await t.test("a crowded personal graph checks recent overdue work before undated tasks", async () => {
      const work: string[] = [];
      for (let i = 0; i < 124; i++) {
        const item = await ok<{ id: string }>("todos.item.create", {
          title: "Outstanding delivery " + i,
          ...(i >= 11 && { due: i < 108 ? "2099-03-01" : "2020-03-01" }),
        });
        work.push(item.id);
      }
      await t.waitFor(
        async () => {
          const page = await ok<EntityNeighbourhood>("knowledge.entity.related", {
            type: "Person",
            principal: "ada",
            relations: ["owns"],
            limit: 200,
          });
          const indexed = new Set(page.entities.map((entity) => entity.resource?.id));
          assert.ok(work.every((id) => indexed.has(id)));
        },
        { timeout: 15_000 },
      );
      const personal = await context({});
      assert.equal(personal.sample.truncated, true);
      const selected = personal.risks.filter((risk) => risk.reason === "overdue");
      assert.equal(selected.length, 8);
      assert.deepEqual(
        selected.slice(0, 4).map((risk) => risk.resource.id),
        work.slice(-4).toReversed(),
      );
      for (const risk of selected) {
        assert.ok(work.slice(-16).includes(risk.resource.id));
        assert.ok(personal.entities.some((entity) => entity.id === risk.entity && entity.sources.length));
        assert.ok(personal.relations.some((edge) => edge.type === "owns" && edge.to === risk.entity));
      }
      assert.deepEqual(
        (await context({}, bob)).risks.filter((risk) => risk.reason === "overdue"),
        [],
      );
      const last = work.at(-1)!;
      await ok("todos.item.complete", { item: last });
      assert.ok(!(await context({})).risks.some((risk) => risk.resource.id === last));
    });
  });
