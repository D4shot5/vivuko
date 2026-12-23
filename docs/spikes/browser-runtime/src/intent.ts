import { prefetch } from "./nav.ts";

for (const type of ["pointerover", "focusin"]) {
  addEventListener(type, ({ target }) => {
    const link = (target as Element).closest?.<HTMLAnchorElement>("a[prefetch=intent]");
    if (link) {
      prefetch(link.href);
    }
  });
}
