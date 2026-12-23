const region = document.createElement("div");
region.setAttribute("aria-live", "assertive");
region.style.cssText = "position:absolute;clip-path:inset(50%);height:1px;overflow:hidden";
document.body.append(region);

new MutationObserver(() => {
  if (region.textContent !== document.title) {
    region.textContent = document.title;
  }
}).observe(document.head, { childList: true });
