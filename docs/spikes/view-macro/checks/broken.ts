import broken from "./broken.json";
import { checkExamples, print, writeExamples } from "./cargo.ts";

const BEFORE = `#![allow(unused)]
use app::{rt::{Component, View}, view};
struct Post { id: i64, title: String, tags: Vec<String>, meta: Opaque }
struct Opaque;
struct Badge { label: String }
impl Component for Badge { fn view(self) -> View { view! { <b>{self.label}</b> } } }
enum State { Loading, Ready(i32) }
fn page(post: Post, likes: i32, state: State) -> View {
    view! {
        <main class="page">
            <h1>"Title"</h1>
`;
const AFTER = `
            <footer>"end"</footer>
        </main>
    }
}
fn main() {}
`;
const INDENT = " ".repeat(12);
const MARK = "§";
const LINE = BEFORE.split("\n").length;

const templates = Object.entries(broken);
writeExamples(
  Object.fromEntries(
    templates.map(([name, text]) => [name, `${BEFORE}${INDENT}${text.replace(MARK, "")}${AFTER}`]),
  ),
);
const findings = checkExamples();

const counts = { exact: 0, line: 0, missed: 0 };
for (const [name, text] of templates) {
  const column = INDENT.length + [...text.slice(0, text.indexOf(MARK))].length + 1;
  const found = findings.filter((finding) => finding.example === name);
  const spans = found.flatMap((finding) => finding.spans);
  const exact = spans.some((span) => span.line_start === LINE && span.column_start === column);
  const sameLine = spans.some((span) => span.line_start === LINE && span.line_end === LINE);
  const verdict = exact ? "exact" : sameLine ? "line" : "missed";
  counts[verdict]++;
  print(
    `${verdict.padEnd(7)} ${name.padEnd(26)} ${found.length} error(s): ${found[0]?.message ?? "none"}`,
  );
}
print(
  `\n${counts.exact} exact, ${counts.line} on the right line, ${counts.missed} missed of ${templates.length}`,
);
process.exitCode = counts.missed > 0 ? 1 : 0;
