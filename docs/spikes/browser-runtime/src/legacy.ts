import { load } from "./nav.ts";

let running = new AbortController();
let shown = pageUrl();

function pageUrl(): string {
  return location.pathname + location.search;
}

function scrollKey(): string {
  return `v${history.state?.k ?? 0}`;
}

function rememberScroll(): void {
  sessionStorage.setItem(scrollKey(), String(scrollY));
}

async function show(): Promise<boolean> {
  running.abort();
  running = new AbortController();
  const { signal } = running;
  shown = pageUrl();
  await load(location.href, signal, (to) => void visit(to, true));
  return !signal.aborted;
}

export async function visit(href: string, replace = false): Promise<void> {
  rememberScroll();
  history[replace ? "replaceState" : "pushState"]({ k: Date.now() }, "", href);
  if (!(await show())) {
    return;
  }
  const target = document.getElementById(location.hash.slice(1));
  if (target) {
    target.scrollIntoView();
  } else {
    scrollTo(0, 0);
  }
}

function opensHere(link: HTMLAnchorElement, event: MouseEvent): boolean {
  const samePage = link.pathname + link.search === pageUrl();
  return (
    !event.defaultPrevented &&
    !event.button &&
    !(event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) &&
    !link.target &&
    !link.hasAttribute("download") &&
    link.origin === location.origin &&
    !(link.hash && samePage)
  );
}

history.scrollRestoration = "manual";
addEventListener("pagehide", rememberScroll);
addEventListener("popstate", async () => {
  if (shown !== pageUrl() && (await show())) {
    scrollTo(0, Number(sessionStorage.getItem(scrollKey())));
  }
});
addEventListener("click", (event) => {
  const link = (event.target as Element).closest<HTMLAnchorElement>("a[data-nav]");
  if (link && opensHere(link, event)) {
    event.preventDefault();
    void visit(link.href);
  }
});
