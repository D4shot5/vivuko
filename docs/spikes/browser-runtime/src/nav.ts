import { apply, busy, type Go, send } from "./request.ts";

const PREFETCH_LIFETIME_MS = 10_000;
const cache = new Map<string, Promise<Response>>();
let latest: AbortSignal | undefined;
let leaving = false;

function partialUrl(href: string): string {
  const url = new URL(href);
  const outlets = [...document.querySelectorAll("vivuko-outlet")];
  url.searchParams.set("l", outlets.at(-1)?.getAttribute("l") ?? "");
  return `/_nav${url.pathname}${url.search}`;
}

function leave(href: string): void {
  leaving = true;
  location.replace(href);
}

export function isLeaving(): boolean {
  return leaving;
}

export function forget(): void {
  cache.clear();
}

export function prefetch(href: string): void {
  const key = partialUrl(href);
  if (!cache.has(key)) {
    cache.set(key, send(key, { priority: "low" }));
    setTimeout(() => cache.delete(key), PREFETCH_LIFETIME_MS);
  }
}

export async function load(href: string, signal: AbortSignal, go: Go): Promise<void> {
  const key = partialUrl(href);
  const page = document.documentElement;
  latest = signal;
  busy(page, true);
  try {
    const prefetched = cache.get(key);
    cache.delete(key);
    const response = await (prefetched ?? send(key, { signal }));
    if (!signal.aborted && !(await apply(response, go))) {
      leave(href);
    }
  } catch {
    if (!signal.aborted) {
      leave(href);
    }
  } finally {
    if (latest === signal) {
      busy(page, false);
    }
  }
}
