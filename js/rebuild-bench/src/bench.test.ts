import { afterEach, expect, test } from "bun:test";
import { mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { dllExports } from "./dll.ts";
import { applyEdit, EDIT_KINDS, editedRoutePath, fixtureFiles, writeFixture } from "./fixture.ts";
import { median, table } from "./report.ts";
import { inTurns, variantsFor } from "./variants.ts";

const dirs: string[] = [];

function tempDir(): string {
  const dir = mkdtempSync(join(tmpdir(), "rebuild-bench-"));
  dirs.push(dir);
  return dir;
}

afterEach(() => {
  for (const dir of dirs.splice(0)) {
    rmSync(dir, { recursive: true, force: true });
  }
});

function editedRoute(): string {
  return fixtureFiles("single").get(editedRoutePath("single")) ?? "";
}

test("both layouts hold the same 50 routes", () => {
  const routes = (layout: "single" | "split") =>
    [...fixtureFiles(layout)]
      .filter(([path]) => /\/r\d+\.rs$/.test(path))
      .map(([path, text]) => `${path.split("/").at(-1)}\n${text}`)
      .sort();
  expect(routes("single")).toHaveLength(50);
  expect(routes("split")).toEqual(routes("single"));
});

test("the split layout wires every group into the workspace and the app", () => {
  const files = fixtureFiles("split");
  expect(files.get("Cargo.toml")).toContain(
    `members = ["fw", "fw-dylib", "app", "g0", "g1", "g2", "g3", "g4"]`,
  );
  expect(files.get("app/Cargo.toml")).toContain(`g4 = { path = "../g4" }`);
  expect(files.get("app/src/routes/mod.rs")).toContain(".merge(g4::router())");
  expect(files.get("g2/src/lib.rs")).toContain("mod r25;");
  expect(files.has(editedRoutePath("split"))).toBe(true);
});

test("no placeholder is left in a generated route", () => {
  expect(editedRoute()).toContain("pub struct Item25");
  expect(editedRoute()).not.toContain("__ID__");
});

test("every edit changes the marker, and each kind changes what it says", () => {
  for (const kind of EDIT_KINDS) {
    expect(applyEdit(editedRoute(), kind, 41)).toContain("MARK-41-");
  }
  expect(applyEdit(editedRoute(), "text", 41)).toBe(editedRoute().replace("MARK-0-", "MARK-41-"));
  expect(applyEdit(editedRoute(), "logic", 41)).toContain("(0..41u64)");
  expect(applyEdit(editedRoute(), "struct", 41)).toContain("pub f41: Option<u32>,");
  expect(applyEdit(editedRoute(), "struct", 41)).toContain("f41: None,");
});

test("an edit refuses a route that was already edited", () => {
  const edited = applyEdit(editedRoute(), "text", 41);
  expect(() => applyEdit(edited, "text", 42)).toThrow("exactly one match");
});

test("writing the fixture again repairs an edited file and leaves the others alone", () => {
  const root = tempDir();
  writeFixture(root, "single");
  const edited = join(root, editedRoutePath("single"));
  const untouched = join(root, "fw/src/lib.rs");
  const before = statSync(untouched).mtimeMs;
  writeFileSync(edited, "broken");
  writeFixture(root, "single");
  expect(readFileSync(edited, "utf8")).toBe(editedRoute());
  expect(statSync(untouched).mtimeMs).toBe(before);
  expect(readFileSync(join(root, "Cargo.lock"), "utf8")).toContain(`name = "axum"`);
});

test("variants depend on the platform and can be picked by name", () => {
  const names = (platform: string) => variantsFor(platform, []).map(({ name }) => name);
  expect(names("win32")).toContain("split-dylib-lld");
  expect(names("linux")).not.toContain("split-dylib-lld");
  expect(variantsFor("linux", ["dylib"])).toHaveLength(1);
  expect(() => variantsFor("linux", ["dylib-lld"])).toThrow("unknown variant dylib-lld");
});

test("variants take turns going first", () => {
  expect(inTurns(["a", "b", "c"], 0)).toEqual(["a", "b", "c"]);
  expect(inTurns(["a", "b", "c"], 4)).toEqual(["b", "c", "a"]);
  expect(inTurns([], 3)).toEqual([]);
});

test("the report shows median, minimum and maximum in seconds", () => {
  expect(median([3, 1, 2])).toBe(2);
  expect(median([4, 1, 3, 2])).toBe(2.5);
  expect(() => median([])).toThrow("no values");
  const samples = { text: [1000, 3000, 2000], logic: [1500], struct: [4000, 5000] };
  expect(table([{ name: "static", samples }])).toBe(
    [
      "| Variant | text | logic | struct |",
      "|---|---|---|---|",
      "| static | 2.00 (1.00-3.00) | 1.50 (1.50-1.50) | 4.50 (4.00-5.00) |",
    ].join("\n"),
  );
});

test("the export count is read from the DLL's export table", () => {
  const file = new Uint8Array(0x400);
  const view = new DataView(file.buffer);
  view.setUint32(0x3c, 0x80, true);
  view.setUint16(0x80 + 6, 1, true);
  view.setUint16(0x80 + 20, 240, true);
  view.setUint32(0x98 + 112, 0x1010, true);
  const section = 0x98 + 240;
  view.setUint32(section + 12, 0x1000, true);
  view.setUint32(section + 16, 0x200, true);
  view.setUint32(section + 20, 0x200, true);
  view.setUint32(0x210 + 20, 32_331, true);
  expect(dllExports(file)).toBe(32_331);
  view.setUint32(0x98 + 112, 0x9000, true);
  expect(() => dllExports(file)).toThrow("no export table");
});
