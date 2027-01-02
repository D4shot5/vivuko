import { createHash } from "node:crypto";
import { existsSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { cpus } from "node:os";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { otherBuildsRunning, waitUntilCalm } from "../../../../js/rebuild-bench/src/machine.ts";
import { median } from "../../../../js/rebuild-bench/src/report.ts";
import { inTurns } from "../../../../js/rebuild-bench/src/variants.ts";
import {
  EDIT_KINDS,
  EDITED_ROUTE,
  type EditKind,
  editOf,
  type Layout,
  SHARED,
  workspace,
  writeFiles,
  writeFixture,
} from "./fixture.ts";

const WINDOWS = process.platform === "win32";
const START_TIMEOUT_MS = 30_000;
const INCOMPLETE = 2;
const EXTRAS = "app/src/routes/posts/drafts";

type Variant = { name: string; layout: Layout; scans: boolean };

const VARIANTS: Variant[] = [
  { name: "single", layout: "single", scans: true },
  { name: "groups", layout: "groups", scans: false },
  { name: "groups-scan", layout: "groups", scans: true },
];

const { values: options } = parseArgs({
  options: {
    reps: { type: "string", default: "10" },
    minutes: { type: "string", default: "60" },
    only: { type: "string", multiple: true, default: [] },
    out: {
      type: "string",
      default: join(import.meta.dir, "..", "..", "..", "..", "target", "s4"),
    },
  },
});

const out = resolve(options.out);
const reps = Number(options.reps);
if (!Number.isInteger(reps) || reps < 0) {
  throw new Error("--reps takes a whole number, 0 to only build every edit once");
}
const minutes = Number(options.minutes);
if (!(minutes > 0)) {
  throw new Error("--minutes takes a number above 0");
}
const deadline = performance.now() + minutes * 60_000;
const unknown = options.only.filter((name) => !VARIANTS.some((variant) => variant.name === name));
if (unknown.length > 0) {
  throw new Error(`unknown variant ${unknown.join(", ")}`);
}

type Samples = Record<EditKind, number[]>;

type Saved = { name: string; totals: Samples; builds: Samples };

type Bench = {
  variant: Variant;
  root: string;
  target: string;
  bin: string;
  env: Record<string, string | undefined>;
  route: string;
  shared: string;
  flips: number;
  totals: Samples;
  builds: Samples;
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

function noSamples(): Samples {
  return { text: [], logic: [], struct: [], param: [], add: [], shared: [] };
}

const machine = `${rustc("--version")}, ${host}, ${cpus()[0]?.model.trim() ?? "unknown CPU"}`;
const resultFile = join(out, "result.json");
const setup = createHash("sha256")
  .update(machine)
  .update(readFileSync(join(import.meta.dir, "fixture.ts")))
  .digest("hex");

function savedSamples(): Saved[] {
  if (!existsSync(resultFile)) {
    return [];
  }
  const saved = JSON.parse(readFileSync(resultFile, "utf8"));
  return saved.setup === setup ? saved.results : [];
}

const saved = savedSamples();

function save(benches: readonly Bench[]): void {
  const measured = benches.map(({ variant, totals, builds }) => ({
    name: variant.name,
    totals,
    builds,
  }));
  const others = saved.filter(({ name }) => !measured.some((bench) => bench.name === name));
  const results = [...measured, ...others];
  writeFileSync(resultFile, `${JSON.stringify({ machine, setup, ...counts, results }, null, 2)}\n`);
}

const counts = { dropped: 0, waits: 0 };

function removeExtras(root: string): void {
  const folder = join(root, EXTRAS);
  for (const name of existsSync(folder) ? readdirSync(folder) : []) {
    if (name.startsWith("extra")) {
      rmSync(join(folder, name));
    }
  }
}

function prepare(variant: Variant): Bench {
  const root = join(out, variant.name);
  removeExtras(root);
  writeFixture(root, variant.layout);
  const target = join(out, "build", variant.name);
  const earlier = saved.find(({ name }) => name === variant.name);
  return {
    variant,
    root,
    target,
    bin: variant.layout === "single" ? "app" : "dev",
    env: {
      ...process.env,
      CARGO_TARGET_DIR: target,
      ...(WINDOWS ? { CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER: "rust-lld" } : {}),
      ...(variant.scans ? {} : { VIVUKO_LINKS: join(root, "dev", "links.rs") }),
    },
    route: readFileSync(join(root, EDITED_ROUTE), "utf8"),
    shared: readFileSync(join(root, SHARED), "utf8"),
    flips: 0,
    totals: earlier?.totals ?? noSamples(),
    builds: earlier?.builds ?? noSamples(),
  };
}

function run(bench: Bench, command: string[]): string {
  const { exitCode, stderr } = Bun.spawnSync(command, { cwd: bench.root, env: bench.env });
  const text = stderr.toString();
  if (exitCode !== 0) {
    throw new Error(`${bench.variant.name}: ${command.join(" ")} failed:\n${text.slice(-3000)}`);
  }
  return text;
}

function split(bench: Bench): void {
  const tool = join(bench.target, "debug", WINDOWS ? "split.exe" : "split");
  run(bench, [tool, "app", "dev", ...(bench.variant.scans ? ["--scan"] : [])]);
}

function build(bench: Bench): { ms: number; rebuilt: boolean } {
  const started = performance.now();
  if (bench.variant.layout === "groups" && !bench.variant.scans) {
    split(bench);
  }
  const features = WINDOWS ? ["--features", "dynamic"] : [];
  const text = run(bench, ["cargo", "build", "--package", bench.bin, ...features]);
  return { ms: performance.now() - started, rebuilt: /Compiling (app|dev|g_\w+) /.test(text) };
}

function generated(bench: Bench): string {
  const patterns = bench.variant.scans
    ? [[bench.target, "debug/build/{app,g_*}/*/out/*.rs"] as const]
    : [[bench.root, "dev/links.rs"] as const, [bench.root, "dev/crates/*/src/lib.rs"] as const];
  const hash = createHash("sha256");
  for (const [cwd, pattern] of patterns) {
    for (const path of [...new Bun.Glob(pattern).scanSync({ cwd })].sort()) {
      hash.update(path).update(readFileSync(join(cwd, path)));
    }
  }
  return hash.digest("hex");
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

async function firstResponse(bench: Bench, url: string, marker: string): Promise<number> {
  const port = 20_000 + Math.floor(Math.random() * 20_000);
  const started = performance.now();
  const binary = join(bench.target, "debug", WINDOWS ? `${bench.bin}.exe` : bench.bin);
  const app = Bun.spawn([binary], { env: appEnv(bench, port), stdout: "ignore", stderr: "ignore" });
  try {
    while (performance.now() - started < START_TIMEOUT_MS) {
      if (app.exitCode !== null) {
        throw new Error(`${bench.variant.name}: the app exited with ${app.exitCode}`);
      }
      const body = await fetch(`http://127.0.0.1:${port}${url}`).then(
        (response) => response.text(),
        () => undefined,
      );
      if (body === undefined) {
        await Bun.sleep(5);
        continue;
      }
      if (!body.includes(marker)) {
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

let revision = Date.now() % 100_000;

function nextEdit(bench: Bench, kind: EditKind) {
  revision++;
  bench.flips++;
  return editOf(kind, revision, bench.flips % 2 === 1, bench.route, bench.shared);
}

async function sample(
  bench: Bench,
  kind: EditKind,
): Promise<{ total: number; ms: number } | undefined> {
  while (performance.now() < deadline) {
    if ((await waitUntilCalm()) === "gave up") {
      counts.waits++;
      continue;
    }
    const edit = nextEdit(bench, kind);
    const before = generated(bench);
    writeFiles(bench.root, edit.files);
    const { ms, rebuilt } = build(bench);
    if (!rebuilt) {
      throw new Error(`${bench.variant.name}: cargo did not rebuild after the ${kind} edit`);
    }
    if ((generated(bench) !== before) !== edit.regenerates) {
      const found = edit.regenerates ? "stayed the same" : "changed";
      throw new Error(`${bench.variant.name}: the generated code ${found} on a ${kind} edit`);
    }
    const total = ms + (await firstResponse(bench, edit.url, edit.marker));
    if (!otherBuildsRunning()) {
      return { total, ms };
    }
    counts.dropped++;
  }
  return undefined;
}

function cell(values: readonly number[]): string {
  if (values.length === 0) {
    return "-";
  }
  const seconds = (ms: number) => (ms / 1000).toFixed(2);
  const missing = values.length < reps ? `, only ${values.length}` : "";
  return `${seconds(median(values))} (${seconds(Math.min(...values))}-${seconds(Math.max(...values))}${missing})`;
}

function table(benches: readonly Bench[], pick: (bench: Bench) => Samples): string {
  const rows = benches.map(
    (bench) =>
      `| ${bench.variant.name} | ${EDIT_KINDS.map((kind) => cell(pick(bench)[kind])).join(" | ")} |`,
  );
  return [
    `| Variant | ${EDIT_KINDS.join(" | ")} |`,
    `|---|${EDIT_KINDS.map(() => "---|").join("")}`,
    ...rows,
  ].join("\n");
}

const chosen = VARIANTS.filter(
  (variant) => options.only.length === 0 || options.only.includes(variant.name),
);
const benches = chosen.map(prepare);
try {
  for (const bench of benches) {
    if (bench.variant.layout === "groups") {
      run(bench, ["cargo", "build", "--package", "codegen"]);
      split(bench);
      writeFiles(bench.root, new Map([["Cargo.toml", workspace(true)]]));
    }
    build(bench);
    log(`built ${bench.variant.name}`);
  }
  measuring: for (const kind of EDIT_KINDS) {
    if (benches.every((bench) => bench.totals[kind].length >= reps)) {
      continue;
    }
    for (const bench of benches) {
      writeFiles(bench.root, nextEdit(bench, kind).files);
      build(bench);
    }
    for (let round = 0; round < reps; round++) {
      for (const bench of inTurns(benches, round)) {
        if (bench.totals[kind].length > round) {
          continue;
        }
        const measured = await sample(bench, kind);
        if (measured === undefined) {
          break measuring;
        }
        bench.totals[kind].push(measured.total);
        bench.builds[kind].push(measured.ms);
        save(benches);
      }
      log(`${kind} ${round + 1}/${reps}, dropped ${counts.dropped}, waits ${counts.waits}`);
    }
  }
} finally {
  for (const bench of benches) {
    writeFileSync(join(bench.root, EDITED_ROUTE), bench.route);
    writeFileSync(join(bench.root, SHARED), bench.shared);
    removeExtras(bench.root);
  }
}

const complete = benches.every((bench) =>
  EDIT_KINDS.every((kind) => bench.totals[kind].length >= reps),
);
save(benches);
process.stdout.write(
  `${machine}\nSeconds from saving the file to the first response: median of ${reps} (min-max)\n\n${table(benches, (bench) => bench.totals)}\n\nSeconds for the build alone\n\n${table(benches, (bench) => bench.builds)}\n\nThis run dropped ${counts.dropped} samples because another build was running, and waited 3 minutes for an idle CPU ${counts.waits} times. ${complete ? "Every sample is in." : `Not complete after ${minutes} minutes: run it again to go on.`}\n`,
);
process.exitCode = complete ? 0 : INCOMPLETE;
