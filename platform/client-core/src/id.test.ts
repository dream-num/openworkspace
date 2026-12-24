import assert from "node:assert/strict";
import { test } from "node:test";
import { newId } from "./id.ts";

const V4 = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;

test("an id is a version 4 UUID", () => {
  for (let i = 0; i < 200; i++) assert.match(newId(), V4);
});

test("ids differ", () => {
  assert.equal(new Set(Array.from({ length: 500 }, () => newId())).size, 500);
});

// A workspace on a private network address is served over plain HTTP, where the browser defines getRandomValues but not
// randomUUID. The page still names its changes, uploads and documents, so the id comes from the bytes it does have.
test("a page without randomUUID still makes ids", () => {
  const hidden = Object.getOwnPropertyDescriptor(crypto, "randomUUID");
  Object.defineProperty(crypto, "randomUUID", { value: undefined, configurable: true, writable: true });
  try {
    assert.equal(Reflect.get(crypto, "randomUUID"), undefined);
    for (let i = 0; i < 200; i++) assert.match(newId(), V4);
  } finally {
    Reflect.deleteProperty(crypto, "randomUUID");
    if (hidden) Object.defineProperty(crypto, "randomUUID", hidden);
  }
});
