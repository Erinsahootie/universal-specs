# Universal — AI-SPEC

Status: DRAFT for Erin review; the round-2 contract points below are
settled and normative, everything else marked assumption is still to
confirm. Erin has final call on scope changes.

Settled (round 2):
- Guardian engine set is `native` / `wine` / `darling` / `dos` now;
  `qemu` / `wasm` are documented later engines, not valid yet (§§4–6).
- Wine accepts i386 PE via WoW64 — it is not amd64-only (§4).
- Wine prefix is per-hash+app (§6); the per-app vs per-hash question
  is resolved (§8).
- M1 sniffer/router/planner lives in the existing `universal-router`
  repo. No `universal-core` repo will be created (§§3, 7).

## 1. Purpose and scope

Universal is a personal-use launcher for **amd64-compatible foreign
binaries** on **Debian Trixie x86_64**. It runs a binary written for
another OS by translating its API calls to Linux, in preference order:

1. **API translation first** — Wine (Windows PE, x86_64 and i386 via
   WoW64), Darling (macOS Mach-O), a DOS engine (DOS MZ / .COM).
2. **Native ELF runs direct** — no translation, no wrapper overhead
   beyond guardian policy (§5).
3. **Later engines, documented only** — `qemu` (foreign-arch /
   wrong-arch binaries translation cannot handle) and `wasm` (Wasm
   modules). Neither is routable, guardian-approved, or valid in a
   launch plan yet; wrong-arch binaries are refused clearly until
   then (§4).

Explicitly out of scope: RISC-V, Touch, Buddy. The Rocky/Torus
desktop interface is Erin's lane; Universal exposes contracts (§4–§6)
that an interface can call, and does not define UI.

Target host is one machine class: x86_64, Debian Trixie. "amd64-
compatible" means the guest code is x86/x86_64 machine code the host
CPU can execute directly; Universal does not emulate a foreign CPU
in the translation path.

## 2. Architecture

```
            ┌────────────────────────────────────────────┐
  binary ──▶│ Sniffer   magic + header → format, arch    │
            │ Router    descriptor → route decision (§4) │
            │ Guardian  policy verdict (§5)              │
            │ Planner   decision+verdict → launch plan   │
            └──────────────────┬─────────────────────────┘
                               │ launch plan (§6)
        ┌──────────┬───────────┼───────────┬──────────────┐
     native     wine       darling     dos            qemu / wasm
     exec       prefix     container   sandbox dir    (later only)
```

- **Sniffer** reads only the file header. It never executes, loads,
  or maps guest code. Output is a descriptor: `format`, `arch`,
  `bits`, plus format-specific facts (PE subsystem, Mach-O filetype,
  ELF interpreter presence, MZ relocation presence).
- **Router** is a pure function: descriptor → decision. No I/O, no
  policy. This is what the conformance vectors pin down.
- **Guardian** is the policy layer: given a decision and a requested
  capability set, it returns allow / deny / ask. Foreign binaries
  are untrusted by default.
- **Planner** turns decision + verdict into a concrete, inspectable
  launch plan (argv, env, mounts/dirs, limits). Execution is a
  separate step that consumes a plan; a plan can be printed, diffed,
  and tested without running anything.
- **Engines** are external: Wine and Darling are upstream projects
  Universal invokes, not forks. The DOS engine choice is TBD (§8).
  Engine names now: `native`, `wine`, `darling`, `dos`. Reserved for
  later: `qemu`, `wasm`.

## 3. Repo split

| Repo | Contents | Owner lane |
|---|---|---|
| `universal-specs` (this repo) | This spec, conformance vectors, validator crate | specs |
| `universal-router` (existing) | M1 sniffer, router, planner in Rust | router |
| `guardian` (existing) | Guardian policy (§5) | guardian |
| `engine-wine` / `engine-darling` / `engine-dos` (existing) | Per-engine launch integration | engines |
| Wine / Darling | Upstream, packaged/invoked as-is | external |
| Rocky / Torus interface | Desktop integration, file-manager hooks | Erin — do not touch |

Settled: there is no `universal-core` repo and none will be created;
M1 sniffer/router/planner work lands in `universal-router`.
Assumption: no daemon in milestone 1. A daemon (for guardian prompts,
prefix management) is a later decision, not assumed.

## 4. Routing contract

Input descriptor fields:

| Field | Values |
|---|---|
| `format` | `pe`, `macho`, `elf`, `mz-dos`, `com`, `unknown` |
| `arch` | `x86_64`, `i386`, `aarch64`, `arm`, `other`, `none` |
| `bits` | `16`, `32`, `64`, `0` (unknown/none) |

Decision fields:

| Field | Values |
|---|---|
| `route` | `native`, `wine`, `darling`, `dos`, `vm-later`, `deny` |
| `reason` | `native-elf`, `windows-pe`, `macos-macho`, `dos-binary`, `unknown-format`, `wrong-arch`, `unsupported-arch` |

Rules (normative, in order):

1. `elf` + `x86_64`/`i386` → `native` / `native-elf`.
2. `pe` + `x86_64`/`i386` → `wine` / `windows-pe`. Settled: Wine
   accepts i386 PE via WoW64; Wine is not amd64-only.
3. `macho` + `x86_64`/`i386` → `darling` / `macos-macho`.
4. `mz-dos` or `com` (arch `none`, bits 16) → `dos` / `dos-binary`.
5. Known format, non-x86 arch (`aarch64`, `arm`, `other`) →
   `vm-later` / `wrong-arch`. `qemu` is the documented later engine
   for this door; until it exists the executor turns this into a
   clear refusal, and the router still reports `vm-later` so callers
   can distinguish "not yet" from "never".
6. `unknown` format → `deny` / `unknown-format`. Universal never
   guesses an engine for unrecognized bytes.
7. Anything else (inconsistent descriptor, e.g. `elf` with arch
   `none`) → `deny` / `unsupported-arch`. Bits must cohere with
   arch (`x86_64`/`aarch64` 64, `i386`/`arm` 32, DOS on
   `none`/`i386` 16, `other` 32/64); incoherent bits deny here
   before any route/wrong-arch verdict, while `unknown` denies
   `unknown-format` first whatever arch/bits claim.

`wasm` is a documented later engine only: there is no `wasm` format
or route in the current contract, and no vector may use `qemu` or
`wasm` as a route/engine until a later spec round adds them.

The router never consults file extension. A `.exe` that is really an
ELF routes native; an extensionless PE routes to Wine. Sniffing is
by magic/header only.

Conformance: `vectors/route/*.json`, validated by the validator
crate. Adding a route or reason requires a spec change here first,
then vectors, then code.

## 5. Guardian policy contract

Guardian answers one question: may this launch plan have these
capabilities? It is keyed by engine. Settled engine set: `native`,
`wine`, `darling`, `dos` now; `qemu` and `wasm` are documented later
engines and get no guardian verdicts yet (a request naming them is
not approvable under this contract). Capabilities are named, not
ambient:

`fs-read-home`, `fs-write-home`, `fs-read-system`, `network`,
`spawn-process`, `clipboard`, `display`, `audio`, `devices`.

Policy input: engine (and its route, §4), binary identity
(path + hash), requested capability set. Policy output per
capability:

| Verdict | Meaning |
|---|---|
| `allow` | Granted silently |
| `ask` | Prompt the user once; remember per binary hash if they choose |
| `deny` | Refused; engine must run without it or fail visibly |

Default policy (assumption, Erin to confirm):

- `native`: allow all (it is the user's own Linux software;
  Universal is not a sandbox for native code in milestone 1).
- Foreign engines (`wine`, `darling`, `dos`): `display` and
  `audio` allow; `fs-read-home` ask; `fs-write-home`, `network`,
  `clipboard`, `devices` ask; `fs-read-system` deny beyond the
  engine's own prefix/container; `spawn-process` deny outside the
  engine's process tree.
- `vm-later` / later `qemu` / `wasm`: no launch, hence no granted
  host capabilities, until a later round defines their policy; the
  emulator/sandbox will be the boundary.
- A denied capability must never silently become granted because an
  engine asked twice or a path was symlinked. Prefix/container
  directories are the foreign binary's whole world by default;
  anything outside is a guardian decision.

Default verdict matrix (the table above, spelled out; guardian
vectors `vectors/guardian/*-default.json` pin it for all four
approvable engines, and the validator rejects any guardian/plan
verdict that differs from it):

| Capability | `native` | `wine`/`darling`/`dos` | `qemu`/`wasm` |
|---|---|---|---|
| `fs-read-home` | allow | ask | — not approvable |
| `fs-write-home` | allow | ask | — not approvable |
| `fs-read-system` | allow | deny | — not approvable |
| `network` | allow | ask | — not approvable |
| `spawn-process` | allow | deny | — not approvable |
| `clipboard` | allow | ask | — not approvable |
| `display` | allow | allow | — not approvable |
| `audio` | allow | allow | — not approvable |
| `devices` | allow | ask | — not approvable |

"Not approvable" is normative, not just unimplemented: a guardian
request naming `qemu` or `wasm` must be refused (`deny` overall,
no capability granted) and must never surface as an `allow` or as
an `ask` prompt the user could approve, until a later round adds
those engines to §§4–6. There is no `warn` verdict; the prompt
verdict is `ask` (choices: allow once, allow and remember per
binary hash, deny). Guardian arch acceptance follows §4 exactly:
`native` and `darling` take `i386` as well as `x86_64` (ELF/Mach-O
respectively), as `wine` takes i386 PE via WoW64.

Guardian verdicts are part of the launch plan (§6) so a plan fully
describes what will be allowed before anything runs.

## 6. Engine launch-plan contract

A launch plan is a JSON-serializable record, produced before
execution, containing at minimum:

| Field | Meaning |
|---|---|
| `route` | From §4 |
| `engine` | `native`, `wine`, `darling`, `dos` now (`qemu`/`wasm` reserved, later, invalid in a plan yet) |
| `argv` | Exact argv, argv[0] is the engine or binary path |
| `env` | Allowlisted environment only — never the full parent env |
| `cwd` | Working directory inside the engine's world |
| `container_dir` | Wine prefix / Darling container / DOS sandbox dir; `null` for native |
| `guardian` | Per-capability verdicts from §5 |
| `limits` | `timeout_secs` (0 = none), `memory_mb` (0 = none) |

Rules:

- Plans are deterministic for the same inputs (same binary, same
  policy → same plan), so they can be golden-tested.
- Env is built from an allowlist (`PATH`, `HOME` mapped into the
  container where applicable, `LANG`, display vars when `display`
  is allowed). Secrets in the parent environment never leak into a
  foreign binary by default.
- For current routes, `route` and `engine` are the same name.
- Wine prefix is **per-hash+app** (settled): `container_dir` and
  `env.WINEPREFIX` are the same path, whose final component is
  `<app>-<binary-hash>` (e.g. `prefixes/example-0123456789abcdef`).
  Same app + same binary hash share a prefix; a different binary
  (new version/hash) or a different app gets a different prefix.
  Neither per-app-only nor per-hash-only naming is conformant.
- The executor runs exactly the plan. If the engine needs something
  not in the plan, that is a planner bug, not an executor decision.
- A `deny` or `vm-later` decision never produces a plan.

Examples: `vectors/launch-plan/{native,wine,darling,dos}-example.json`.
Dry-run agreement across §§4–6 is pinned by `vectors/pipeline/*.json`
(descriptor → route/reason → exact guardian defaults or `null` →
plan-or-no-plan); a pipeline vector never executes anything.

## 7. Milestones

1. **M0:** spec, vectors, validator. No engine code.
2. **M1:** sniffer + router + planner in the existing
   `universal-router` repo (no `universal-core` repo), native and
   Wine routes end-to-end — Wine including i386 PE via WoW64, prefix
   per-hash+app — guardian defaults hardcoded per §5.
3. **M2:** Darling route; guardian prompts + remembered decisions.
4. **M3:** DOS engine decision and route.
5. **Later:** `qemu` / `wasm` engines; Rocky/Torus integration
   (Erin).

## 8. Roadblocks and open questions

- **Darling maturity:** Darling runs many CLI Mach-O binaries but
  GUI/Cocoa coverage is partial and it needs kernel-module-adjacent
  setup on some distros. Verify on Trixie before promising the
  route; M2 may shrink to CLI-only.
- **Wine prefix lifecycle:** naming is resolved (per-hash+app, §6);
  prefix corruption recovery and garbage-collecting stale
  hash prefixes are still undecided. WoW64 acceptance of i386 PE is
  settled (§4); verifying the Trixie multiarch packaging on-box is
  implementation proof, not an open design question.
- **DOS engine choice:** DOSBox-X (emulation, games-strong) vs
  DOSEMU2 (virtualization, closer to "run it") vs writing one.
  Personal-use scope argues adopt; decision is Erin's.
- **Guardian enforcement depth:** Wine/Darling are not sandboxes;
  capability denial is partly cooperative (prefix layout, env,
  mounts) unless namespaces/seccomp wrap the engine. How hard the
  boundary must be is an open policy call — spec assumes
  namespace-wrapped engines in M1 if feasible, cooperative
  otherwise, and says so in the plan.
- **`qemu` / `wasm` scope (later):** image/runtime source, guest
  licensing, and GPU passthrough are later problems. The engine
  names are reserved and documented (§§4–6); nothing routes to them
  yet.
- **Binary identity:** hash-based guardian memory breaks on every
  update of a foreign app. Path+hash vs signer identity (PE
  Authenticode, Mach-O codesign) undecided, as is the exact hash
  algorithm/length used in the per-hash+app Wine prefix (§6;
  validator accepts a hex suffix of 8+ chars).
- **Anti-cheat / DRM / drivers:** will not work under translation;
  the honest answer is `vm-later` (later `qemu`) or `deny`, and the
  UI must say so instead of failing mysteriously.

- **Proposal only — `.COM` extension routing (round 4, NOT
  implemented, Erin to decide):** a DOS `.COM` file is raw 16-bit
  code with no magic/header, so the §4 sniffer (magic/header only,
  extension never consulted) cannot produce the `com` descriptor
  from bytes alone; today such a file sniffs `unknown` → `deny`.
  Proposal: the *sniffer* (not the router, whose contract stays
  descriptor-only) may emit `format: com, arch: none, bits: 16`
  when **all** of: no known magic matched, the filename extension
  is `.com` (case-insensitive), and size is 1..=65280 bytes (the
  classic .COM load limit). Guardian policy is unchanged (foreign
  defaults; `ask` capabilities still prompt), and the launch plan
  would record that the descriptor came from the extension, not
  magic, so the user-visible provenance is honest. Risks: a
  misnamed/spoofed file gets DOS-engine treatment instead of a
  clean refusal — mitigated by the DOS sandbox + guardian asks,
  but it is still trusting a name. Until Erin accepts this, no
  code, vector, or validator rule implements extension routing;
  extensionless/unknown bytes stay `deny` / `unknown-format`.

Resolved in round 2 (no longer open): guardian engine set
(`native`/`wine`/`darling`/`dos` now, `qemu`/`wasm` later), Wine
i386 PE via WoW64, Wine prefix per-hash+app, and M1 living in
`universal-router` with no `universal-core` repo.

## 9. Conformance

`vectors/` holds JSON vectors; `crates/universal-spec-validator`
parses and schema-validates them (std-only Rust, hand-rolled JSON).
A change to §§4–6 is not done until vectors cover it and
`cargo test` passes in the validator crate.
