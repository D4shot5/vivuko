import { readFileSync } from "node:fs";
import { join } from "node:path";
import { checkExamples, print, root, writeExamples } from "./cargo.ts";

const COUNT = 400;
const source = readFileSync(join(root, "app", "tests", "templates.rs"), "utf8");
const templates = [...source.matchAll(/view! (\{.*\})\.0/g)].map((match) =>
  (match[1] ?? "").slice(1, -1).trim(),
);
if (templates.length < 20) {
  throw new Error(`found only ${templates.length} templates to damage`);
}

let seed = 42;
function pick(limit: number): number {
  seed = (seed * 1_103_515_245 + 12_345) % 2_147_483_648;
  return seed % limit;
}

function tokens(text: string): string[] {
  return text.match(/"(?:[^"\\]|\\.)*"|[A-Za-z_]\w*|\d+|\s+|./g) ?? [];
}

function balanced(text: string): boolean {
  const open: string[] = [];
  for (const token of tokens(text)) {
    if (token === "(" || token === "{" || token === "[") {
      open.push(token);
    } else if (token === ")" || token === "}" || token === "]") {
      if ("({[".indexOf(open.pop() ?? " ") !== ")}]".indexOf(token)) {
        return false;
      }
    }
  }
  return open.length === 0;
}

function damage(text: string): string {
  const parts = tokens(text);
  const at = pick(parts.length);
  const other = pick(parts.length);
  const kind = pick(3);
  if (kind === 0) {
    parts.splice(at, 1 + pick(2));
  } else if (kind === 1) {
    parts.splice(at, 0, parts[other] ?? "");
  } else {
    [parts[at], parts[other]] = [parts[other] ?? "", parts[at] ?? ""];
  }
  return parts.join("");
}

const damaged = new Set<string>();
while (damaged.size < COUNT) {
  const text = damage(templates[pick(templates.length)] ?? "");
  if (
    balanced(text) &&
    !text.includes("'") &&
    !text.includes("<!--") &&
    !templates.includes(text)
  ) {
    damaged.add(text);
  }
}
const functions = [...damaged].map((text, index) => `fn f${index}() { view! { ${text} }; }`);
writeExamples({
  damaged: `#![allow(unused)]\nuse app::view;\nfn main() {}\n${functions.join("\n")}\n`,
});
const findings = checkExamples();
const panics = findings.filter((finding) => finding.message.includes("panicked"));
for (const { spans, notes } of panics) {
  print(`panic: ${spans[0]?.text[0]?.text ?? ""} ${notes.join(" ")}`);
}
print(`${damaged.size} damaged templates, ${findings.length} errors, ${panics.length} panics`);
process.exitCode = panics.length > 0 ? 1 : 0;
