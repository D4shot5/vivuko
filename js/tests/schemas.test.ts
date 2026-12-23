import { describe, expect, test } from "bun:test";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { extname, join } from "node:path";
import Ajv2020 from "ajv/dist/2020";

const root = join(import.meta.dir, "..", "..");
const schemaDir = join(root, "schemas");
const fixtureDir = join(schemaDir, "fixtures");
const idBase = "https://github.com/D4shot5/vivuko/schemas/";

const bugFiles = readdirSync(join(root, "docs", "bugs"))
  .filter((name) => name.endsWith(".toml"))
  .map((name) => `docs/bugs/${name}`);

const taskFiles = [...new Bun.Glob("tasks/*/*.toml").scanSync({ cwd: root })];

const repoFiles: Record<string, string[]> = {
  "bug.v1": bugFiles,
  "exceptions.v1": [".vivuko/guard/exceptions.toml"],
  "rules.v1": [".vivuko/guard/rules.toml"],
  "task.v1": taskFiles,
  "tools.v1": [".vivuko/guard/tools.toml"],
  "unsafe.v1": ["supply-chain/unsafe.json"],
};

type SchemaFile = { $id: string; title: string };

function parse(path: string): unknown {
  const text = readFileSync(path, "utf8");
  return extname(path) === ".toml" ? Bun.TOML.parse(text) : JSON.parse(text);
}

function filesIn(dir: string): string[] {
  return existsSync(dir) ? readdirSync(dir).map((name) => join(dir, name)) : [];
}

const names = readdirSync(schemaDir)
  .filter((name) => name.endsWith(".json"))
  .map((name) => name.slice(0, -".json".length))
  .sort();

const ajv = new Ajv2020({ strict: true, allErrors: true });

test("a frozen schema never changes", () => {
  const lines = readFileSync(join(schemaDir, "frozen.sha256"), "utf8").trim().split("\n");
  expect(lines.length).toBeGreaterThan(0);
  for (const line of lines) {
    const [hash = "", file = ""] = line.split("  ");
    const now = new Bun.CryptoHasher("sha256")
      .update(readFileSync(join(schemaDir, file)))
      .digest("hex");
    expect({ file, hash: now }).toEqual({ file, hash });
  }
});

test("every fixture folder belongs to a schema", () => {
  const orphans = readdirSync(fixtureDir).filter((name) => !names.includes(name));
  expect(orphans).toEqual([]);
});

for (const name of names) {
  describe(name, () => {
    const schema = parse(join(schemaDir, `${name}.json`)) as SchemaFile;
    const valid = [
      ...filesIn(join(fixtureDir, name, "valid")),
      ...(repoFiles[name] ?? []).map((file) => join(root, file)),
    ];
    const invalid = filesIn(join(fixtureDir, name, "invalid"));

    test("id and title follow the file name", () => {
      const format = name.slice(0, -".v1".length);
      expect([schema.$id, schema.title]).toEqual([`${idBase}${name}.json`, `vivuko.${format}/1`]);
    });

    test("has valid and invalid cases", () => {
      expect(valid.length).toBeGreaterThan(0);
      expect(invalid.length).toBeGreaterThan(0);
    });

    test("compiles in ajv strict mode", () => {
      expect(() => ajv.compile(schema)).not.toThrow();
    });

    test("accepts every valid fixture and repository file", () => {
      const validate = ajv.compile(schema);
      for (const file of valid) {
        validate(parse(file));
        expect({ file, errors: validate.errors ?? [] }).toEqual({ file, errors: [] });
      }
    });

    test("rejects every invalid fixture", () => {
      const validate = ajv.compile(schema);
      for (const file of invalid) {
        expect({ file, valid: validate(parse(file)) }).toEqual({ file, valid: false });
      }
    });
  });
}
