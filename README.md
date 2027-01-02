# universal-specs

Specifications and conformance vectors for **Universal**: run
amd64-compatible foreign binaries on Debian Trixie x86_64 — engines
`native` (ELF direct), `wine` (Windows PE, x86_64 and i386 via
WoW64, prefix per-hash+app), `darling` (macOS Mach-O), `dos` (DOS
MZ/.COM) now; `qemu`/`wasm` documented later. M1 sniffer/router/
planner lives in the existing `universal-router` repo; there is no
`universal-core` repo. Personal use.

- `AI-SPEC.md` — architecture, repo split, routing / guardian /
  launch-plan contracts, roadblocks. `.COM` routing and the §5 guardian defaults
  settled by the maintainers 2026-12-29; other assumptions marked.
- `vectors/` — 35 JSON conformance vectors (route decisions incl.
  i386 native/darling, incoherent-bits denies, and settled
  extension-sourced `.COM` routing with `format_source`
  provenance + 1..=65280 size bound (the maintainers 2026-12-29), guardian
  nine-capability defaults for `native`/`wine`/`darling`/`dos`,
  launch plans for all four engines, and dry-run `pipeline`
  vectors pinning descriptor → route → guardian → plan-or-no-plan
  agreement without executing anything, and `execute-gate` vectors
  pinning the §§5–6 rule that foreign engines refuse an unresolved
  guardian `ask` with zero writes unless `--accept-guardian-ask`
  is passed explicitly). `qemu`/`wasm`
  are not approvable and have no guardian vectors; the validator
  rejects them and any verdict differing from the §5 defaults
  (a resolved `ask` in an `execute-gate` vector excepted).
- `crates/universal-spec-validator/` — std-only Rust validator for
  the vectors. `cargo test` inside it validates every vector.

Licence: GPL-3.0-or-later (see `LICENSE`).

## Documentation

- [AI-SPEC.md](AI-SPEC.md) — architecture and contracts.
- [Style guide](docs/STYLE.md) — design, documentation, and code style for this project family.

## Licence

GPL-3.0-or-later. See [LICENSE](LICENSE).
