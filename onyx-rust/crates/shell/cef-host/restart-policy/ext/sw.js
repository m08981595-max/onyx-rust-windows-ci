// ONYX RUST DISCARD-POC internal extension (no UI).
// Proves: chrome.tabs.query/discard work on native-window tabs inside
// CEF Chrome Runtime, with active/pinned/audible protections, and a
// discarded tab reloads on activation. Logs to the local test server.
const BASE = "http://127.0.0.1:8931";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function log(msg) {
  try {
    await fetch(BASE + "/log?m=" + encodeURIComponent(msg));
  } catch (e) { /* server log is best-effort; timeline continues */ }
}

function tabLine(t) {
  return `id=${t.id} active=${t.active} pinned=${t.pinned} audible=${!!t.audible} discarded=${t.discarded} status=${t.status} url=${t.url}`;
}

async function dumpTabs(tag) {
  const tabs = await chrome.tabs.query({});
  await log(`TABLIST ${tag} count=${tabs.length}`);
  for (const t of tabs) await log(`TAB ${tag} ${tabLine(t)}`);
  return tabs;
}

async function waitComplete(tabId, timeoutMs) {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    const t = await chrome.tabs.get(tabId).catch(() => null);
    if (t && t.status === "complete" && !t.discarded) return t;
    await sleep(500);
  }
  return chrome.tabs.get(tabId).catch(() => null);
}

async function createAndWait(url, extra) {
  const t = await chrome.tabs.create({ url, active: false, ...extra });
  await waitComplete(t.id, 30000);
  return chrome.tabs.get(t.id);
}

let started = false;
async function run() {
  if (started) return;
  started = true;
  await log("EXT_START runtime_id=" + chrome.runtime.id);
  await sleep(3000);
  await dumpTabs("initial");

  // Background heavy tabs 1..4 (discard candidates).
  for (let n = 1; n <= 4; n++) {
    const t = await createAndWait(`${BASE}/heavy?n=${n}`);
    await log(`CREATED heavy${n} ${tabLine(t)}`);
  }
  // Pinned heavy tab 5 (must be protected).
  const pinned = await createAndWait(`${BASE}/heavy?n=5`);
  await chrome.tabs.update(pinned.id, { pinned: true });
  await log(`CREATED pinned5 ${tabLine(await chrome.tabs.get(pinned.id))}`);
  // Audible heavy tab 6 (must be protected if audio actually plays).
  const audible = await createAndWait(`${BASE}/heavy?n=6&audible=1`);
  await sleep(3000);
  const audibleNow = await chrome.tabs.get(audible.id);
  await log(`CREATED audible6 ${tabLine(audibleNow)}`);
  if (!audibleNow.audible) await log("AUDIBLE_NOT_ESTABLISHED tab6");

  await sleep(3000); // let allocations settle
  await dumpTabs("before");
  await log("READY_BEFORE");
  await sleep(8000); // harness measures PSS + screenshot

  // Policy under test: discard background tabs that are not active,
  // not pinned, not audible. (Rust policy core decides this in the
  // product; here the same rule is inlined to prove the mechanism.)
  const tabs = await chrome.tabs.query({});
  for (const t of tabs) {
    const protect =
      t.active ? "active" :
      t.pinned ? "pinned" :
      t.audible ? "audible" :
      (t.url || "").includes("audible=1") ? "audible-not-established-excluded" :
      (t.url || "").startsWith("chrome://") ? "internal" : null;
    if (protect) {
      await log(`PROTECT id=${t.id} reason=${protect} url=${t.url}`);
      continue;
    }
    try {
      const r = await chrome.tabs.discard(t.id);
      await log(`DISCARD_OK id=${t.id} -> ${r ? tabLine(r) : "null"}`);
    } catch (e) {
      await log(`DISCARD_FAIL id=${t.id} err=${e && e.message}`);
    }
  }
  await sleep(3000);
  const after = await dumpTabs("after");
  const discarded = after.filter((t) => t.discarded);
  await log(`DISCARDED_COUNT ${discarded.length}`);
  await log("DONE_DISCARD");
  await sleep(8000); // harness measures PSS + screenshot

  // Reactivate first discarded tab: must reload and become complete.
  if (discarded.length > 0) {
    const target = discarded[0];
    await log(`REACTIVATE id=${target.id} url=${target.url}`);
    const t0 = Date.now();
    await chrome.tabs.update(target.id, { active: true });
    const reloaded = await waitComplete(target.id, 30000);
    await log(`RELOADED ms=${Date.now() - t0} ${reloaded ? tabLine(reloaded) : "null"}`);
  } else {
    await log("REACTIVATE_SKIPPED none-discarded");
  }
  await dumpTabs("final");
  await log("END");
}

chrome.runtime.onInstalled.addListener(() => { run(); });
chrome.runtime.onStartup.addListener(() => { run(); });
// --load-extension may fire neither promptly in some runtimes; also
// start on SW evaluation after a short delay (guarded by `started`).
setTimeout(() => { run(); }, 2000);
