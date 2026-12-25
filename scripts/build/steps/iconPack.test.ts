import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, it } from "node:test";
import { brotliDecompressSync } from "node:zlib";

import { isPackOf, packIcons } from "./iconPack.ts";

function readPack(pack: Buffer): { source: string; icons: [string, string][] } {
  let position = 8;
  const u32 = () => pack.readUInt32LE((position += 4) - 4);
  const bytes = (length: number) => pack.subarray(position, position += length);
  const parts = (count: number) => {
    const offsets = Array.from({ length: count + 1 }, u32);
    const data = bytes(offsets[count]!);
    return Array.from({ length: count }, (_, i) => data.subarray(offsets[i], offsets[i + 1]));
  };

  assert.equal(pack.toString("latin1", 0, 8), "AVEICON1");
  const source = bytes(u32()).toString();
  const count = u32();
  const names = parts(count).map(String);
  const svgs = parts(Math.ceil(count / 64)).flatMap((block) => brotliDecompressSync(block).toString().split("\0"));
  assert.equal(position, pack.length);
  assert.equal(svgs.length, count);
  return { source, icons: names.map((name, i) => [name, svgs[i]!]) };
}

/** The icons of `iconPack.fixture.bin`, the tests of the app read the same file. */
const fixture = new Map(
  Array.from({ length: 130 }, (_, i) => [`Icon${i}`, `<svg viewBox="0 0 ${i} ${i}"><path d="M0 0h${i}"/></svg>`]),
);

describe("packIcons", () => {
  it("keeps every icon, sorted by name", async () => {
    const { source, icons } = readPack(await packIcons("icons@1", fixture));
    assert.equal(source, "icons@1");
    assert.deepEqual(icons.map(([name]) => name), [...fixture.keys()].sort());
    assert.deepEqual(new Map(icons), fixture);
  });

  it("can be empty", async () => {
    assert.deepEqual(readPack(await packIcons("", new Map())), { source: "", icons: [] });
  });

  it("knows where its icons come from", async () => {
    const pack = await packIcons("icons@1", new Map([["A", "<svg/>"]]));
    assert.ok(isPackOf("icons@1", pack));
    assert.ok(!isPackOf("icons@2", pack));
    assert.ok(!isPackOf("icons@10", pack));
    assert.ok(!isPackOf("icons@1", Buffer.alloc(0)));
  });

  it("matches the file used to test the app", () => {
    const pack = readFileSync("scripts/build/steps/iconPack.fixture.bin");
    assert.deepEqual(new Map(readPack(pack).icons), fixture);
  });
});
