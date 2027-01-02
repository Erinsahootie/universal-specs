# Universal — AI-SPEC

Status: DRAFT for maintainer review; the round-2 contract points below are
settled and normative, everything else marked assumption is still to
confirm. The maintainers have final call on scope changes.

Settled (round 2, plus 2026-12-29):
- Guardian engine set is `native` / `wine` / `darling` / `dos` now;
  `qemu` / `wasm` are documented later engines, not valid yet (§§4–6).
- Wine accepts i386 PE via WoW64 — it is not amd64-only (§4).
- Wine prefix is per-hash+app (§6); the per-app vs per-hash question
  is resolved (§8).
- M1 sniffer/router/planner lives in the existing `universal-router`
  repo. No `universal-core` repo will be created (§§3, 7).
- `.COM` extension routing accepted by the maintainers on 2026-12-29
  (§§4, 8): sniffer-only, provenance recorded, size-bounded.
- Guardian default policy (§5 matrix) confirmed by the maintainers
  2026-12-29; it is settled, not an assumption.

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
desktop interface is the desktop lane; Universal exposes contracts (§4–§6)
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
  `bits`, `format_source` (provenance, §4), plus format-specific
  facts (PE subsystem, Mach-O filetype, ELF interpreter presence,
  MZ relocation presence). The one non-header input it may use is
  the filename extension for the settled `.COM` rule (§4).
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
| Rocky / Torus interface | Desktop integration, file-manager hooks | desktop lane — do not touch |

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
| `format_source` | `magic`, `extension`, `descriptor`, `none` — how `format` was established (provenance); required in inspection output, and in any vector claiming `com` |
| `file_size` | Byte size; required in any vector claiming `com` (bounds below) |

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
4. `mz-dos` (arch `none`/`i386`, bits 16) or `com` (arch `none`,
   bits 16, `format_source: extension` only — see below) → `dos` /
   `dos-binary`.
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

The router never consults file extension: it is a pure function of
the descriptor. A `.exe` that is really an ELF routes native; an
extensionless PE routes to Wine. Sniffing is by magic/header only,
with exactly one settled exception, in the sniffer only:

**`.COM` extension assertion (settled, the maintainers 2026-12-29).** A
DOS `.COM` file is raw 16-bit code with no magic/header. The
sniffer may emit `format: com, arch: none, bits: 16,
format_source: extension` iff **all** of: no known magic matched,
the filename basename carries a `.com` extension (case-insensitive,
non-empty stem: `game.com`/`GAME.COM` yes; `.com`, `game.com.exe`,
and a `.com` directory component no), and size is 1..=65280 bytes
(the classic .COM load limit). Known magic always wins over the
extension. Empty/oversize `.com`, extensionless unknown bytes, and
any other extension stay `unknown` → `deny` / `unknown-format`.
`com` with any other `format_source` (`magic`/`descriptor`/`none`),
arch other than `none`, or size outside 1..=65280 is a contract
error, not a routable descriptor; `extension` provenance is valid
for `com` only. Provenance is carried honestly through inspection,
desktop-entry, and launcher output (`format_source: extension`) so
the user can see the format came from the name, not magic. Guardian
policy is unchanged: `.COM` gets the `dos` foreign defaults (§5),
`ask` capabilities still prompt. Known risk, accepted: a
misnamed/spoofed text file named `*.com` within the size bound gets
DOS-engine treatment instead of a clean refusal — mitigated by the
DOS sandbox + guardian asks, but it is still trusting a name.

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

Default policy (settled — confirmed by the maintainers on 2026-12-29):

- `native`: allow all (it is the user's own Linux software;
  Universal is not a sandbox for native code in milestone 1).
- Foreign engines (`wine`, `darling`, `dos` — including
  extension-sourced `.COM`, which takes `dos` defaults unchanged):
  `display` and `audio` allow; `fs-read-home` ask; `fs-write-home`,
  `network`, `clipboard`, `devices` ask; `fs-read-system` deny
  beyond the engine's own prefix/container; `spawn-process` deny
  outside the engine's process tree.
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

**Execute gate (normative).** An `ask` verdict is unresolved until
the user answers it (allow once / allow and remember per binary
hash / deny). No foreign engine (`wine`, `darling`, `dos`) may
execute a binary while any verdict in its plan is still an
unresolved `ask`. The only non-interactive resolution is an
explicit allow-once flag on that invocation —
`--accept-guardian-ask` on engines exposing `--exec`/`--execute` —
which accepts the plan's `ask` capabilities for that launch only:
it is never remembered, never upgrades a `deny` capability, and
never makes a later engine (`qemu`/`wasm`) approvable. Refusal is
fail-visible (nonzero exit, naming the unresolved asks) and
happens before any write: no prefix/container/sandbox creation,
no remembered-decision record, no partial plan side effects —
zero writes on refusal. `native` has no `ask` defaults and is not
gated. Conformance: `vectors/execute-gate/*.json` pin refuse /
accept / resolved / native, including `writes: "none"` on refusal.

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
- Execution is gated on the plan's guardian verdicts (§5 execute
  gate): every foreign engine's `--exec`/`--execute` path refuses
  an unresolved `ask` with zero writes unless the invocation
  carries the explicit allow-once `--accept-guardian-ask` flag.
  Documented and on-box proof commands for foreign engines must
  therefore pass `--accept-guardian-ask` explicitly; a proof
  command that omits it and still executes is non-conformant, not
  a convenience to preserve. Dry-run/plan printing is not gated —
  only execution is.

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
   (maintainers).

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
  Personal-use scope argues adopt; decision rests with the maintainers.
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

- **`.COM` extension routing: settled** (the maintainers 2026-12-29),
  normative in §4. No longer an open question; the accepted
  filename-spoof risk and its mitigations are recorded there.

Resolved in round 2 (no longer open): guardian engine set
(`native`/`wine`/`darling`/`dos` now, `qemu`/`wasm` later), Wine
i386 PE via WoW64, Wine prefix per-hash+app, and M1 living in
`universal-router` with no `universal-core` repo. Resolved
2026-12-29 (the maintainers): `.COM` extension routing (§4) and the
§5 guardian default matrix.

## 9. Conformance

`vectors/` holds JSON vectors; `crates/universal-spec-validator`
parses and schema-validates them (std-only Rust, hand-rolled JSON).
A change to §§4–6 is not done until vectors cover it and
`cargo test` passes in the validator crate. Vector kinds: `route`,
`guardian`, `launch-plan`, `pipeline` (including extension-sourced
`.COM` route/pipeline vectors pinning `format_source` provenance
and the 1..=65280 size bound, §4), and `execute-gate` (§§5–6
ask gate: exact nine verdicts, `ask` defaults may appear resolved
to allow/deny, `allow`/`deny` defaults are immutable, refusal
expects `writes: "none"`).

## 10. PROPOSAL — Universal OS layer (not settled, not implemented)

**Proposal only.** Nothing in this section is normative, no code,
vector, or validator rule implements it, and §7 milestones are
unchanged until the maintainers accept a slice of it. It sketches the layer
above the engines so its dependencies are named, not pre-empted.
The Rocky/Torus desktop interface is the desktop lane (§§1, 3):
Universal would expose contracts an interface can call and define
no UI, prompt design, or desktop behaviour here.

Proposed components, each consuming only §§4–6 contracts:

- **Launcher orchestration** (`universal-launcher`, name settled
  by 2026-12-30) — one entry point sequencing
  sniff → route → guardian (prompting unresolved `ask`s, §5) →
  plan → execute gate → engine, so callers never re-implement the
  pipeline or bypass the gate. File-manager / file-association /
  binfmt hooks would call this entry point; their registration
  mechanism is not chosen here.
- **Installer** (`universal-installer`, name settled
  2026-12-30) — per-app install records (binary identity, route,
  container/prefix location, guardian memory key), update handling
  when a new binary hash arrives, and uninstall that removes the
  record and its container. Install layout (per-user vs system,
  directory scheme) is not chosen here.
- **Session/desktop integration points** — the seams a desktop
  would need, named only: app entries/icons for installed foreign
  apps, ask-prompt delivery, display/clipboard/audio session
  services behind the §5 capabilities, and launch/error
  notification. What any of these look like in Rocky/Torus is
  the desktop design, not this spec's.

Decisions this proposal depends on — the first three are now
settled; the rest are none made here:

| Decision | Owner | Where it already sits |
|---|---|---|
| `.COM` extension routing | the maintainers | **settled 2026-12-29**, §4 normative |
| Guardian default policy confirmation | the maintainers | **settled 2026-12-29**, §5 matrix |
| Launcher / installer binary names | the maintainers | **settled 2026-12-30**: `universal-launcher` / `universal-installer` (repo home still open) |
| DOS engine choice | the maintainers | §8, M3 |
| Rocky/Torus desktop interface (incl. prompt UX) | the maintainers | §§1, 3, 7 — do not touch |
| Daemon vs no-daemon (prompts, prefix management) | the maintainers | §3 assumption, later |
| Binary identity / signer (hash vs Authenticode/codesign) | the maintainers | packaged: **settled 2026-12-30** `.uni` id, §11; bare binaries §8 open |
| Install layout, update/uninstall + prefix GC | the maintainers | §8 prefix lifecycle, extended |
| File-association / binfmt registration | the maintainers | new, launcher-dependent |
| Session-service scope (clipboard/display/audio depth) | the maintainers | §5 capabilities, §8 enforcement |

Until those are decided, the conformant surface stays §§4–6 plus
the execute gate; this section exists so the OS layer is discussed
against named decisions instead of accreting by accident.

## 11. `.uni` package format (settled 2026-12-30, prototype)

Universal's own package for a foreign binary. This settles binary
identity **for packaged apps** (§8 stays open for bare binaries):
the manifest `id` is the stable identity; the payload hash is
integrity only. An update (new `version`, new payload hash, same
`id`) keeps its container/prefix and guardian memory.

Layout, exact: magic `UNI1`, u32 LE manifest length (1..=65536),
UTF-8 manifest (`key=value` lines, canonical order, no duplicate
or unknown keys), then the payload bytes exactly — no trailing
bytes. Manifest keys: `schema=universal.uni/1`, `id` (reverse-DNS,
lowercase labels, path-safe by construction), `name`, `version`,
`engine` (`native`/`wine`/`darling`/`dos` — never qemu/wasm),
`caps` (comma list, subset of the §5 nine, no duplicates; requests
only, guardian still decides and a denied default stays denied),
`entry` (bare filename, no separators/traversal), `payload_len`,
`payload_sha256` (64 lowercase hex, verified on every parse;
mismatch = hard error, nothing unpacked or launched).

Identity/container: `uni:<id>` is the guardian memory key.
Container is keyed by `id` only: wine
`.local/share/universal/wine/<id>`, darling/dos
`.universal/containers/<engine>/<id>`, native none. (Bare-binary
per-hash+app prefix §6 is unchanged.)

Prototype: `universal-launcher uni pack|inspect|unpack` (unpack
verifies, refuses overwrite, never executes) and
`universal-installer uni plan` (verify + id-keyed container plan,
read-only). Signing/publisher trust, multi-file payloads, and
install/update/uninstall execution are not settled here.
