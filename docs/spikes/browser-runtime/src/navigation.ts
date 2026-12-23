import { isLeaving, load } from "./nav.ts";

function byPlainLink(source: Element | null): boolean {
  const owner = source instanceof HTMLButtonElement ? source.form : source?.closest("a,form");
  return owner?.hasAttribute("data-nav") === false;
}

const history = window.navigation;
const fallback = history ? undefined : import("./legacy.ts");

export function go(to: string): void {
  if (history) {
    history.navigate(to);
  } else {
    void fallback?.then((legacy) => legacy.visit(to));
  }
}

history?.addEventListener("navigate", (event) => {
  if (
    isLeaving() ||
    !event.canIntercept ||
    event.hashChange ||
    event.downloadRequest !== null ||
    event.formData ||
    event.navigationType === "reload" ||
    (event.navigationType === "traverse" && !event.destination.sameDocument) ||
    byPlainLink(event.sourceElement)
  ) {
    return;
  }
  const { signal, destination } = event;
  event.intercept({
    handler: () =>
      load(destination.url, signal, (to) => void history.navigate(to, { history: "replace" })),
  });
});
