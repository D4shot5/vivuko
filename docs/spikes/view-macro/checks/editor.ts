import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { print, root, writeExamples } from "./cargo.ts";
import completions from "./completion.json";

const SOURCE = `use app::{rt::{Component, View}, view};
pub struct Post { pub title: String, pub likes: i64 }
pub struct Badge { pub label: String }
impl Component for Badge { fn view(self) -> View { view! { <b>{self.label}</b> } } }
fn page(post: Post, opt: Option<i32>) -> View {
    view! {
        <main class="page" id=post.likes>
            <h1>{&post.ti§title§tle}</h1>
            @if let Some(§i32§value) = opt { <p>{value}</p> }
            @for letter in post.title.ch§chars§ars() { <i>{letter.to_string()}</i> }
            @match post.likes { n if n§i64§ > 2 => { "a" } _ => { "b" } }
            <Bad§Badge§ge lab§label§el="x" />
        </main>
    }
}
`;
const END = "fn main() {}\n";

type Position = { line: number; character: number };
type Message = {
  id?: number;
  method?: string;
  params?: { quiescent?: boolean; items?: unknown[] };
  result?: unknown;
};

const parts = SOURCE.split("§");
const base = parts.filter((_, index) => index % 2 === 0).join("");
const hovers = parts
  .map((expect, index) => ({
    expect,
    offset: parts.filter((_, at) => at < index && at % 2 === 0).join("").length,
  }))
  .filter((_, index) => index % 2 === 1);

writeExamples({ editor: base + END });
const uri = pathToFileURL(join(root, "app", "examples", "editor.rs")).href;
const server = Bun.spawn(["rust-analyzer"], {
  cwd: root,
  stdin: "pipe",
  stdout: "pipe",
  stderr: "ignore",
});

const waiting = new Map<number, (message: Message) => void>();
let nextId = 0;
let idle = false;

function send(message: object): void {
  const body = JSON.stringify({ jsonrpc: "2.0", ...message });
  server.stdin.write(`Content-Length: ${Buffer.byteLength(body)}\r\n\r\n${body}`);
  server.stdin.flush();
}

function request(method: string, params: object): Promise<Message> {
  nextId++;
  const id = nextId;
  return new Promise((resolve) => {
    waiting.set(id, resolve);
    send({ id, method, params });
  });
}

function receive(message: Message): void {
  if (message.method === "experimental/serverStatus") {
    idle = message.params?.quiescent === true;
  }
  if (message.id === undefined) {
    return;
  }
  if (message.method !== undefined) {
    send({ id: message.id, result: message.params?.items?.map(() => null) ?? null });
    return;
  }
  waiting.get(message.id)?.(message);
  waiting.delete(message.id);
}

async function listen(): Promise<void> {
  let buffer = Buffer.alloc(0);
  for await (const chunk of server.stdout) {
    buffer = Buffer.concat([buffer, chunk]);
    for (;;) {
      const header = buffer.indexOf("\r\n\r\n");
      const length = Number(
        /Content-Length: (\d+)/i.exec(buffer.toString("utf8", 0, Math.max(header, 0)))?.[1],
      );
      if (header < 0 || buffer.length < header + 4 + length) {
        break;
      }
      receive(JSON.parse(buffer.toString("utf8", header + 4, header + 4 + length)) as Message);
      buffer = buffer.subarray(header + 4 + length);
    }
  }
}

function position(text: string, offset: number): Position {
  const lines = text.slice(0, offset).split("\n");
  return { line: lines.length - 1, character: lines.at(-1)?.length ?? 0 };
}

async function hover(offset: number): Promise<string> {
  for (let attempt = 0; attempt < 10; attempt++) {
    const { result } = await request("textDocument/hover", {
      textDocument: { uri },
      position: position(base, offset),
    });
    const text = (result as { contents?: { value?: string } } | null)?.contents?.value;
    if (text) {
      return text;
    }
    await Bun.sleep(1000);
  }
  return "";
}

void listen();
await request("initialize", {
  processId: process.pid,
  rootUri: pathToFileURL(root).href,
  capabilities: {
    experimental: { serverStatusNotification: true },
    textDocument: { hover: { contentFormat: ["plaintext"] }, completion: {} },
  },
  initializationOptions: { checkOnSave: false, cargo: { allTargets: true } },
});
send({ method: "initialized", params: {} });
send({
  method: "textDocument/didOpen",
  params: { textDocument: { uri, languageId: "rust", version: 1, text: base + END } },
});
await Bun.sleep(1500);
for (let attempt = 0; attempt < 600 && !idle; attempt++) {
  await Bun.sleep(200);
}
await Bun.sleep(2000);

let passed = 0;
for (const { expect, offset } of hovers) {
  const ok = (await hover(offset)).includes(expect);
  passed += ok ? 1 : 0;
  print(`${ok ? "ok  " : "FAIL"} hover shows ${expect}`);
}
let version = 1;
for (const [name, { template, expect }] of Object.entries(completions)) {
  const line = `fn c(post: Post) -> View { view! { <main>${template}</main> } }\n`;
  const text = base + line.replace("|", "") + END;
  version++;
  send({
    method: "textDocument/didChange",
    params: { textDocument: { uri, version }, contentChanges: [{ text }] },
  });
  await Bun.sleep(400);
  const { result } = await request("textDocument/completion", {
    textDocument: { uri },
    position: position(text, base.length + line.indexOf("|")),
    context: { triggerKind: 1 },
  });
  const found = result as { items?: { label: string }[] } | { label: string }[] | null;
  const items = Array.isArray(found) ? found : (found?.items ?? []);
  const ok = items.some((item) => item.label.startsWith(expect));
  passed += ok ? 1 : 0;
  print(`${ok ? "ok  " : "FAIL"} completion ${name}`);
}
print(`\n${passed} of ${hovers.length + Object.keys(completions).length}`);
server.kill();
process.exit(0);
