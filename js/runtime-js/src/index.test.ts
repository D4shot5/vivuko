import { expect, test } from "bun:test";
import { RUNTIME_NAME, whenReady } from "./index.ts";

test("names the runtime", () => {
  expect(RUNTIME_NAME).toBe("vivuko-runtime");
});

test("resolves at once when the document is already parsed", async () => {
  expect(document.readyState).not.toBe("loading");
  await expect(whenReady(document)).resolves.toBeUndefined();
});

test("waits for DOMContentLoaded while the document is loading", async () => {
  const loading = new EventTarget() as Document;
  Object.defineProperty(loading, "readyState", { value: "loading" });
  let settled = false;
  const ready = whenReady(loading).then(() => {
    settled = true;
  });
  await Promise.resolve();
  expect(settled).toBe(false);
  loading.dispatchEvent(new Event("DOMContentLoaded"));
  await ready;
  expect(settled).toBe(true);
});
