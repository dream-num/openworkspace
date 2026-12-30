import assert from "node:assert/strict";
import { test } from "node:test";
import { serverValue } from "./server-value.ts";

type View = { a: number; b: number };
function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((yes, no) => {
    resolve = yes;
    reject = no;
  });
  return { promise, resolve, reject };
}
const settled = () => new Promise((resolve) => setImmediate(resolve));

test("a change shows at once, and goes back alone when the server refuses it", async () => {
  let kept: View = { a: 0, b: 0 };
  const answers = [deferred<void>(), deferred<void>()];
  let sent = 0;
  const value = serverValue<View, Partial<View>>({
    load: async () => kept,
    send: async (change) => {
      await answers[sent++].promise;
      return (kept = { ...kept, ...change });
    },
    apply: (view, change) => ({ ...view, ...change }),
  });
  await value.refresh();
  const first = value.change({ a: 1 });
  const second = value.change({ b: 2 });
  assert.deepEqual(value.shown(), { a: 1, b: 2 });
  await settled();
  assert.equal(sent, 1, "the second change waits for the first");
  answers[0].reject(new Error("refused"));
  await assert.rejects(first, /refused/);
  assert.deepEqual(value.shown(), { a: 0, b: 2 });
  answers[1].resolve();
  await second;
  await settled();
  assert.deepEqual(value.shown(), { a: 0, b: 2 });
});

test("an answer asked for before a change never replaces it", async () => {
  const slow = deferred<View>();
  let loads = 0;
  const value = serverValue<View, Partial<View>>({
    first: { a: 0, b: 0 },
    load: () => {
      loads++;
      return slow.promise;
    },
    send: async (change) => ({ a: 0, b: 0, ...change }),
    apply: (view, change) => ({ ...view, ...change }),
  });
  const refreshing = value.refresh();
  assert.equal(value.refresh(), refreshing, "two listeners of one event ask once");
  await settled();
  await value.change({ a: 5 });
  slow.resolve({ a: 0, b: 0 });
  await refreshing;
  assert.equal(loads, 1);
  assert.deepEqual(value.shown(), { a: 5, b: 0 });
});

test("a value that changed elsewhere while a change was on its way is asked for again", async () => {
  const answer = deferred<View>();
  const value = serverValue<View, Partial<View>>({
    first: { a: 0, b: 0 },
    load: async () => ({ a: 1, b: 9 }),
    send: () => answer.promise,
    apply: (view, change) => ({ ...view, ...change }),
  });
  const heard: (View | undefined)[] = [];
  const stop = value.listen(() => heard.push(value.shown()));
  const changing = value.change({ a: 1 });
  await value.refresh();
  assert.deepEqual(value.shown(), { a: 1, b: 0 });
  answer.resolve({ a: 1, b: 0 });
  await changing;
  await settled();
  assert.deepEqual(value.shown(), { a: 1, b: 9 });
  stop();
  assert.deepEqual(heard.at(-1), { a: 1, b: 9 });
});
