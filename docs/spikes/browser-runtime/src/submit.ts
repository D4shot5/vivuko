import type { Target } from "./intercept.ts";
import { forget } from "./nav.ts";
import { apply, busy, type Go, send } from "./request.ts";
import { save } from "./restore.ts";

export async function submit(
  form: HTMLFormElement,
  by: HTMLElement | null,
  { url, multipart }: Target,
  go: Go,
): Promise<void> {
  const question = form.getAttribute("ask");
  if (form.hasAttribute("aria-busy") || (question && !confirm(question))) {
    return;
  }
  const data = new FormData(form, by);
  busy(form, true);
  by?.toggleAttribute("disabled", true);
  try {
    const body = multipart ? data : new URLSearchParams(data as unknown as Record<string, string>);
    const response = await send(
      url.href,
      { method: "POST", body },
      { "Idempotency-Key": crypto.randomUUID() },
    );
    forget();
    if (await apply(response, go)) {
      return;
    }
    if (!response.headers.has("X-Vivuko-Reload")) {
      throw response.status;
    }
    save(form);
    location.reload();
  } catch (error) {
    form.dispatchEvent(new CustomEvent("vivuko:error", { bubbles: true, detail: error }));
  } finally {
    busy(form, false);
    by?.toggleAttribute("disabled", false);
  }
}
