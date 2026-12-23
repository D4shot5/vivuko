import assert from "node:assert/strict";
import { type BrowserContext, chromium, firefox, type Page, webkit } from "playwright";
import { behaviour, requests, serve } from "./server.ts";
import { bundle } from "./size.ts";

type Case = (page: Page, context: BrowserContext, legacy: boolean) => Promise<void>;

const base = await serve();

const count = (path: RegExp) => requests.filter((request) => path.test(request.path)).length;
const settle = (page: Page) => page.waitForTimeout(200);
const scrollOf = (page: Page) => page.evaluate(() => Math.round(scrollY));
const marked = (page: Page) =>
  page.evaluate(() => document.getElementById("layout")?.title === "kept");
const busyPage = (page: Page) => page.locator("html").getAttribute("aria-busy");

async function open(page: Page, path: string): Promise<void> {
  await page.goto(base + path);
  await page.evaluate(() => {
    const layout = document.getElementById("layout");
    if (layout) {
      layout.title = "kept";
    }
  });
}

async function heading(page: Page, text: string): Promise<void> {
  await page.waitForFunction((want) => document.querySelector("h1")?.textContent === want, text);
}

async function withDeploy(deploy: string, run: () => Promise<void>): Promise<void> {
  behaviour.deploy = deploy;
  await run();
}

const CASES: Record<string, Case> = {
  async "a link swaps the page and keeps the layout"(page) {
    await open(page, "/");
    await page.fill("#kept", "typed");
    await page.click("#one");
    await heading(page, "One");
    assert.equal(await marked(page), true);
    assert.equal(await page.inputValue("#kept"), "typed");
    assert.equal(new URL(page.url()).pathname, "/posts/1");
    assert.equal(await page.title(), "One");
    assert.equal(await page.locator("meta[name=description]").count(), 1);
    assert.equal(await page.locator("meta[name=description]").getAttribute("content"), "post 1");
    assert.equal(await page.locator("vivuko-outlet").getAttribute("l"), "posts");
    assert.equal(await busyPage(page), null);
  },
  async "a new page starts at the top, Back restores the scroll position"(page) {
    await open(page, "/");
    await page.locator("#low").scrollIntoViewIfNeeded();
    await settle(page);
    const before = await scrollOf(page);
    await page.click("#low");
    await heading(page, "One");
    await settle(page);
    assert.ok((await scrollOf(page)) < 5);
    await page.goBack();
    await heading(page, "Home");
    await settle(page);
    assert.ok(Math.abs((await scrollOf(page)) - before) < 50);
    assert.equal(await marked(page), true);
    await page.goForward();
    await heading(page, "One");
  },
  async "a hash link jumps without a request"(page) {
    await open(page, "/");
    const before = count(/^\/_nav\/\?/);
    await page.click("#hash");
    await settle(page);
    assert.equal(count(/^\/_nav\/\?/), before);
    assert.ok((await scrollOf(page)) > 500);
  },
  async "a GET form navigates"(page, _context, legacy) {
    await open(page, "/");
    await page.click("#search");
    await heading(page, "q=x");
    assert.equal(await marked(page), !legacy);
  },
  async "form errors replace the form and keep the focus"(page) {
    await open(page, "/form");
    await page.fill("#title", "ab");
    await page.press("#title", "Enter");
    await page.waitForFunction(() => document.querySelector(".error")?.textContent !== "");
    assert.equal(await page.textContent(".error"), "too short, by save");
    assert.equal(await page.evaluate(() => document.activeElement?.id), "title");
    assert.equal(await marked(page), true);
    assert.equal(await page.locator("#editor").getAttribute("aria-busy"), null);
    const last = requests.findLast((request) => request.method === "POST");
    assert.match(last?.key ?? "", /^[0-9a-f-]{36}$/);
  },
  async "three quick submits send one request"(page) {
    await open(page, "/form");
    behaviour.delayMs = 300;
    const before = count(/_fn\/save/);
    await page.evaluate(() => {
      const form = document.querySelector<HTMLFormElement>("#editor");
      form?.requestSubmit();
      form?.requestSubmit();
      form?.requestSubmit();
    });
    await page.waitForTimeout(800);
    assert.equal(count(/_fn\/save/) - before, 1);
  },
  async "ask= sends nothing until it is confirmed"(page) {
    await open(page, "/form");
    let accept = false;
    page.on("dialog", (dialog) => (accept ? dialog.accept() : dialog.dismiss()));
    const before = count(/_fn\/delete/);
    await page.click("#delete");
    await settle(page);
    assert.equal(count(/_fn\/delete/), before);
    accept = true;
    await page.click("#delete");
    await settle(page);
    assert.equal(count(/_fn\/delete/), before + 1);
  },
  async "a form can redirect"(page) {
    await open(page, "/form");
    await page.click("#redirect");
    await heading(page, "Three");
    assert.equal(new URL(page.url()).pathname, "/posts/3");
    assert.equal(await marked(page), true);
  },
  async "a table row can be a partial response"(page) {
    await open(page, "/form");
    await page.click("#replace-row");
    await page.waitForFunction(
      () => document.querySelector("tbody>tr#row>td")?.textContent === "new",
    );
  },
  async "fields named action and method don't break a form"(page) {
    await open(page, "/form?clobber");
    await page.click("#save");
    await page.waitForFunction(() => document.querySelector(".error")?.textContent !== "");
    assert.equal(await marked(page), true);
  },
  async "a server error raises an event and frees the button"(page) {
    await open(page, "/form");
    const status = page.evaluate(
      () =>
        new Promise((resolve) =>
          addEventListener("vivuko:error", (event) => resolve((event as CustomEvent).detail)),
        ),
    );
    await page.click("#fail");
    assert.equal(await status, 500);
    assert.equal(await page.isEnabled("#fail"), true);
  },
  async "a lost connection raises an event and frees the button"(page, context) {
    await open(page, "/form");
    await page.click("#replace-row");
    await settle(page);
    const failed = page.evaluate(
      () => new Promise((resolve) => addEventListener("vivuko:error", () => resolve(true))),
    );
    await context.setOffline(true);
    await page.click("#save");
    assert.equal(await failed, true);
    await context.setOffline(false);
    assert.equal(await page.isEnabled("#save"), true);
  },
  async "a form works when its script can't be loaded"(page, context) {
    if (!behaviour.entry.endsWith("one-file")) {
      await context.route("**/_assets/submit.js", (route) => route.abort());
      await open(page, "/form");
      await page.click("#save");
      await page.waitForFunction(() => document.body.textContent?.includes("without script"));
    }
  },
  async "a deploy between load and click loads the full page"(page) {
    await open(page, "/");
    await withDeploy("d2", async () => {
      await page.click("#one");
      await page.waitForFunction(
        () => document.getElementById("layout")?.title === "" && document.title === "One",
      );
    });
  },
  async "a deploy restores the form, never the password"(page) {
    await open(page, "/form");
    await page.fill("#title", "draft");
    await page.check("[name=ok]");
    await page.fill("[name=secret]", "hidden-text");
    await withDeploy("d2", async () => {
      await page.click("#save");
      await page.waitForFunction(
        () =>
          document.getElementById("layout")?.title === "" &&
          document.querySelector<HTMLInputElement>("#title")?.value === "draft",
      );
    });
    assert.equal(await page.isChecked("[name=ok]"), true);
    assert.equal(await page.inputValue("[name=secret]"), "");
  },
  async "hover prefetches once"(page) {
    await open(page, "/");
    const before = count(/_nav\/posts\/2/);
    await page.hover("#two");
    await settle(page);
    await page.click("#two");
    await heading(page, "Two");
    assert.equal(count(/_nav\/posts\/2/) - before, 1);
  },
  async "a visible link prefetches once"(page) {
    await open(page, "/");
    const before = count(/_nav\/posts\/3/);
    await page.locator("#visible").scrollIntoViewIfNeeded();
    await settle(page);
    await page.click("#visible");
    await heading(page, "Three");
    assert.equal(count(/_nav\/posts\/3/) - before, 1);
  },
  async "the last of two quick clicks wins"(page) {
    await open(page, "/");
    behaviour.delayMs = 400;
    await page.click("#one", { noWaitAfter: true });
    await page.click("#three", { noWaitAfter: true });
    await heading(page, "Three");
    await page.waitForTimeout(600);
    assert.equal(await page.textContent("h1"), "Three");
    assert.equal(new URL(page.url()).pathname, "/posts/3");
    assert.equal(await busyPage(page), null);
  },
  async "a plain link loads the file, Back returns"(page) {
    await open(page, "/");
    await page.click("#file");
    await page.waitForFunction(() => document.body.textContent?.includes("plain file"));
    await page.goBack();
    await heading(page, "Home");
  },
  async "a framework link to something else still loads it"(page) {
    await open(page, "/");
    await page.click("#not-a-page", { noWaitAfter: true });
    await page.waitForFunction(() => document.body?.textContent?.includes("plain file"));
  },
  async "Back works after a full reload"(page) {
    await open(page, "/");
    await page.click("#one");
    await heading(page, "One");
    await page.reload();
    await heading(page, "One");
    await page.goBack();
    await heading(page, "Home");
  },
  async "Ctrl+click opens a new tab"(page, context) {
    await open(page, "/");
    const [tab] = await Promise.all([
      context.waitForEvent("page"),
      page.click("#one", { modifiers: ["Control"] }),
    ]);
    await heading(tab, "One");
    assert.equal(await page.textContent("h1"), "Home");
  },
  async "an error page is shown in place"(page) {
    await open(page, "/");
    await page.click("#gone");
    await heading(page, "404");
    assert.equal(await marked(page), true);
  },
  async "the new title is announced"(page) {
    await open(page, "/");
    await page.click("#one");
    await heading(page, "One");
    await page.waitForFunction(() => document.querySelector("[aria-live]")?.textContent === "One");
  },
};

function report(line: string): void {
  process.stdout.write(`${line}\n`);
}

let failures = 0;
for (const entry of process.argv.slice(2).length > 0 ? process.argv.slice(2) : ["v02", "v03"]) {
  await bundle(entry);
  behaviour.entry = entry;
  for (const engine of [chromium, firefox, webkit]) {
    const browser = await engine.launch();
    for (const legacy of [false, true]) {
      let passed = 0;
      for (const [name, run] of Object.entries(CASES)) {
        Object.assign(behaviour, { deploy: "d1", delayMs: 0 });
        const context = await browser.newContext();
        if (legacy) {
          await context.addInitScript(() => {
            Reflect.deleteProperty(window, "navigation");
            Reflect.deleteProperty(Window.prototype, "navigation");
          });
        }
        const page = await context.newPage();
        page.setDefaultTimeout(5000);
        const errors: string[] = [];
        page.on("pageerror", (error) => errors.push(error.message));
        try {
          await run(page, context, legacy);
          assert.deepEqual(errors, []);
          passed++;
        } catch (error) {
          failures++;
          report(
            `  FAIL ${name}: ${String(error).split("\n").slice(0, 2).join(" ").slice(0, 240)}`,
          );
        }
        await context.close();
      }
      const api = legacy ? "history fallback" : "Navigation API  ";
      report(
        `${entry} ${engine.name()} ${browser.version()} ${api} ${passed} of ${Object.keys(CASES).length}`,
      );
    }
    await browser.close();
  }
}

const browser = await chromium.launch();
const page = await (await browser.newContext({ javaScriptEnabled: false })).newPage();
await page.goto(`${base}/`);
await page.click("#one");
assert.equal(await page.textContent("h1"), "One");
await page.goto(`${base}/form`);
await page.click("#save");
assert.equal(await page.textContent(".error"), "without script");
await page.goto(`${base}/form`);
await page.click("#redirect");
assert.equal(await page.textContent("h1"), "Three");
report("links, forms and redirects work without JavaScript");
await browser.close();
report(`${failures} failures`);
process.exit(failures > 0 ? 1 : 0);
