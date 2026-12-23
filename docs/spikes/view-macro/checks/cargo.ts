import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export const root = join(import.meta.dir, "..");
const examples = join(root, "app", "examples");

export type Span = {
  is_primary: boolean;
  line_start: number;
  line_end: number;
  column_start: number;
  column_end: number;
  text: { text: string }[];
};
export type Finding = { example: string; message: string; spans: Span[]; notes: string[] };

type CargoLine = {
  reason: string;
  target: { name: string };
  message: { level: string; message: string; spans: Span[]; children: { message: string }[] };
};

export function writeExamples(files: Record<string, string>): void {
  rmSync(examples, { recursive: true, force: true });
  mkdirSync(examples, { recursive: true });
  for (const [name, source] of Object.entries(files)) {
    writeFileSync(join(examples, `${name}.rs`), source);
  }
}

export function checkExamples(): Finding[] {
  const { stdout, stderr } = Bun.spawnSync(
    ["cargo", "check", "-p", "app", "--examples", "--keep-going", "--message-format=json"],
    { cwd: root },
  );
  const findings = stdout
    .toString()
    .split("\n")
    .filter((line) => line.startsWith("{"))
    .map((line) => JSON.parse(line) as CargoLine)
    .filter((line) => line.reason === "compiler-message" && line.message.level === "error")
    .filter((line) => line.message.spans.length > 0)
    .map(({ target, message }) => ({
      example: target.name,
      message: message.message,
      spans: message.spans.filter((span) => span.is_primary),
      notes: message.children.map((child) => child.message),
    }));
  if (findings.length === 0) {
    throw new Error(`cargo reported no errors at all:\n${stderr.toString().slice(-2000)}`);
  }
  return findings;
}

export function print(line: string): void {
  process.stdout.write(`${line}\n`);
}
