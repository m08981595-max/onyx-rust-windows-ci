# ONYX RUST — Windows CI

Public clean repository for ONYX RUST source snapshots and Windows CI
(GitHub Actions, `windows-latest`).

Layout:

- `onyx-rust/` — Rust workspace (`Cargo.toml`, `Cargo.lock`, `crates/`),
  standalone `installer/` crate + Windows PowerShell scripts, and
  `assets/` (approved icon files).
- `.github/workflows/onyx-rust-windows.yml` — Windows CI: full workspace
  tests, release build, installer tests + PowerShell WhatIf checks,
  win-host self-test when present, binaries artifact with SHA-256 sums,
  then strict clippy and rustfmt.

This repository intentionally contains source and CI only: no local
browser profiles, no reference/vendor trees, no measurement artifacts or
screenshots, and no secrets. Every upload is secret-scanned before it is
pushed.
