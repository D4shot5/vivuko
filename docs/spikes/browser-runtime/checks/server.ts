import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

const PARTIAL = "text/vnd.vivuko.nav";
const POLICY = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'";
const POSTS: Record<string, string> = { 1: "One", 2: "Two", 3: "Three" };

type Page = { layout: string; title: string; description: string; html: string; status?: number };
type Logged = { method: string; path: string; key: string | undefined };

export const requests: Logged[] = [];
export const behaviour = { deploy: "d1", delayMs: 0, entry: "v02" };

const HOME = `<h1>Home</h1>
<a data-nav id="one" href="/posts/1">one</a>
<a data-nav id="two" prefetch="intent" href="/posts/2">two</a>
<a data-nav id="three" href="/posts/3">three</a>
<a data-nav id="gone" href="/missing">missing</a>
<a data-nav id="not-a-page" href="/file.txt">not a page</a>
<a id="file" href="/file.txt">file</a>
<a id="hash" href="#below">below</a>
<form data-nav action="/search"><input name="q" value="x"><button id="search">search</button></form>
<div style="height:2500px"></div>
<a data-nav id="low" href="/posts/1">low</a>
<a data-nav id="visible" prefetch="viewport" href="/posts/3">visible</a>
<p id="below">below</p>`;

function editor(value: string, error: string, extra: string): string {
  return `<form id="editor" method="post" action="/_fn/save">
<input id="title" name="title" value="${value}"><input type="password" name="secret">
<input type="checkbox" name="ok" value="y">${extra}<p class="error">${error}</p>
<button id="save" name="by" value="save">save</button></form>`;
}

function post(id: string, fn: string, attributes = ""): string {
  return `<form method="post" action="/_fn/${fn}" ${attributes}><button id="${id}">${id}</button></form>`;
}

function pageAt(url: URL): Page | undefined {
  const id = /^\/posts\/(\d)$/.exec(url.pathname)?.[1];
  const title = POSTS[id ?? ""];
  if (title) {
    const html = `<h1>${title}</h1><div style="height:3000px"></div>`;
    return { layout: "posts", title, description: `post ${id}`, html };
  }
  if (url.pathname === "/") {
    return { layout: "home", title: "Home", description: "home", html: HOME };
  }
  if (url.pathname === "/form") {
    const extra = url.searchParams.has("clobber")
      ? `<input name="action" value="evil"><input name="method" value="x">`
      : "";
    const html = `${editor("", "", extra)}<table><tbody><tr id="row"><td>old</td></tr></tbody></table>
${post("replace-row", "row")}${post("delete", "delete", `ask="Sure?"`)}${post("redirect", "redirect")}${post("fail", "fail")}`;
    return { layout: "form", title: "Form", description: "form", html };
  }
  if (url.pathname === "/search") {
    const html = `<h1>q=${url.searchParams.get("q") === "x" ? "x" : "other"}</h1>`;
    return { layout: "search", title: "Search", description: "search", html };
  }
  if (url.pathname === "/missing") {
    return {
      layout: "missing",
      title: "Missing",
      description: "",
      html: "<h1>404</h1>",
      status: 404,
    };
  }
  return undefined;
}

function head({ title, description }: Page): string {
  return `<title>${title}</title><meta name="description" content="${description}" data-v>`;
}

function outlet({ layout, html }: Page): string {
  return `<vivuko-outlet name="main" l="${layout}">${html}</vivuko-outlet>`;
}

function document(page: Page): string {
  return `<!doctype html><html><head>${head(page)}<meta name="vivuko-deploy" content="${behaviour.deploy}">
<script type="module" src="/_assets/${behaviour.entry}.js"></script></head>
<body><header id="layout"><input id="kept"></header>${outlet(page)}</body></html>`;
}

type Reply = { status: number; type: string; body: string; headers?: Record<string, string> };

const RELOAD: Reply = {
  status: 409,
  type: "text/plain",
  body: "",
  headers: { "X-Vivuko-Reload": "1" },
};

function callFn(fn: string, data: URLSearchParams, enhanced: boolean): Reply {
  if (fn === "save") {
    const value = data.get("title") === "ab" ? "ab" : "";
    return enhanced
      ? {
          status: 422,
          type: PARTIAL,
          body: editor(value, `too short, by ${data.get("by") === "save" ? "save" : "nobody"}`, ""),
        }
      : { status: 200, type: "text/html", body: `<p class="error">without script</p>` };
  }
  if (fn === "row") {
    return { status: 200, type: PARTIAL, body: `<tr id="row"><td>new</td></tr>` };
  }
  if (fn === "redirect") {
    return enhanced
      ? { status: 200, type: "text/plain", body: "", headers: { "X-Vivuko-Location": "/posts/3" } }
      : { status: 303, type: "text/plain", body: "", headers: { Location: "/posts/3" } };
  }
  return fn === "fail"
    ? { status: 500, type: "text/html", body: "<h1>broken</h1>" }
    : { status: 200, type: PARTIAL, body: "" };
}

async function reply(url: URL, deploy: string | undefined, body: string): Promise<Reply> {
  const stale = deploy !== undefined && deploy !== behaviour.deploy;
  if (url.pathname.startsWith("/_assets/")) {
    const file = fileURLToPath(
      new URL(`../dist/${behaviour.entry}/${url.pathname.slice(9)}`, import.meta.url),
    );
    return { status: 200, type: "text/javascript", body: readFileSync(file, "utf8") };
  }
  if (url.pathname.startsWith("/_fn/")) {
    await sleep(behaviour.delayMs);
    return stale
      ? RELOAD
      : callFn(url.pathname.slice(5), new URLSearchParams(body), deploy !== undefined);
  }
  if (url.pathname.startsWith("/_nav/")) {
    await sleep(url.pathname === "/_nav/posts/1" ? behaviour.delayMs : 0);
    const page = pageAt(new URL(url.pathname.slice(5) + url.search, url));
    if (stale || !page) {
      return RELOAD;
    }
    return { status: page.status ?? 200, type: PARTIAL, body: head(page) + outlet(page) };
  }
  const page = pageAt(url);
  if (page) {
    return { status: page.status ?? 200, type: "text/html", body: document(page) };
  }
  return url.pathname === "/file.txt"
    ? { status: 200, type: "text/plain", body: "plain file" }
    : { status: 404, type: "text/plain", body: "" };
}

export async function serve(): Promise<string> {
  const server = createServer(async (request, response) => {
    const url = new URL(request.url ?? "/", "http://127.0.0.1");
    const { "x-vivuko-deploy": deploy, "idempotency-key": key } = request.headers;
    requests.push({
      method: request.method ?? "",
      path: url.pathname + url.search,
      key: key?.toString(),
    });
    let body = "";
    for await (const chunk of request) {
      body += chunk;
    }
    const { status, type, body: text, headers } = await reply(url, deploy?.toString(), body);
    response.writeHead(status, {
      "Content-Type": type,
      "Content-Security-Policy": POLICY,
      "Cache-Control": "no-store",
      ...headers,
    });
    response.end(text);
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  return `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
}
