import { cp, mkdir, rm } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const source = fileURLToPath(new URL("../node_modules/pdfjs-dist/", import.meta.url));
const target = fileURLToPath(new URL("../public/pdfjs/", import.meta.url));

await rm(target, { recursive: true, force: true });
await mkdir(target, { recursive: true });
for (const dir of ["cmaps", "standard_fonts", "wasm"]) {
  await cp(join(source, dir), join(target, dir), { recursive: true });
}
