let loaded = false;

function loadWhenNeeded(): void {
  if (!loaded && document.querySelector('[type="vivuko/state"]')) {
    loaded = true;
    void import("./signals.ts");
  }
}

new MutationObserver(loadWhenNeeded).observe(document.body, { childList: true, subtree: true });
loadWhenNeeded();
