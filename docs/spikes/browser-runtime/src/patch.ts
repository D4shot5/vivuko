export const PARTIAL = "text/vnd.vivuko.nav";

function replaced(next: Element): Element | null {
  if (next.id) {
    return document.getElementById(next.id);
  }
  const name = CSS.escape(next.getAttribute("name") ?? "");
  return document.querySelector(`vivuko-outlet[name="${name}"]`);
}

export function patch(html: string): void {
  const template = document.createElement("template");
  template.innerHTML = html;
  const focused = document.activeElement?.id;
  const parts = [...template.content.children];
  const head = parts.filter((part) => part.matches("title,meta,link"));
  if (head[0]) {
    for (const old of document.head.querySelectorAll("title,[data-v]")) {
      old.remove();
    }
    document.head.append(...head);
  }
  for (const next of template.content.children) {
    const old = replaced(next);
    const copy = next.cloneNode(true);
    if (next.id) {
      old?.replaceWith(copy);
    } else if (old) {
      old.replaceChildren(...copy.childNodes);
      old.setAttribute("l", next.getAttribute("l") ?? "");
    }
  }
  if (focused && document.activeElement === document.body) {
    document.getElementById(focused)?.focus();
  }
}
