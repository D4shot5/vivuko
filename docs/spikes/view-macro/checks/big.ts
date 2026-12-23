import { print, root, writeExamples } from "./cargo.ts";

function repeat(count: number, part: (index: number) => string): string {
  return Array.from({ length: count }, (_, index) => part(index)).join("\n        ");
}

function nested(depth: number): string {
  return `${"<div>".repeat(depth)}{likes}${"</div>".repeat(depth)}`;
}

const templates = {
  flat_2000: repeat(2000, (index) => `<p class="a">"t${index}"</p>`),
  mixed_2030: repeat(
    290,
    (index) =>
      `<section id="s${index}"><h2>{&title}</h2><ul>@for x in 0..3 { <li class="x">{x}</li> }</ul><p title=&title>"a"<b>"b"</b><i>{likes}</i></p></section>`,
  ),
  deep_500: nested(500),
  match_arms_1000: `@match likes { ${repeat(1000, (index) => `${index} => { <p>{title.as_str()}</p> }`)} _ => {} }`,
  else_if_400: `@if likes == 0 { <p></p> }${repeat(400, (index) => `else if likes == ${index + 1} { <p>{likes}</p> }`)}`,
};

writeExamples(
  Object.fromEntries(
    Object.entries(templates).map(([name, text]) => [
      name,
      `use app::{rt::View, view};\npub fn page(likes: i32, title: String) -> View {\n    let _ = &title;\n    view! {\n        ${text}\n    }\n}\nfn main() { print!("{}", page(1, "t".into()).0.len()) }\n`,
    ]),
  ),
);
Bun.spawnSync(["cargo", "check", "-p", "app"], { cwd: root });

let failed = 0;
for (const name of Object.keys(templates)) {
  const started = performance.now();
  const check = Bun.spawnSync(["cargo", "check", "-q", "-p", "app", "--example", name], {
    cwd: root,
  });
  const seconds = ((performance.now() - started) / 1000).toFixed(2);
  const run = Bun.spawnSync(["cargo", "run", "-q", "-p", "app", "--example", name], { cwd: root });
  const ok = check.exitCode === 0 && run.exitCode === 0;
  failed += ok ? 0 : 1;
  print(
    `${ok ? "ok  " : "FAIL"} ${name.padEnd(16)} check ${seconds} s, ${run.stdout.toString()} characters of HTML`,
  );
}
process.exitCode = failed > 0 ? 1 : 0;
