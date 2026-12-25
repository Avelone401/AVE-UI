// Single file with all the icons of the interface.
//
// Embedding tens of thousands of small files makes the app very slow to compile, so they are
// packed together. The app reads the pack, see `src/background/ui_icons.rs`.
//
// Layout, all the numbers are little endian u32:
//   magic
//   length of the source, source           where the icons come from, like "react-icons@5.5.0"
//   number of icons (N)
//   N + 1 offsets of the names, names      sorted by their bytes
//   B + 1 offsets of the blocks, blocks    B = ceil(N / ICONS_PER_BLOCK)
// A block is the brotli compressed list of its SVGs, separated by a NUL.

import { promisify } from "node:util";
import { brotliCompress, constants } from "node:zlib";

const MAGIC = "AVEICON1";
const ICONS_PER_BLOCK = 64;

const compress = promisify(brotliCompress);

export async function packIcons(source: string, icons: ReadonlyMap<string, string>): Promise<Buffer> {
  const names = [...icons.keys()].sort((a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b)));

  const blocks: Promise<Buffer>[] = [];
  for (let i = 0; i < names.length; i += ICONS_PER_BLOCK) {
    const svgs = names.slice(i, i + ICONS_PER_BLOCK).map((name) => icons.get(name));
    blocks.push(
      compress(svgs.join("\0"), {
        params: {
          [constants.BROTLI_PARAM_MODE]: constants.BROTLI_MODE_TEXT,
          [constants.BROTLI_PARAM_QUALITY]: 9,
        },
      }),
    );
  }

  return Buffer.concat([
    packSource(source),
    u32(names.length),
    ...withOffsets(names.map((name) => Buffer.from(name))),
    ...withOffsets(await Promise.all(blocks)),
  ]);
}

/** Whether the pack was made from the given source, only its beginning is needed. */
export function isPackOf(source: string, pack: Buffer): boolean {
  const expected = packSource(source);
  return pack.subarray(0, expected.length).equals(expected);
}

function packSource(source: string): Buffer {
  const bytes = Buffer.from(source);
  return Buffer.concat([Buffer.from(MAGIC), u32(bytes.length), bytes]);
}

function withOffsets(parts: Buffer[]): Buffer[] {
  let offset = 0;
  const offsets = [u32(offset)];
  for (const part of parts) {
    offset += part.length;
    offsets.push(u32(offset));
  }
  return [...offsets, ...parts];
}

function u32(value: number): Buffer {
  const buffer = Buffer.alloc(4);
  buffer.writeUInt32LE(value);
  return buffer;
}
