import { expect, test } from "bun:test";

test("happy-dom provides a document", () => {
  document.body.innerHTML = "<main id=app>hi</main>";
  expect(document.getElementById("app")?.textContent).toBe("hi");
});
