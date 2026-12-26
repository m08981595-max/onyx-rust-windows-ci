// Reports real page signals the tabs API cannot see: unsaved form
// input and a download this tab started.
(function () {
  const q = new URLSearchParams(location.search);
  if (q.get("form") === "1") {
    const input = document.querySelector("input");
    if (input) {
      input.value = "unsaved draft text";
      input.dispatchEvent(new Event("input", { bubbles: true }));
      chrome.runtime.sendMessage({ type: "unsaved_form", value: true });
    }
  }
  if (q.get("download") === "1") {
    const a = document.createElement("a");
    a.href = "/slow-download";
    a.download = "slow.bin";
    document.body.appendChild(a);
    a.click();
    chrome.runtime.sendMessage({ type: "download_active", value: true });
  }
})();
