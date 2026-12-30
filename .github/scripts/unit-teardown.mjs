import { writeSync } from "node:fs";
import { after } from "node:test";
import { setTimeout } from "node:timers";

// A file can finish its assertions and still hold a worker open. Give the remaining suite hooks and
// database clients time to close, then fail this file instead of losing the entire shard at 45 minutes.
after(() => {
  setTimeout(() => {
    const resources = [...new Set(process.getActiveResourcesInfo())].join(", ");
    writeSync(2, `Test teardown stalled in ${process.argv[1]}. Active resources: ${resources}\n`);
    process.exit(1);
  }, 120_000).unref();
});
