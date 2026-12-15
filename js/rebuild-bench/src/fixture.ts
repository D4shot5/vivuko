import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

export const ROUTES = 50;
export const GROUPS = 5;
export const EDITED_ROUTE = 25;

export type Layout = "single" | "split";
export type EditKind = "text" | "logic" | "struct";
export const EDIT_KINDS: readonly EditKind[] = ["text", "logic", "struct"];

const SOURCE = join(import.meta.dir, "..", "fixture");
const COPIED = [
  "Cargo.toml",
  "fw/Cargo.toml",
  "fw/src/lib.rs",
  "fw-dylib/Cargo.toml",
  "fw-dylib/src/lib.rs",
  "app/Cargo.toml",
  "app/src/main.rs",
];

function range(start: number, length: number): number[] {
  return Array.from({ length }, (_, index) => start + index);
}

function groupOf(route: number): number {
  return Math.floor(route / (ROUTES / GROUPS));
}

function routerOf(modules: string[]): string {
  const merges = modules.map((name) => `        .merge(${name}::router())\n`).join("");
  return `pub fn router() -> fw::axum::Router<fw::Db> {\n    fw::axum::Router::new()\n${merges}}\n`;
}

function routeModules(routes: number[]): string {
  const names = routes.map((route) => `r${route}`);
  return `${names.map((name) => `mod ${name};\n`).join("")}${routerOf(names)}`;
}

function replaceOnce(text: string, from: string, to: string): string {
  if (text.split(from).length !== 2) {
    throw new Error(`expected exactly one match for: ${from}`);
  }
  return text.replace(from, () => to);
}

export function editedRoutePath(layout: Layout): string {
  const file = `r${EDITED_ROUTE}.rs`;
  return layout === "split" ? `g${groupOf(EDITED_ROUTE)}/src/${file}` : `app/src/routes/${file}`;
}

export function fixtureFiles(layout: Layout): Map<string, string> {
  const files = new Map(
    COPIED.map((path) => [path, readFileSync(join(SOURCE, path), "utf8")] as const),
  );
  const route = readFileSync(join(SOURCE, "route.rs"), "utf8");
  const routeSource = (id: number) => route.replaceAll("__ID__", String(id));
  if (layout === "single") {
    const routes = range(0, ROUTES);
    for (const id of routes) {
      files.set(`app/src/routes/r${id}.rs`, routeSource(id));
    }
    files.set("app/src/routes/mod.rs", routeModules(routes));
    return files;
  }
  const groups = range(0, GROUPS).map((group) => `g${group}`);
  const size = ROUTES / GROUPS;
  for (const [index, name] of groups.entries()) {
    const routes = range(index * size, size);
    for (const id of routes) {
      files.set(`${name}/src/r${id}.rs`, routeSource(id));
    }
    files.set(`${name}/src/lib.rs`, routeModules(routes));
    files.set(
      `${name}/Cargo.toml`,
      `[package]\nname = "${name}"\nversion = "0.0.0"\nedition = "2024"\n\n[dependencies]\nfw = { path = "../fw" }\n`,
    );
  }
  files.set("app/src/routes/mod.rs", routerOf(groups));
  const members = groups.map((name) => `, "${name}"`).join("");
  files.set("Cargo.toml", replaceOnce(files.get("Cargo.toml") ?? "", `"app"]`, `"app"${members}]`));
  const dependencies = groups.map((name) => `${name} = { path = "../${name}" }\n`).join("");
  files.set("app/Cargo.toml", `${files.get("app/Cargo.toml") ?? ""}${dependencies}`);
  return files;
}

export function writeFixture(root: string, layout: Layout): void {
  const lock = join(root, "Cargo.lock");
  if (!existsSync(lock)) {
    mkdirSync(root, { recursive: true });
    writeFileSync(lock, readFileSync(join(SOURCE, "Cargo.lock")));
  }
  for (const [path, text] of fixtureFiles(layout)) {
    const target = join(root, path);
    if (existsSync(target) && readFileSync(target, "utf8") === text) {
      continue;
    }
    mkdirSync(dirname(target), { recursive: true });
    writeFileSync(target, text);
  }
}

export function applyEdit(route: string, kind: EditKind, revision: number): string {
  const marked = replaceOnce(route, "MARK-0-", `MARK-${revision}-`);
  switch (kind) {
    case "text":
      return marked;
    case "logic":
      return replaceOnce(
        replaceOnce(
          marked,
          "let n: u64 = 0;",
          `let n: u64 = (0..${revision}u64).map(|x| x * x).sum();`,
        ),
        "unwrap_or(1)",
        `unwrap_or(${(revision % 7) + 2})`,
      );
    case "struct":
      return replaceOnce(
        replaceOnce(
          marked,
          "    pub likes: i64,\n",
          `    pub likes: i64,\n    #[serde(default)]\n    pub f${revision}: Option<u32>,\n`,
        ),
        `likes: row.try_get("likes")?,\n`,
        `likes: row.try_get("likes")?,\n        f${revision}: None,\n`,
      );
  }
}
