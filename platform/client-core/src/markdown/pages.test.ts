import assert from "node:assert/strict";
import test from "node:test";
import { attachmentText, beginning, READ_SIZE, scrollFrame, split, textReader } from "./pages.ts";

test("attachment reads reuse the head and reject incomplete or changed responses", async () => {
  const data = Buffer.from("abc".repeat(READ_SIZE));
  const first = { offset: 0, size: data.length, content: data.subarray(0, READ_SIZE).toString("base64") };
  const signal = AbortSignal.timeout(5000);
  let calls = 0;
  const source = attachmentText(first, async (offset, length, received) => {
    assert.equal(received, signal);
    const content = data.subarray(offset, offset + length).toString("base64");
    calls++;
    if (calls === 1) return { offset, size: data.length + 1, content };
    if (calls === 2) return { offset: 0, size: data.length, content };
    if (calls === 3) return { offset, size: data.length, content: "" };
    return { offset, size: data.length, content };
  });
  assert.equal((await source.read(0, READ_SIZE, signal)).size, READ_SIZE);
  assert.equal(calls, 0);
  for (let i = 0; i < 3; i++) await assert.rejects(source.read(READ_SIZE, READ_SIZE + 10, signal));
  assert.equal(
    await (await source.read(READ_SIZE, READ_SIZE + 10, signal)).text(),
    data.subarray(READ_SIZE, READ_SIZE + 10).toString(),
  );
});

test("an unconsumed UTF-8 suffix survives cancellation, a short reply and a cold read", async () => {
  const line = "x".repeat(16381) + "\r\n";
  const text = (line.repeat(4) + "ab\u{1F30D}\r\n").repeat(8);
  const source = sourceFor(text);
  const signal = AbortSignal.timeout(5000);
  let received = 0;
  let short = false;
  const reader = textReader(
    {
      size: source.size,
      async read(start, end) {
        if (start === 0 && received) return source.read(start, end);
        assert.equal(start, received);
        if (short) return source.read(start, end - 1);
        received = end;
        return source.read(start, end);
      },
    },
    false,
  );
  await reader.load(0, signal);
  assert.equal(received, READ_SIZE);
  const first = reader.block(0);
  const count = reader.count;
  short = true;
  await assert.rejects(reader.load(count, signal), /Incomplete preview range/);
  await assert.rejects(reader.load(count, AbortSignal.abort()), { name: "AbortError" });
  assert.equal(reader.count, count);
  short = false;
  let result = "";
  for (let row = 0; row < count; row++) result += reader.block(row)!.text;
  while (!reader.done) {
    const from = reader.count;
    await reader.load(from, signal);
    for (let i = from; i < reader.count; i++) result += reader.block(i)!.text;
    if (!reader.done && !reader.block(0)) {
      await reader.load(0, signal);
      assert.deepEqual(reader.block(0), first);
    }
  }
  assert.equal(received, source.size);
  assert.equal(result, text);
});

function sourceFor(text: string) {
  const file = new Blob([text]);
  const reads: number[] = [];
  return {
    reads,
    size: file.size,
    async read(start: number, end: number) {
      reads.push(start);
      assert.ok(end - start <= READ_SIZE);
      return file.slice(start, end);
    },
  };
}

for (const markdown of [true, false]) {
  test(
    (markdown ? "Markdown" : "Text") + " reads past 2 MiB on demand, evicts old windows and restores them",
    async () => {
      const text = "# Begin\r\n\r\n" + "- \u{1F4C4} \u{4E2D}\r\n".repeat(200000) + "# End";
      const source = sourceFor(text);
      const reader = textReader(source, markdown);
      const { signal } = new AbortController();
      assert.deepEqual(source.reads, []);
      let result = "";
      while (!reader.done) {
        const from = reader.count;
        await reader.load(from, signal);
        if (!from) assert.equal(source.reads.length, 1);
        for (let i = from; i < reader.count; i++) {
          const block = reader.block(i)!;
          assert.equal(reader.offset(i), result.length);
          assert.equal(block.literal, !markdown);
          result += block.text;
        }
      }
      assert.equal(result, text);
      assert.equal(source.reads[1], READ_SIZE);
      assert.ok(source.reads.at(-1)! > 2 * 1024 * 1024);
      assert.equal(reader.block(0), undefined);
      await reader.load(0, signal);
      assert.ok(reader.block(0)?.text.startsWith("# Begin"));
      assert.equal(reader.characters, text.length);
    },
  );
}

test("oversized examples stay literal through a range boundary and close on the matching fence", async () => {
  for (const mark of ["~~~", "\x60\x60\x60", "$$"]) {
    const text = "## Intro\n\n" + mark + "\r\n" + "\u{4E2D}".repeat(80000) + "\n# code\n" + mark + "\r\n# End";
    const reader = textReader(sourceFor(text), true);
    let result = "";
    while (!reader.done) {
      const from = reader.count;
      await reader.load(from, AbortSignal.timeout(2000));
      for (let i = from; i < reader.count; i++) {
        const block = reader.block(i)!;
        result += block.text;
        if (block.text.includes("# code")) assert.equal(block.literal, true);
        if (block.text.includes("# End")) assert.equal(block.literal, false);
      }
    }
    assert.equal(result, text);
  }
});

test("empty files, invalid UTF-8, long lines and cancelled reads are bounded", async () => {
  assert.ok(textReader(sourceFor(""), false).done);
  const data = new Uint8Array(READ_SIZE).fill(0x80);
  const { next } = split(data, false, beginning, false);
  assert.ok(next.byte > 0);
  const source = sourceFor("# A\n".repeat(100));
  const reader = textReader(source, true);
  await assert.rejects(reader.load(0, AbortSignal.abort()), { name: "AbortError" });
  assert.equal(reader.count, 0);
});

test("the scrollbar reaches both ends of a log taller than the browser layout limit", () => {
  const height = 600;
  const total = 44_000_000;
  const frame = scrollFrame(20_000_000, 20_003_000, total);
  assert.ok(frame.before + frame.after < 16_000_000);
  assert.equal(frame.logical(0, height), 0);
  assert.equal(frame.logical(frame.before + 17, height), 20_000_017);
  assert.equal(frame.logical(frame.before + 3000 + frame.after - height, height), total - height);
  const end = scrollFrame(total - 3000, total, total);
  assert.equal(end.logical(total - height - end.origin, height), total - height);
});
