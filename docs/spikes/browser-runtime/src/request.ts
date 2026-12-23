import { PARTIAL, patch } from "./patch.ts";

export type Go = (to: string) => void;

const deploy = document.querySelector<HTMLMetaElement>("meta[name=vivuko-deploy]");

export function send(
  url: string,
  init: RequestInit = {},
  headers: Record<string, string> = {},
): Promise<Response> {
  return fetch(url, { ...init, headers: { "X-Vivuko-Deploy": deploy?.content ?? "", ...headers } });
}

export async function apply(response: Response, go: Go): Promise<boolean> {
  const to = response.headers.get("X-Vivuko-Location");
  if (to) {
    go(to);
    return true;
  }
  if (
    response.headers.has("X-Vivuko-Reload") ||
    !response.headers.get("Content-Type")?.startsWith(PARTIAL)
  ) {
    return false;
  }
  patch(await response.text());
  return true;
}

export function busy(element: Element, on: boolean): void {
  if (on) {
    element.setAttribute("aria-busy", "true");
  } else {
    element.removeAttribute("aria-busy");
  }
}
