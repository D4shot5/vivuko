import { prefetch } from "./nav.ts";

const visible = new IntersectionObserver((entries) => {
  for (const { isIntersecting, target } of entries) {
    if (isIntersecting) {
      visible.unobserve(target);
      prefetch((target as HTMLAnchorElement).href);
    }
  }
});

function watch(): void {
  for (const link of document.querySelectorAll("a[prefetch=viewport]")) {
    visible.observe(link);
  }
}

new MutationObserver(watch).observe(document.body, { childList: true, subtree: true });
watch();
