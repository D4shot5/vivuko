import { postTarget } from "./intercept.ts";
import { go } from "./navigation.ts";
import { submit } from "./submit.ts";

addEventListener("submit", (event) => {
  const form = event.target as HTMLFormElement;
  const by = event.submitter;
  const target = postTarget(form, by);
  if (target && !event.defaultPrevented) {
    event.preventDefault();
    void submit(form, by, target, go);
  }
});
