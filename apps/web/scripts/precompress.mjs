// Writes .br and .gz next to each compressible static file so the host can send them
// without compressing per request. Usage: node scripts/precompress.mjs <dir> [<dir> ...]
import { readdir, readFile, stat, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { brotliCompressSync, constants, gzipSync } from "node:zlib";

const EXT = /\.(js|mjs|css|html|json|svg|glb|gltf|wasm|txt|map)$/i;
const MIN_BYTES = 1024;

async function* files(dir) {
  for (const e of await readdir(dir, { withFileTypes: true })) {
    const p = join(dir, e.name);
    if (e.isDirectory()) yield* files(p);
    else if (EXT.test(e.name)) yield p;
  }
}

let before = 0;
let after = 0;
for (const dir of process.argv.slice(2)) {
  for await (const file of files(dir)) {
    if ((await stat(file)).size < MIN_BYTES) continue;
    const data = await readFile(file);
    const br = brotliCompressSync(data, {
      params: { [constants.BROTLI_PARAM_QUALITY]: 11, [constants.BROTLI_PARAM_SIZE_HINT]: data.length },
    });
    const gz = gzipSync(data, { level: 9 });
    // Keep a variant only when it saves something; the host falls back to the original.
    if (br.length < data.length) await writeFile(`${file}.br`, br);
    if (gz.length < data.length) await writeFile(`${file}.gz`, gz);
    before += data.length;
    after += Math.min(br.length, data.length);
  }
}
console.log(`precompressed ${(before / 1048576).toFixed(1)} MB -> ${(after / 1048576).toFixed(1)} MB (brotli)`);
