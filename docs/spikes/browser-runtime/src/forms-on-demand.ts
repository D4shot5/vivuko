import { postTarget } from "./intercept.ts";
import { go } from "./navigation.ts";

let unavailable = false;

addEventListener("submit", (event) => {
  const form = event.target as HTMLFormElement;
  const by = event.submitter;
  const target = postTarget(form, by);
  if (!target || event.defaultPrevented || unavailable) {
    return;
  }
  event.preventDefault();
  import("./submit.ts").then(
    ({ submit }) => submit(form, by, target, go),
    () => {
      unavailable = true;
      form.requestSubmit(by);
    },
  );
});

if (sessionStorage.getItem("vivuko-form")) {
  void import("./restore.ts").then(({ restore }) => restore());
}
