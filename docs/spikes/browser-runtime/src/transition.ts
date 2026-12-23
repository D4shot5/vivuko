import { patch } from "./patch.ts";

export function patchSmoothly(html: string): Promise<void> | void {
  const reduced = matchMedia("(prefers-reduced-motion:reduce)").matches;
  return "startViewTransition" in document && !reduced
    ? document.startViewTransition(() => patch(html)).updateCallbackDone
    : patch(html);
}

Object.assign(globalThis, { vivukoPatch: patchSmoothly });
