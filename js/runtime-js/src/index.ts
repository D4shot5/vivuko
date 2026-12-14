export const RUNTIME_NAME = "vivuko-runtime";

export function whenReady(doc: Document): Promise<void> {
  if (doc.readyState !== "loading") {
    return Promise.resolve();
  }
  return new Promise((resolve) => {
    doc.addEventListener("DOMContentLoaded", () => resolve(), { once: true });
  });
}
