import { cpus } from "node:os";

const BUILD_TOOLS = /^(cargo|rustc|link|rust-lld|lld-link|ld\.lld)(\.exe)?$/i;
const IDLE_BELOW = 0.12;
const GIVE_UP_AFTER_MS = 180_000;

function processNames(): string[] {
  const windows = process.platform === "win32";
  const command = windows ? ["tasklist", "/nh"] : ["ps", "-A", "-o", "comm="];
  const listing = Bun.spawnSync(command).stdout.toString().split("\n");
  return listing.map((line) =>
    windows ? (line.split(/\s+/)[0] ?? "") : (line.trim().split("/").at(-1) ?? ""),
  );
}

export function otherBuildsRunning(): boolean {
  return processNames().some((name) => BUILD_TOOLS.test(name));
}

async function cpuLoad(): Promise<number> {
  const snapshot = () =>
    cpus().reduce(
      (sum, { times }) => ({
        idle: sum.idle + times.idle,
        total: sum.total + times.user + times.nice + times.sys + times.idle + times.irq,
      }),
      { idle: 0, total: 0 },
    );
  const before = snapshot();
  await Bun.sleep(700);
  const after = snapshot();
  return 1 - (after.idle - before.idle) / (after.total - before.total);
}

export async function waitUntilCalm(): Promise<"calm" | "gave up"> {
  const started = performance.now();
  while (performance.now() - started < GIVE_UP_AFTER_MS) {
    if (!otherBuildsRunning() && (await cpuLoad()) < IDLE_BELOW) {
      return "calm";
    }
    await Bun.sleep(500);
  }
  return "gave up";
}
