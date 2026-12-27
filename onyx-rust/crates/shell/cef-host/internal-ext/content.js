// Reports real page signals the tabs API cannot see: unsaved form
// input and a download this tab started. No page content leaves the
// tab; only two booleans go to the internal service worker.
(function () {
  let formSent = false;
  document.addEventListener(
    "input",
    (e) => {
      const t = e.target;
      if (!t || formSent) return;
      const tag = (t.tagName || "").toLowerCase();
      if (tag !== "input" && tag !== "textarea" && !t.isContentEditable)
        return;
      if (tag === "input" && (t.type === "password" || t.type === "hidden"))
        return;
      if ((t.value || t.textContent || "").length === 0) return;
      formSent = true;
      chrome.runtime.sendMessage({ type: "unsaved_form", value: true });
    },
    true
  );
  document.addEventListener(
    "click",
    (e) => {
      const a = e.target && e.target.closest
        ? e.target.closest("a[download]")
        : null;
      if (a)
        chrome.runtime.sendMessage({ type: "download_active", value: true });
    },
    true
  );
  // Self-test pages only (loopback CI server): reproduce the exact
  // signals the distribution proof used, driven by query params.
  if (location.hostname === "127.0.0.1" && location.port === "8931") {
    const q = new URLSearchParams(location.search);
    if (q.get("form") === "1") {
      const input = document.querySelector("input");
      if (input) {
        input.value = "unsaved draft text";
        input.dispatchEvent(new Event("input", { bubbles: true }));
      }
    }
    if (q.get("download") === "1") {
      const a = document.createElement("a");
      a.href = "/slow-download";
      a.download = "slow.bin";
      document.body.appendChild(a);
      a.click();
    }
  }
})();
