// ONYX RUST internal tab-policy executor (no UI, no policy rule here).
// Product mode: every minute, collect real tab state (idle from
// lastAccessed, revisit counts from activations, form/download
// signals from the content script), ask the Rust policy core over
// Native Messaging (no HTTP, no token, no open port), and execute
// its decisions: Discard via chrome.tabs.discard, Freeze via
// chrome.debugger + Page.setWebLifecycleState (chrome.tabs has no
// freeze method; the host's --silent-debugger-extension-api keeps
// the debugging banner out of the natural interface).
//
// Self-test mode (CI only): if a tab on the loopback test server
// carries onyx_selftest=1, run the distribution-proof scenario
// instead (heavy tabs, simulated idle/revisit from the test URL,
// log sink on the same loopback server). Normal browsing never
// triggers it; product cycles are suspended while it runs.
const BASE = "http://127.0.0.1:8931";
const NM_HOST = "com.onyx.tab_policy";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const signals = new Map();
const revisits = new Map();
const frozenTabs = new Set();
let selfTestStarted = false;

chrome.runtime.onMessage.addListener((msg, sender) => {
  if (!sender.tab) return;
  const cur = signals.get(sender.tab.id) || {};
  cur[msg.type] = !!msg.value;
  signals.set(sender.tab.id, cur);
});
chrome.tabs.onRemoved.addListener((tabId) => {
  signals.delete(tabId);
  revisits.delete(tabId);
  frozenTabs.delete(tabId);
});
chrome.tabs.onActivated.addListener(async ({ tabId }) => {
  revisits.set(tabId, (revisits.get(tabId) || 0) + 1);
  if (!frozenTabs.has(tabId)) return;
  frozenTabs.delete(tabId);
  try {
    await chrome.debugger.sendCommand(
      { tabId }, "Page.setWebLifecycleState", { state: "active" });
  } catch (e) {}
  try { await chrome.debugger.detach({ tabId }); } catch (e) {}
  if (selfTestStarted) await log(`UNFREEZE_ON_ACTIVATE id=${tabId}`);
});

function askNative(payload) {
  return new Promise((resolve, reject) => {
    const port = chrome.runtime.connectNative(NM_HOST);
    let settled = false;
    port.onMessage.addListener((msg) => {
      if (!settled) { settled = true; resolve(msg); }
      try { port.disconnect(); } catch (e) {}
    });
    port.onDisconnect.addListener(() => {
      if (!settled) {
        settled = true;
        reject(new Error(chrome.runtime.lastError
          ? chrome.runtime.lastError.message : "native port disconnected"));
      }
    });
    port.postMessage(payload);
  });
}

async function freezeTab(tabId) {
  const target = { tabId };
  await chrome.debugger.attach(target, "1.3");
  await chrome.debugger.sendCommand(target, "Page.enable", {});
  const r = await chrome.debugger.sendCommand(
    target, "Page.setWebLifecycleState", { state: "frozen" });
  // Keep attached: detaching may resume the page. Detach on activate.
  frozenTabs.add(tabId);
  return r;
}

async function executeDecisions(resp, tabs, logFn) {
  for (const d of resp.decisions) {
    const t = tabs.find((x) => x.id === d.id);
    if (logFn)
      await logFn(`DECISION id=${d.id} decision=${d.decision} url=${t ? t.url : "?"}`);
    if (d.decision === "Discard") {
      try {
        const r = await chrome.tabs.discard(d.id);
        if (logFn) await logFn(`DISCARD_OK id=${d.id} -> ${r ? tabLine(r) : "null"}`);
      } catch (e) {
        if (logFn) await logFn(`DISCARD_FAIL id=${d.id} err=${e && e.message}`);
      }
    } else if (d.decision === "Freeze" && !frozenTabs.has(d.id)) {
      try {
        await freezeTab(d.id);
        if (logFn) await logFn(`FREEZE_OK id=${d.id} executed=true via=debugger-cdp`);
      } catch (e) {
        if (logFn) await logFn(`FREEZE_FAIL id=${d.id} err=${e && e.message}`);
      }
    }
  }
}

// ---------- product cycle ----------
async function productCycle() {
  if (selfTestStarted) return;
  const st = await chrome.storage.session.get("onyxSelfTest").catch(() => ({}));
  if (st.onyxSelfTest) return;
  const tabs = await chrome.tabs.query({});
  const now = Date.now();
  const payload = {
    tabs: tabs
      .filter((t) => !t.discarded && /^(https?|file):/.test(t.url || ""))
      .map((t) => {
        const sig = signals.get(t.id) || {};
        return {
          id: t.id,
          visible: !!t.active,
          active: !!t.active,
          pinned: !!t.pinned,
          audible: !!t.audible,
          unsaved_form: !!sig.unsaved_form,
          download_active: !!sig.download_active,
          idle_secs: t.lastAccessed
            ? Math.max(0, Math.floor((now - t.lastAccessed) / 1000))
            : 0,
          revisit_count: revisits.get(t.id) || 0,
        };
      }),
  };
  if (payload.tabs.length === 0) return;
  try {
    const resp = await askNative(payload);
    await executeDecisions(resp, tabs, null);
  } catch (e) {
    // Policy host unavailable: leave every tab alone this cycle.
  }
}
chrome.alarms.create("onyx-tab-policy", { periodInMinutes: 1 });
chrome.alarms.onAlarm.addListener((a) => {
  if (a.name === "onyx-tab-policy") productCycle();
});
setTimeout(productCycle, 20000);

// ---------- self-test scenario (loopback CI only) ----------
async function log(msg) {
  try { await fetch(BASE + "/log?m=" + encodeURIComponent(msg)); } catch (e) {}
}
function tabLine(t) {
  return `id=${t.id} active=${t.active} pinned=${t.pinned} audible=${!!t.audible} discarded=${t.discarded} status=${t.status} url=${t.url}`;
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
async function createAndWait(url) {
  const t = await chrome.tabs.create({ url, active: false });
  await waitComplete(t.id, 30000);
  return chrome.tabs.get(t.id);
}
function simInputs(url) {
  const q = new URL(url).searchParams;
  return {
    idle_secs: parseInt(q.get("idle") || "0", 10),
    revisit_count: parseInt(q.get("revisit") || "0", 10),
  };
}

async function runSelfTest() {
  if (selfTestStarted) return;
  selfTestStarted = true;
  // Persist across service-worker restarts (alarms wake the SW
  // every minute; without this the scenario reran and duplicated
  // tabs, proven on the Windows runner).
  await chrome.storage.session.set({ onyxSelfTest: true }).catch(() => {});
  await log("EXT_START runtime_id=" + chrome.runtime.id);
  try {
    const self = await chrome.management.getSelf();
    await log(`SELF installType=${self.installType} mayDisable=${self.mayDisable} enabled=${self.enabled} type=${self.type} name=${self.name}`);
  } catch (e) {
    await log("SELF_FAIL err=" + (e && e.message));
  }
  await sleep(3000);
  const specs = [
    `${BASE}/heavy?n=1&idle=900`,
    `${BASE}/heavy?n=2&idle=240`,
    `${BASE}/heavy?n=3&idle=60`,
    `${BASE}/heavy?n=4&idle=3600`,
    `${BASE}/heavy?n=5&idle=3600&audible=1`,
    `${BASE}/heavy?n=6&idle=3600&form=1`,
    `${BASE}/heavy?n=7&idle=3600&download=1`,
    `${BASE}/heavy?n=8&idle=720&revisit=10`,
  ];
  const created = [];
  for (const url of specs) {
    const t = await createAndWait(url);
    created.push(t);
    await log(`CREATED ${tabLine(t)}`);
  }
  await chrome.tabs.update(created[3].id, { pinned: true });
  await sleep(4000);
  const dl = await chrome.downloads.search({ state: "in_progress" }).catch(() => []);
  await log(`DOWNLOADS_IN_PROGRESS count=${dl.length}`);
  for (const [tabId, s] of signals) {
    await log(`SIGNAL tab=${tabId} ${JSON.stringify(s)}`);
  }
  const tabs = await chrome.tabs.query({});
  for (const t of tabs) await log(`TAB before ${tabLine(t)}`);
  await log("READY_BEFORE");
  await sleep(8000);
  const payload = {
    tabs: tabs.map((t) => {
      const sig = signals.get(t.id) || {};
      const sim = (t.url || "").startsWith(BASE)
        ? simInputs(t.url) : { idle_secs: 0, revisit_count: 0 };
      return {
        id: t.id,
        visible: !!t.active,
        active: !!t.active,
        pinned: !!t.pinned,
        audible: !!t.audible,
        unsaved_form: !!sig.unsaved_form,
        download_active: !!sig.download_active,
        idle_secs: sim.idle_secs,
        revisit_count: sim.revisit_count,
      };
    }),
  };
  await log("POLICY_REQUEST " + JSON.stringify(payload));
  let resp;
  try {
    resp = await askNative(payload);
    await log("POLICY_RESPONSE native " + JSON.stringify(resp));
  } catch (e) {
    await log("POLICY_FAIL err=" + (e && e.message));
    await log("END");
    return;
  }
  await executeDecisions(resp, tabs, log);
  await sleep(6000); // frozen pages: tick beacons must stop
  const after = await chrome.tabs.query({});
  for (const t of after) await log(`TAB after ${tabLine(t)}`);
  await log(`DISCARDED_COUNT ${after.filter((t) => t.discarded).length}`);
  await log(`FROZEN_COUNT ${frozenTabs.size}`);
  await log("DONE_POLICY");
  await sleep(8000);
  const frozenId = [...frozenTabs][0];
  if (frozenId !== undefined) {
    const ft = await chrome.tabs.get(frozenId).catch(() => null);
    await log(`REACTIVATE_FROZEN id=${frozenId} url=${ft ? ft.url : "?"}`);
    await chrome.tabs.update(frozenId, { active: true });
    await sleep(4000);
  }
  const discarded = after.filter((t) => t.discarded);
  if (discarded.length > 0) {
    const target = discarded[0];
    await log(`REACTIVATE id=${target.id} url=${target.url}`);
    const t0 = Date.now();
    await chrome.tabs.update(target.id, { active: true });
    const reloaded = await waitComplete(target.id, 30000);
    await log(`RELOADED ms=${Date.now() - t0} ${reloaded ? tabLine(reloaded) : "null"}`);
  }
  const fin = await chrome.tabs.query({});
  for (const t of fin) await log(`TAB final ${tabLine(t)}`);
  await log("END");
}

// Poll briefly for the self-test tab; product mode otherwise.
(async () => {
  const st = await chrome.storage.session.get("onyxSelfTest").catch(() => ({}));
  if (st.onyxSelfTest) return;
  for (let i = 0; i < 30 && !selfTestStarted; i++) {
    const tabs = await chrome.tabs.query({}).catch(() => []);
    if (tabs.some((t) => (t.url || "").startsWith(BASE + "/") &&
        (t.url || "").includes("onyx_selftest=1"))) {
      runSelfTest();
      return;
    }
    await sleep(1000);
  }
})();
