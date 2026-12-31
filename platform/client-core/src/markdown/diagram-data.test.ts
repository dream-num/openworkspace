import assert from "node:assert/strict";
import test from "node:test";
import { diagramData } from "./diagram-data.ts";

test("Mermaid supports shared nodes, branches, trees and plain text labels without executing directives", () => {
  const flow = diagramData("flowchart TD\nA[Start] --> B{Review}\nB -->|yes| C[Done]\nB -->|no| A");
  assert.equal(flow?.nodes.length, 3);
  assert.equal(flow?.edges[2].label, "no");
  const labeled = diagramData('flowchart TD\nA{"Ready?"} -- all set --> B["Ship"]\nstyle B fill:#00776a,color:#fff');
  assert.equal(labeled?.edges[0].label, "all set");
  assert.equal(labeled?.nodes[1].label, "Ship");
  assert.doesNotMatch(JSON.stringify(labeled), /fill|color/);
  assert.equal(diagramData("flowchart TD\nA -- " + "a".repeat(25) + " --> B"), undefined);
  assert.equal(diagramData("mindmap\n root((Plan))\n   Start\n   End")?.nodes[0].label, "Plan");
  assert.equal(diagramData("flowchart LR\nA --> B\nclick B href 'x'"), undefined);
  assert.equal(diagramData("flowchart LR\n" + "A --> B\n".repeat(1000)), undefined);
});
