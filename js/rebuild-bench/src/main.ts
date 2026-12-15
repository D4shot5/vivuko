import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { cpus } from "node:os";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { DLL_EXPORT_LIMIT, dllExports } from "./dll.ts";
import { applyEdit, EDIT_KINDS, EDITED_ROUTE, editedRoutePath, writeFixture } from "./fixture.ts";
import { otherBuildsRunning, waitUntilCalm } from "./machine.ts";
import { type Result, table } from "./report.ts";
import { inTurns, type Variant, variantsFor } from "./variants.ts";

const WINDOWS = process.platform === "win32";
const ATTEMPTS = 6;
const START_TIMEOUT_MS = 30_000;

const { values: options } = parseArgs({
  options: {
    reps: { type: "string", default: "10" },
    only: { type: "string", multiple: true, default: [] },
    full: { type: "boolean", default: false },
    out: {
      type: "string",
      default: join(import.meta.dir, "..", "..", "..", "target", "rebuild-bench"),
    },
  },
});

const out = resolve(options.out);
const reps = Number(options.reps);
if (!Number.isInteger(reps) || reps < 1) {
  throw new Error("--reps takes a whole number above 0");
}

type Bench = {
  variant: Variant;
  root: string;
  target: string;
  env: Record<string, string | undefined>;
  route: string;
  original: string;
  result: Result;
};

function log(line: string): void {
  process.stderr.write(`${line}\n`);
}

function rustc(...args: string[]): string {
  return Bun.spawnSync(["rustc", ...args], { cwd: import.meta.dir })
    .stdout.toString()
    .trim();
}

const host = /host: (\S+)/.exec(rustc("-vV"))?.[1] ?? "";
const sysroot = rustc("--print", "sysroot");

function prepare(variant: Variant): Bench {
  const root = join(out, variant.layout);
  writeFixture(root, variant.layout);
  const target = join(out, "build", options.full ? `${variant.name}-full` : variant.name);
  const route = join(root, editedRoutePath(variant.layout));
  return {
    variant,
    root,
    target,
    env: { ...process.env, ...variant.env, CARGO_TARGET_DIR: target },
    route,
    original: readFileSync(route, "utf8"),
    result: { name: variant.name, samples: { text: [], logic: [], struct: [] } },
  };
}

function build(bench: Bench): { ms: number; rebuilt: boolean } {
  const features = [...(bench.variant.dylib ? ["dynamic"] : []), ...(options.full ? ["full"] : [])];
  const started = performance.now();
  const { exitCode, stderr } = Bun.spawnSync(
    ["cargo", "build", "--package", "app", "--features", features.join(",")],
    { cwd: bench.root, env: bench.env },
  );
  const ms = performance.now() - started;
  const text = stderr.toString();
  if (exitCode !== 0) {
    throw new Error(`${bench.variant.name} does not build:\n${text.slice(-3000)}`);
  }
  return { ms, rebuilt: /Compiling (app|g\d+) /.test(text) };
}

function appEnv(bench: Bench, port: number): Record<string, string | undefined> {
  const wanted = WINDOWS
    ? "PATH"
    : process.platform === "darwin"
      ? "DYLD_FALLBACK_LIBRARY_PATH"
      : "LD_LIBRARY_PATH";
  const key = Object.keys(bench.env).find((name) => name.toUpperCase() === wanted) ?? wanted;
  const debug = join(bench.target, "debug");
  const libraries = [
    debug,
    join(debug, "deps"),
    join(sysroot, WINDOWS ? "bin" : "lib"),
    join(sysroot, "lib", "rustlib", host, "lib"),
    bench.env[key] ?? "",
  ];
  return { ...bench.env, PORT: String(port), [key]: libraries.join(WINDOWS ? ";" : ":") };
}

async function firstResponse(bench: Bench, marker: string): Promise<number> {
  const port = 20_000 + Math.floor(Math.random() * 20_000);
  const started = performance.now();
  const app = Bun.spawn([join(bench.target, "debug", WINDOWS ? "app.exe" : "app")], {
    env: appEnv(bench, port),
    stdout: "ignore",
    stderr: "ignore",
  });
  try {
    while (performance.now() - started < START_TIMEOUT_MS) {
      if (app.exitCode !== null) {
        throw new Error(`${bench.variant.name}: the app exited with ${app.exitCode}`);
      }
      const body = await fetch(`http://127.0.0.1:${port}/r${EDITED_ROUTE}-mark`).then(
        (response) => response.text(),
        () => undefined,
      );
      if (body === undefined) {
        await Bun.sleep(5);
        continue;
      }
      if (!body.startsWith(marker)) {
        throw new Error(`${bench.variant.name} answered ${body}, expected ${marker}`);
      }
      return performance.now() - started;
    }
    throw new Error(`${bench.variant.name}: no answer within ${START_TIMEOUT_MS} ms`);
  } finally {
    app.kill();
    await app.exited;
  }
}

const counts = { dropped: 0, gaveUp: 0 };
let revision = Date.now() % 100_000;

async function sample(bench: Bench, kind: (typeof EDIT_KINDS)[number]): Promise<number> {
  for (let attempt = 0; attempt < ATTEMPTS; attempt++) {
    if ((await waitUntilCalm()) === "gave up") {
      counts.gaveUp++;
    }
    revision++;
    writeFileSync(bench.route, applyEdit(bench.original, kind, revision));
    const { ms, rebuilt } = build(bench);
    if (!rebuilt) {
      throw new Error(`${bench.variant.name}: cargo did not rebuild the edited route`);
    }
    const total = ms + (await firstResponse(bench, `MARK-${revision}-`));
    if (!otherBuildsRunning()) {
      return total;
    }
    counts.dropped++;
  }
  throw new Error("other Rust builds keep running on this machine");
}

const benches = variantsFor(process.platform, options.only).map(prepare);
try {
  for (const bench of benches) {
    build(bench);
    log(`built ${bench.variant.name}`);
    const dll = join(bench.target, "debug", "fw_dylib.dll");
    if (existsSync(dll)) {
      log(`  ${dllExports(readFileSync(dll))} of ${DLL_EXPORT_LIMIT} DLL exports`);
    }
  }
  for (const kind of EDIT_KINDS) {
    for (const bench of benches) {
      revision++;
      writeFileSync(bench.route, applyEdit(bench.original, kind, revision));
      build(bench);
    }
    for (let round = 0; round < reps; round++) {
      for (const bench of inTurns(benches, round)) {
        bench.result.samples[kind].push(await sample(bench, kind));
      }
      log(`${kind} ${round + 1}/${reps}`);
    }
  }
} finally {
  for (const bench of benches) {
    writeFileSync(bench.route, bench.original);
  }
}

const results = benches.map((bench) => bench.result);
const machine = `${rustc("--version")}, ${host}, ${cpus()[0]?.model.trim() ?? "unknown CPU"}`;
writeFileSync(
  join(out, "result.json"),
  `${JSON.stringify({ machine, full: options.full, reps, ...counts, results }, null, 2)}\n`,
);
process.stdout.write(
  `${machine}\nSeconds from saving the file to the first response: median of ${reps} (min-max)\n\n${table(results)}\n\nDropped samples: ${counts.dropped}. Gave up waiting for an idle CPU: ${counts.gaveUp}.\n`,
);
