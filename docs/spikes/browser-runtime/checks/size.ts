import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";
import { rolldown } from "rolldown";

const LIMIT = 2048;
const ENTRIES = ["v02", "v02-one-file", "v03", "v03-one-file"];
const root = fileURLToPath(new URL("..", import.meta.url));

export async function bundle(entry: string): Promise<{ file: string; bytes: number }[]> {
  const build = await rolldown({ input: `${root}entries/${entry}.ts`, external: /^\/_assets\// });
  const { output } = await build.write({
    dir: `${root}dist/${entry}`,
    minify: true,
    entryFileNames: "[name].js",
    chunkFileNames: "[name].js",
  });
  return output
    .filter((file) => file.type === "chunk")
    .map(({ fileName, code }) => ({ file: fileName, bytes: gzipSync(code, { level: 9 }).length }));
}

if (import.meta.main) {
  for (const entry of ENTRIES) {
    const files = await bundle(entry);
    const first = files.find(({ file }) => file === `${entry}.js`)?.bytes ?? 0;
    const later = files.filter(({ file }) => file !== `${entry}.js`);
    const list = later.map(({ file, bytes }) => `${file} ${bytes}`).join(", ");
    process.stdout.write(
      `${entry.padEnd(13)} ${first} of ${LIMIT} bytes ${first <= LIMIT ? "ok  " : "OVER"} on demand: ${list}\n`,
    );
  }
}
