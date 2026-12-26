// ONYX RUST policy-wiring proof: this extension contains NO policy
// rule. It collects tab state, asks the Rust policy daemon, and
// executes the returned decisions (Discard via chrome.tabs.discard;
// Freeze has no extension API and is recorded, not faked).
const BASE = "http://127.0.0.1:8931";
const POLICY = "http://127.0.0.1:8932/decide";
const TOKEN = "__ONYX_POLICY_TOKEN__"; // substituted per run by harness
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const signals = new Map(); // tabId -> {unsaved_form, download_active}

chrome.runtime.onMessage.addListener((msg, sender) => {
  if (!sender.tab) return;
  const cur = signals.get(sender.tab.id) || {};
  cur[msg.type] = !!msg.value;
  signals.set(sender.tab.id, cur);
});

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
async function createAndWait(url, extra) {
  const t = await chrome.tabs.create({ url, active: false, ...extra });
  await waitComplete(t.id, 30000);
  return chrome.tabs.get(t.id);
}

// Simulated inputs (documented): idle_secs / revisit_count come from
// URL params in this proof; in the product they come from
// lastAccessed + onActivated tracking. Decisions are never simulated.
function simInputs(url) {
  const q = new URL(url).searchParams;
  return {
    idle_secs: parseInt(q.get("idle") || "0", 10),
    revisit_count: parseInt(q.get("revisit") || "0", 10),
  };
}

let started = false;
async function run() {
  if (started) return;
  started = true;
  await log("EXT_START runtime_id=" + chrome.runtime.id);
  await sleep(3000);

  // Scenario tabs (memory pressure override = 85% in daemon env):
  // 1 idle900            -> expect Discard
  // 2 idle240            -> expect Freeze
  // 3 idle60             -> expect Keep
  // 4 pinned idle3600    -> expect Freeze (never Discard)
  // 5 audible idle3600   -> expect Keep
  // 6 form idle3600      -> expect Keep
  // 7 download idle3600  -> expect Keep
  // 8 idle720 revisit10  -> expect Freeze
  // 9 idle900            -> expect Discard (extra heavy candidate)
  // 10 idle1800          -> expect Discard (extra heavy candidate)
  const specs = [
    `${BASE}/heavy?n=1&idle=900`,
    `${BASE}/heavy?n=2&idle=240`,
    `${BASE}/heavy?n=3&idle=60`,
    `${BASE}/heavy?n=4&idle=3600`,
    `${BASE}/heavy?n=5&idle=3600&audible=1`,
    `${BASE}/heavy?n=6&idle=3600&form=1`,
    `${BASE}/heavy?n=7&idle=3600&download=1`,
    `${BASE}/heavy?n=8&idle=720&revisit=10`,
    `${BASE}/heavy?n=9&idle=900`,
    `${BASE}/heavy?n=10&idle=1800`,
  ];
  const created = [];
  for (const url of specs) {
    const t = await createAndWait(url);
    created.push(t);
    await log(`CREATED ${tabLine(t)}`);
  }
  await chrome.tabs.update(created[3].id, { pinned: true });
  await sleep(4000); // audio + form + download signals settle
  const dl = await chrome.downloads.search({ state: "in_progress" }).catch(() => []);
  await log(`DOWNLOADS_IN_PROGRESS count=${dl.length}`);
  for (const [tabId, s] of signals) {
    await log(`SIGNAL tab=${tabId} ${JSON.stringify(s)}`);
  }

  const tabs = await chrome.tabs.query({});
  for (const t of tabs) await log(`TAB before ${tabLine(t)}`);
  const audibleTab = tabs.find((t) => (t.url || "").includes("audible=1"));
  await log(audibleTab && audibleTab.audible
    ? "AUDIBLE_ESTABLISHED tab=" + audibleTab.id
    : "AUDIBLE_NOT_ESTABLISHED");
  await log("READY_BEFORE");
  await sleep(8000); // harness PSS + screenshot

  // Ask the Rust core. No rule lives here.
  const payload = {
    tabs: tabs.map((t) => {
      const sig = signals.get(t.id) || {};
      const sim = (t.url || "").startsWith(BASE) ? simInputs(t.url) : { idle_secs: 0, revisit_count: 0 };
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
    const r = await fetch(POLICY, {
      method: "POST",
      headers: { "Content-Type": "application/json", "x-onyx-token": TOKEN },
      body: JSON.stringify(payload),
    });
    resp = await r.json();
    await log(`POLICY_RESPONSE status=${r.status} ` + JSON.stringify(resp));
  } catch (e) {
    await log("POLICY_FAIL err=" + (e && e.message));
    await log("END");
    return;
  }

  for (const d of resp.decisions) {
    const t = tabs.find((x) => x.id === d.id);
    await log(`DECISION id=${d.id} decision=${d.decision} url=${t ? t.url : "?"}`);
    if (d.decision === "Discard") {
      try {
        const r = await chrome.tabs.discard(d.id);
        await log(`DISCARD_OK id=${d.id} -> ${r ? tabLine(r) : "null"}`);
      } catch (e) {
        await log(`DISCARD_FAIL id=${d.id} err=${e && e.message}`);
      }
    } else if (d.decision === "Freeze") {
      await log(`FREEZE_RECORDED id=${d.id} executed=false reason=no-extension-freeze-api`);
    }
  }
  await sleep(3000);
  const after = await chrome.tabs.query({});
  for (const t of after) await log(`TAB after ${tabLine(t)}`);
  await log(`DISCARDED_COUNT ${after.filter((t) => t.discarded).length}`);
  await log("DONE_POLICY");
  await sleep(8000); // harness PSS + screenshot

  const discarded = after.filter((t) => t.discarded);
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
  const fin = await chrome.tabs.query({});
  for (const t of fin) await log(`TAB final ${tabLine(t)}`);
  await log("END");
}

chrome.runtime.onInstalled.addListener(() => { run(); });
chrome.runtime.onStartup.addListener(() => { run(); });
setTimeout(() => { run(); }, 2000);
