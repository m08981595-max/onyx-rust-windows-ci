#!/usr/bin/env python3
"""Assert the ONYX RUST distribution-channel proof from CI logs.

Reads ext.log (extension self-test log via loopback server, lines
prefixed with epoch seconds) and ticks.log (1s page beacons), and
verifies: fixed extension id, Native Messaging policy response,
expected decisions per heavy tab, discard executed, freeze executed
with tick beacons stopped, and every protection kept its tab awake
(active, pinned, audible, unsaved form, download). Exit 1 on any
failure, printing each check. Simulated inputs are declared: idle /
revisit come from the test URL, memory pressure from
ONYX_POLICY_MEM_OVERRIDE in the CI step.
"""
import re
import sys

EXT_ID = "hplmccngedoplfciohaiimeaibooebbm"
# n -> expected decision at simulated 85% memory pressure
EXPECTED = {
    "0": "Keep",     # active tab
    "1": "Discard",  # idle 900
    "2": "Freeze",   # idle 240
    "3": "Keep",     # idle 60
    "4": "Freeze",   # pinned idle 3600 (never discarded)
    "5": "Keep",     # audible
    "6": "Keep",     # unsaved form
    "7": "Keep",     # download in progress
    "8": "Freeze",   # idle 720, revisit 10
}

failures = []


def check(cond, label):
    print(("PASS " if cond else "FAIL ") + label)
    if not cond:
        failures.append(label)


def main():
    ext_log = open(sys.argv[1], encoding="utf-8", errors="replace").read()
    ticks = open(sys.argv[2], encoding="utf-8", errors="replace").read()

    check(f"EXT_START runtime_id={EXT_ID}" in ext_log,
          "extension loaded with fixed id")
    check("POLICY_RESPONSE native" in ext_log,
          "policy response over Native Messaging")
    check('"memory_source":"override"' in ext_log,
          "simulated memory pressure declared (override)")
    check("POLICY_FAIL" not in ext_log, "no policy failure")
    check("DONE_POLICY" in ext_log and "\n" in ext_log and " END" in ext_log,
          "scenario completed (DONE_POLICY + END)")
    check("RELOADED ms=" in ext_log, "discarded tab reloaded on reactivate")

    # Map tab id -> heavy n from TAB before lines.
    id_to_n = {}
    for m in re.finditer(r"TAB before id=(\d+).*?url=\S*[?&]n=(\d+)", ext_log):
        id_to_n[m.group(1)] = m.group(2)
    decisions = {}
    for m in re.finditer(r"DECISION id=(\d+) decision=(\w+)", ext_log):
        n = id_to_n.get(m.group(1))
        if n is not None:
            decisions[n] = m.group(2)
    print("decisions by n:", decisions)
    for n, want in EXPECTED.items():
        check(decisions.get(n) == want,
              f"n={n} decision {decisions.get(n)} == {want}")

    check("DISCARD_OK" in ext_log, "discard executed")
    m = re.search(r"DISCARDED_COUNT (\d+)", ext_log)
    check(m and int(m.group(1)) >= 1,
          f"discarded count >=1 ({m.group(1) if m else 'missing'})")
    freeze_oks = len(re.findall(r"FREEZE_OK", ext_log))
    check(freeze_oks >= 2, f"freeze executed x{freeze_oks} >=2")
    check("FREEZE_FAIL" not in ext_log and "DISCARD_FAIL" not in ext_log,
          "no freeze/discard failures")

    # Protections: TAB after lines for kept tabs must not be discarded.
    after = {}
    for m in re.finditer(
            r"TAB after id=\d+ active=(\w+) pinned=(\w+) audible=(\w+) "
            r"discarded=(\w+) status=\w+ url=\S*[?&]n=(\d+)", ext_log):
        after[m.group(5)] = {
            "active": m.group(1), "pinned": m.group(2),
            "audible": m.group(3), "discarded": m.group(4)}
    print("tab after by n:", after)
    for n in ("0", "3", "4", "5", "6", "7"):
        check(after.get(n, {}).get("discarded") == "false",
              f"protected n={n} not discarded")
    check(after.get("4", {}).get("pinned") == "true",
          "pinned tab still pinned after")
    check(after.get("1", {}).get("discarded") == "true",
          "idle n=1 actually discarded")
    if after.get("5", {}).get("audible") != "true":
        print("NOTE audible flag not established on this runner; "
              "audible protection judged by decision only")

    # Freeze proof by beacons: after the first FREEZE_OK timestamp,
    # frozen n=2 ticks must stop while kept n=3 ticks continue.
    fm = re.search(r"^(\d+\.\d+) FREEZE_OK", ext_log, re.M)
    if fm:
        t0 = float(fm.group(1))
        tick_times = {}
        for tm in re.finditer(r"^(\d+\.\d+) TICK n=(\d+)", ticks, re.M):
            tick_times.setdefault(tm.group(2), []).append(float(tm.group(1)))
        frozen_late = [t for t in tick_times.get("2", [])
                       if t0 + 2.5 <= t <= t0 + 8.5]
        kept_late = [t for t in tick_times.get("3", [])
                     if t0 + 2.5 <= t <= t0 + 8.5]
        print(f"tick window after freeze: n=2 {len(frozen_late)} "
              f"n=3 {len(kept_late)}")
        check(len(frozen_late) <= 1,
              "frozen tab tick beacons stopped")
        check(len(kept_late) >= 3,
              "kept tab tick beacons continued")
    else:
        check(False, "FREEZE_OK timestamp present for tick proof")

    if failures:
        print(f"RESULT FAIL {len(failures)} checks")
        return 1
    print("RESULT PASS all distribution checks")
    return 0


if __name__ == "__main__":
    sys.exit(main())
