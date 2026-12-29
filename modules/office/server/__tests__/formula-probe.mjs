// Preloaded only by the computation test. Observe the child without sending
// diagnostics over the same IPC channel as prepared Office content.
import { mock } from "node:test";

const report = process.report;
report.excludeNetwork = false;
const original = report.getReport.bind(report);
mock.method(report, "getReport", (error) => {
  const during = report.excludeNetwork;
  queueMicrotask(() => process.stdout.write(`network-exclusion=${during},${report.excludeNetwork}\n`));
  return original(error);
});
