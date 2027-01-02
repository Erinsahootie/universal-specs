//! Validates Universal conformance vectors against AI-SPEC.md §§4–6.
//! Std-only; JSON parsing is hand-rolled and deliberately minimal
//! (objects, arrays, strings, numbers, bool, null — enough for vectors).
//! Headless: no UI. Vectors are the contract the router, guardian,
//! launcher, and GUI dialogs are checked against.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(BTreeMap<String, Json>),
}

impl Json {
    /// Look up a value by key; `None` when absent.
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(m) => m.get(key),
            _ => None,
        }
    }
    /// Stable string form used in JSON reports and the UI.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
    /// Numeric value, when this value is a number.
    pub fn as_num(&self) -> Option<f64> {
        match self {
            Json::Num(n) => Some(*n),
            _ => None,
        }
    }
}

/// Parse the input; errors name the failure in plain language.
pub fn parse(input: &str) -> Result<Json, String> {
    let bytes = input.as_bytes();
    let mut pos = 0usize;
    let v = value(bytes, &mut pos)?;
    ws(bytes, &mut pos);
    if pos != bytes.len() {
        return Err(format!("trailing bytes at {pos}"));
    }
    Ok(v)
}

/// Skip JSON whitespace at the cursor.
fn ws(b: &[u8], p: &mut usize) {
    while *p < b.len() && matches!(b[*p], b' ' | b'\t' | b'\n' | b'\r') {
        *p += 1;
    }
}

/// Parse one JSON value at the cursor.
fn value(b: &[u8], p: &mut usize) -> Result<Json, String> {
    ws(b, p);
    match b.get(*p) {
        Some(b'{') => {
            *p += 1;
            let mut map = BTreeMap::new();
            ws(b, p);
            if b.get(*p) == Some(&b'}') {
                *p += 1;
                return Ok(Json::Obj(map));
            }
            loop {
                let key = match value(b, p)? {
                    Json::Str(s) => s,
                    _ => return Err(format!("object key not a string at {p}")),
                };
                ws(b, p);
                if b.get(*p) != Some(&b':') {
                    return Err(format!("expected ':' at {p}"));
                }
                *p += 1;
                let v = value(b, p)?;
                if map.insert(key.clone(), v).is_some() {
                    return Err(format!("duplicate key {key:?}"));
                }
                ws(b, p);
                match b.get(*p) {
                    Some(b',') => *p += 1,
                    Some(b'}') => {
                        *p += 1;
                        return Ok(Json::Obj(map));
                    }
                    _ => return Err(format!("expected ',' or '}}' at {p}")),
                }
            }
        }
        Some(b'[') => {
            *p += 1;
            let mut items = Vec::new();
            ws(b, p);
            if b.get(*p) == Some(&b']') {
                *p += 1;
                return Ok(Json::Arr(items));
            }
            loop {
                items.push(value(b, p)?);
                ws(b, p);
                match b.get(*p) {
                    Some(b',') => *p += 1,
                    Some(b']') => {
                        *p += 1;
                        return Ok(Json::Arr(items));
                    }
                    _ => return Err(format!("expected ',' or ']' at {p}")),
                }
            }
        }
        Some(b'"') => Ok(Json::Str(string(b, p)?)),
        Some(b't') => lit(b, p, "true", Json::Bool(true)),
        Some(b'f') => lit(b, p, "false", Json::Bool(false)),
        Some(b'n') => lit(b, p, "null", Json::Null),
        Some(c) if *c == b'-' || c.is_ascii_digit() => {
            let start = *p;
            while *p < b.len() && matches!(b[*p], b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E') {
                *p += 1;
            }
            std::str::from_utf8(&b[start..*p])
                .map_err(|e| e.to_string())?
                .parse::<f64>()
                .map(Json::Num)
                .map_err(|e| e.to_string())
        }
        _ => Err(format!("unexpected byte at {p}")),
    }
}

/// Parse a JSON literal (`true`/`false`/`null`) at the cursor.
fn lit(b: &[u8], p: &mut usize, word: &str, v: Json) -> Result<Json, String> {
    if b[*p..].starts_with(word.as_bytes()) {
        *p += word.len();
        Ok(v)
    } else {
        Err(format!("bad literal at {p}"))
    }
}

/// Parse a JSON string at the cursor, resolving escapes.
fn string(b: &[u8], p: &mut usize) -> Result<String, String> {
    *p += 1; // opening quote
    let mut out = String::new();
    loop {
        match b.get(*p) {
            None => return Err("unterminated string".into()),
            Some(b'"') => {
                *p += 1;
                return Ok(out);
            }
            Some(b'\\') => {
                *p += 1;
                match b.get(*p) {
                    Some(b'"') => out.push('"'),
                    Some(b'\\') => out.push('\\'),
                    Some(b'/') => out.push('/'),
                    Some(b'n') => out.push('\n'),
                    Some(b't') => out.push('\t'),
                    Some(b'r') => out.push('\r'),
                    Some(b'b') => out.push('\u{8}'),
                    Some(b'f') => out.push('\u{c}'),
                    Some(b'u') => {
                        let hex = b.get(*p + 1..*p + 5).ok_or("short \\u escape")?;
                        let n = u32::from_str_radix(
                            std::str::from_utf8(hex).map_err(|e| e.to_string())?,
                            16,
                        )
                        .map_err(|e| e.to_string())?;
                        out.push(char::from_u32(n).ok_or("bad \\u scalar")?);
                        *p += 4;
                    }
                    _ => return Err(format!("bad escape at {p}")),
                }
                *p += 1;
            }
            Some(_) => {
                // Copy one UTF-8 char.
                let s = std::str::from_utf8(&b[*p..]).map_err(|e| e.to_string())?;
                let c = s.chars().next().ok_or("empty char")?;
                out.push(c);
                *p += c.len_utf8();
            }
        }
    }
}

// ---- Schema (AI-SPEC.md §§4–6) ----

pub const FORMATS: &[&str] = &["pe", "macho", "elf", "mz-dos", "com", "unknown"];
pub const ARCHES: &[&str] = &["x86_64", "i386", "aarch64", "arm", "other", "none"];
pub const ROUTES: &[&str] = &["native", "wine", "darling", "dos", "vm-later", "deny"];
pub const REASONS: &[&str] = &[
    "native-elf",
    "windows-pe",
    "macos-macho",
    "dos-binary",
    "unknown-format",
    "wrong-arch",
    "unsupported-arch",
];
pub const CAPABILITIES: &[&str] = &[
    "fs-read-home",
    "fs-write-home",
    "fs-read-system",
    "network",
    "spawn-process",
    "clipboard",
    "display",
    "audio",
    "devices",
];
pub const VERDICTS: &[&str] = &["allow", "ask", "deny"];
/// Guardian/launch-plan engines valid now (AI-SPEC.md §§5-6, settled round 2).
pub const ENGINES: &[&str] = &["native", "wine", "darling", "dos"];
/// Documented later engines: reserved names, not valid in vectors yet.
/// A guardian request naming them is not approvable (AI-SPEC.md §5):
/// never `allow`, never `ask`-approved, no granted capabilities.
pub const ENGINES_LATER: &[&str] = &["qemu", "wasm"];
/// Descriptor provenance (AI-SPEC.md §4, settled 2026-12-29):
/// how `format` was established. `extension` is valid for `com`
/// only; `com` is valid with `extension` only.
pub const FORMAT_SOURCES: &[&str] = &["magic", "extension", "descriptor", "none"];
/// Classic .COM load limit: extension-sourced `com` size bound (§4).
pub const COM_MAX_SIZE: u64 = 65280;

/// Default per-capability guardian verdict (AI-SPEC.md §5).
/// `native` allows all nine; foreign engines (`wine`/`darling`/`dos`)
/// allow `display`/`audio`, ask for `fs-read-home`, `fs-write-home`,
/// `network`, `clipboard`, `devices`, and deny `fs-read-system` /
/// `spawn-process`. Later (`qemu`/`wasm`) and unknown engines and
/// unknown capabilities have no approvable verdict: `None`.
pub fn default_guardian_verdict(engine: &str, cap: &str) -> Option<&'static str> {
    if !CAPABILITIES.contains(&cap) {
        return None;
    }
    match engine {
        "native" => Some("allow"),
        "wine" | "darling" | "dos" => Some(match cap {
            "display" | "audio" => "allow",
            "fs-read-system" | "spawn-process" => "deny",
            _ => "ask",
        }),
        _ => None,
    }
}

/// Bits coherence (§4 rule 7, as implemented by universal-router):
/// x86_64/aarch64 require 64, i386/arm require 32 (DOS on
/// none/i386 requires 16), other allows 32/64, none outside DOS
/// has no coherent bits.
fn bits_coherent(format: &str, arch: &str, bits: u64) -> bool {
    match arch {
        "x86_64" | "aarch64" => bits == 64,
        "i386" if matches!(format, "mz-dos" | "com") => bits == 16,
        "i386" | "arm" => bits == 32,
        "other" => matches!(bits, 32 | 64),
        "none" => matches!(format, "mz-dos" | "com") && bits == 16,
        _ => false,
    }
}

/// Reference router: AI-SPEC.md §4 rules, in order. Unknown format
/// denies first whatever arch/bits claim; then incoherent bits
/// deny `unsupported-arch` before any route/wrong-arch verdict
/// (elf/aarch64/32 is deny, not vm-later).
pub fn route(format: &str, arch: &str, bits: u64) -> (&'static str, &'static str) {
    if format == "unknown" {
        return ("deny", "unknown-format");
    }
    if !bits_coherent(format, arch, bits) {
        return ("deny", "unsupported-arch");
    }
    let x86 = matches!(arch, "x86_64" | "i386");
    match format {
        "elf" if x86 => ("native", "native-elf"),
        // Wine accepts i386 PE via WoW64; it is not amd64-only.
        "pe" if x86 => ("wine", "windows-pe"),
        "macho" if x86 => ("darling", "macos-macho"),
        "mz-dos" | "com" if matches!(arch, "none" | "i386") => ("dos", "dos-binary"),
        "elf" | "pe" | "macho" if matches!(arch, "aarch64" | "arm" | "other") => {
            ("vm-later", "wrong-arch")
        }
        _ => ("deny", "unsupported-arch"),
    }
}

/// Execute gate (§§5–6): a foreign engine must refuse to execute
/// while any guardian verdict is still an unresolved `ask`, unless
/// the caller explicitly accepts the asks for this one launch
/// (`--accept-guardian-ask`, allow-once, never remembered). The
/// flag resolves `ask` only — it never upgrades a `deny`, and
/// later engines (`qemu`/`wasm`) are not approvable at all: `None`.
/// Refusal happens before any write (no prefix/container/sandbox
/// creation, no remembered-decision record); execution writes only
/// what the launch plan already describes.
pub fn execute_allowed(
    engine: &str,
    unresolved_ask: bool,
    accept_guardian_ask: bool,
) -> Option<bool> {
    if !ENGINES.contains(&engine) {
        return None;
    }
    Some(!unresolved_ask || accept_guardian_ask)
}

/// Shared route-input validation for `route` and `pipeline` vectors.
/// Provenance (§4, settled 2026-12-29): `format_source`, when
/// present, must be in `FORMAT_SOURCES`; `extension` provenance is
/// valid for `com` only, and a `com` descriptor is valid only as
/// arch `none`, bits 16, `format_source: "extension"`, with
/// `file_size` in 1..=65280 — magic/descriptor-claimed `com`, an
/// oversize/empty `.com`, or missing provenance/size is a contract
/// error, not a routable descriptor. Known-magic formats may not
/// claim `extension`/`none` provenance; `unknown` may not claim
/// `magic`/`extension`.
fn route_input(doc: &Json) -> Result<(String, String, u64), String> {
    let input = doc.get("input").ok_or("missing input")?;
    let format = enum_field(input, "format", FORMATS)?;
    let arch = enum_field(input, "arch", ARCHES)?;
    let bits = input
        .get("bits")
        .and_then(Json::as_num)
        .ok_or("missing numeric bits")?;
    if ![0.0, 16.0, 32.0, 64.0].contains(&bits) {
        return Err(format!("bits {bits} not in 0/16/32/64"));
    }
    let source = match input.get("format_source") {
        Some(v) => Some(
            v.as_str()
                .filter(|s| FORMAT_SOURCES.contains(s))
                .ok_or_else(|| format!("format_source not in {FORMAT_SOURCES:?}"))?,
        ),
        None => None,
    };
    let file_size = match input.get("file_size") {
        Some(v) => {
            let n = v.as_num().ok_or("file_size must be a number")?;
            if n < 0.0 || n.fract() != 0.0 {
                return Err("file_size must be a non-negative integer".into());
            }
            Some(n as u64)
        }
        None => None,
    };
    if format == "com" {
        if arch != "none" || bits != 16.0 {
            return Err("com descriptor must be arch none, bits 16 (§4)".into());
        }
        if source != Some("extension") {
            return Err(
                "com requires format_source extension; magic/descriptor-claimed com \
                 is a contract error (§4)"
                    .into(),
            );
        }
        match file_size {
            Some(n) if (1..=COM_MAX_SIZE).contains(&n) => {}
            _ => {
                return Err(format!(
                    "com file_size must be in 1..={COM_MAX_SIZE} (§4), got {file_size:?}"
                ))
            }
        }
    } else if source == Some("extension") {
        return Err("format_source extension is valid for com only (§4)".into());
    } else if format == "unknown" && source == Some("magic") {
        return Err("unknown format cannot claim magic provenance (§4)".into());
    } else if format != "unknown" && source == Some("none") {
        return Err("known format cannot claim format_source none (§4)".into());
    }
    Ok((format, arch, bits as u64))
}

/// Required string field, or a plain-language error naming it.
fn req_str<'a>(v: &'a Json, key: &str) -> Result<&'a str, String> {
    v.get(key)
        .and_then(Json::as_str)
        .ok_or_else(|| format!("missing or non-string field {key:?}"))
}

/// Required enum field validated against the allowed set.
fn enum_field(v: &Json, key: &str, allowed: &[&str]) -> Result<String, String> {
    let s = req_str(v, key)?;
    if allowed.contains(&s) {
        Ok(s.to_string())
    } else {
        Err(format!("field {key:?} = {s:?} not in {allowed:?}"))
    }
}

/// Validate a per-capability verdict map for `engine` against the
/// §5 defaults. With `exact`, the map must cover all nine
/// capabilities (guardian vectors); otherwise it may be a subset
/// (launch-plan guardian map), but every listed verdict must still
/// equal the default for that engine — a plan may not upgrade an
/// `ask`/`deny` capability to `allow`, or downgrade an `allow`.
fn verdict_map(v: &Json, engine: &str, exact: bool) -> Result<(), String> {
    match v {
        Json::Obj(m) => {
            if exact && m.len() != CAPABILITIES.len() {
                return Err(format!(
                    "guardian verdicts must cover exactly the nine capabilities, got {}",
                    m.len()
                ));
            }
            for cap in CAPABILITIES {
                if exact && !m.contains_key(*cap) {
                    return Err(format!("guardian verdicts missing capability {cap:?}"));
                }
            }
            for (cap, verdict) in m {
                if !CAPABILITIES.contains(&cap.as_str()) {
                    return Err(format!("unknown capability {cap:?}"));
                }
                let verdict = verdict.as_str().ok_or("verdict not a string")?;
                if !VERDICTS.contains(&verdict) {
                    return Err(format!("verdict {verdict:?} for {cap:?} invalid"));
                }
                let want = default_guardian_verdict(engine, cap).ok_or_else(|| {
                    format!("engine {engine:?} is not approvable; no guardian verdicts (§5)")
                })?;
                if verdict != want {
                    return Err(format!(
                        "verdict {verdict:?} for {cap:?} on {engine:?} != §5 default {want:?}"
                    ));
                }
            }
            Ok(())
        }
        _ => Err("verdicts not an object".into()),
    }
}

/// Validate one vector document. Returns its `name` on success.
pub fn validate(doc: &Json) -> Result<String, String> {
    let kind = req_str(doc, "kind")?;
    let name = req_str(doc, "name")?.to_string();
    match kind {
        "route" => {
            let (format, arch, bits) = route_input(doc)?;
            let expect = doc.get("expect").ok_or("missing expect")?;
            let want_route = enum_field(expect, "route", ROUTES)?;
            let want_reason = enum_field(expect, "reason", REASONS)?;
            let (got_route, got_reason) = route(&format, &arch, bits);
            if got_route != want_route || got_reason != want_reason {
                return Err(format!(
                    "route mismatch: vector says {want_route}/{want_reason}, \
                     spec rules give {got_route}/{got_reason}"
                ));
            }
        }
        "guardian" => {
            // Keyed by engine; qemu/wasm are later-only, not
            // approvable, and rejected here. Verdicts must cover
            // exactly the nine capabilities at their §5 defaults.
            let engine = enum_field(doc, "engine", ENGINES)?;
            verdict_map(
                doc.get("verdicts").ok_or("missing verdicts")?,
                &engine,
                true,
            )?;
        }
        "pipeline" => {
            // Dry-run end-to-end (§§4-6): descriptor -> route ->
            // guardian verdicts -> plan-or-no-plan. Nothing here
            // executes; it pins that the three stages agree.
            // Routable: guardian is exactly the nine §5 defaults
            // for engine == route, and a plan must be produced.
            // deny/vm-later: no guardian verdicts, no plan.
            let (format, arch, bits) = route_input(doc)?;
            let expect = doc.get("expect").ok_or("missing expect")?;
            let want_route = enum_field(expect, "route", ROUTES)?;
            let want_reason = enum_field(expect, "reason", REASONS)?;
            let (got_route, got_reason) = route(&format, &arch, bits);
            if got_route != want_route || got_reason != want_reason {
                return Err(format!(
                    "pipeline route mismatch: vector says {want_route}/{want_reason}, \
                     spec rules give {got_route}/{got_reason}"
                ));
            }
            let plan = match expect.get("plan") {
                Some(Json::Bool(b)) => *b,
                _ => return Err("pipeline expect.plan must be a boolean".into()),
            };
            let guardian = expect.get("guardian").ok_or("missing expect.guardian")?;
            if ENGINES.contains(&got_route) {
                if !plan {
                    return Err("routable pipeline must produce a plan (§6)".into());
                }
                verdict_map(guardian, got_route, true)?;
            } else {
                if plan {
                    return Err("deny/vm-later pipeline never produces a plan (§6)".into());
                }
                if !matches!(guardian, Json::Null) {
                    return Err("deny/vm-later pipeline has no guardian verdicts (§5)".into());
                }
            }
        }
        "launch-plan" => {
            let plan = doc.get("plan").ok_or("missing plan")?;
            let r = enum_field(plan, "route", ROUTES)?;
            if r == "deny" || r == "vm-later" {
                return Err("a deny/vm-later decision never produces a plan (§6)".into());
            }
            let engine = enum_field(plan, "engine", ENGINES)?;
            if engine != r {
                return Err(format!("route {r:?} != engine {engine:?} (§6)"));
            }
            match plan.get("argv") {
                Some(Json::Arr(a)) if !a.is_empty() && a.iter().all(|x| x.as_str().is_some()) => {}
                _ => return Err("argv must be a non-empty string array".into()),
            }
            match plan.get("env") {
                Some(Json::Obj(m)) if m.values().all(|x| x.as_str().is_some()) => {}
                _ => return Err("env must be a string map".into()),
            }
            req_str(plan, "cwd")?;
            match plan.get("container_dir") {
                Some(Json::Null) | Some(Json::Str(_)) => {}
                _ => return Err("container_dir must be string or null".into()),
            }
            // §6: container_dir is null for native, the
            // prefix/container/sandbox dir for foreign engines.
            match (engine.as_str(), plan.get("container_dir")) {
                ("native", Some(Json::Null)) => {}
                ("native", _) => return Err("native plan container_dir must be null (§6)".into()),
                (_, Some(Json::Str(d))) if !d.is_empty() => {}
                _ => return Err("foreign plan needs a container_dir (§6)".into()),
            }
            if engine == "wine" {
                // Settled: prefix per-hash+app, <app>-<binary-hash> (§6).
                let dir = plan
                    .get("container_dir")
                    .and_then(Json::as_str)
                    .ok_or("wine plan needs container_dir (prefix)")?;
                let base = dir.rsplit('/').next().unwrap_or("");
                let (app, hash) = base
                    .rsplit_once('-')
                    .ok_or("wine prefix must be <app>-<binary-hash> (per-hash+app)")?;
                if app.is_empty() || hash.len() < 8 || !hash.chars().all(|c| c.is_ascii_hexdigit())
                {
                    return Err("wine prefix must be <app>-<binary-hash> (per-hash+app)".into());
                }
                let prefix = plan
                    .get("env")
                    .and_then(|e| e.get("WINEPREFIX"))
                    .and_then(Json::as_str)
                    .ok_or("wine plan needs env.WINEPREFIX")?;
                if prefix != dir {
                    return Err("env.WINEPREFIX must equal container_dir (§6)".into());
                }
            }
            verdict_map(
                plan.get("guardian").ok_or("missing guardian")?,
                &engine,
                false,
            )?;
            let limits = plan.get("limits").ok_or("missing limits")?;
            for k in ["timeout_secs", "memory_mb"] {
                match limits.get(k).and_then(Json::as_num) {
                    Some(n) if n >= 0.0 => {}
                    _ => return Err(format!("limits.{k} must be a number >= 0")),
                }
            }
        }
        "execute-gate" => {
            // §§5-6 execute gate: exact nine verdicts, where an
            // `ask` default may already be resolved to allow/deny
            // (prompt / remembered decision) but `allow`/`deny`
            // defaults are immutable. Unresolved ask + no explicit
            // accept flag => refuse, zero writes.
            let engine = enum_field(doc, "engine", ENGINES)?;
            let guardian = doc.get("guardian").ok_or("missing guardian")?;
            let map = match guardian {
                Json::Obj(m) if m.len() == CAPABILITIES.len() => m,
                _ => {
                    return Err("execute-gate guardian must cover exactly nine capabilities".into())
                }
            };
            let mut unresolved_ask = false;
            for cap in CAPABILITIES {
                let verdict = map
                    .get(*cap)
                    .and_then(Json::as_str)
                    .ok_or_else(|| format!("execute-gate guardian missing {cap:?}"))?;
                if !VERDICTS.contains(&verdict) {
                    return Err(format!("verdict {verdict:?} for {cap:?} invalid"));
                }
                let default = default_guardian_verdict(&engine, cap)
                    .ok_or_else(|| format!("engine {engine:?} is not approvable (§5)"))?;
                let resolved_ask = default == "ask" && matches!(verdict, "allow" | "deny");
                if verdict != default && !resolved_ask {
                    return Err(format!(
                        "verdict {verdict:?} for {cap:?} on {engine:?} neither §5 default \
                         {default:?} nor a resolved ask"
                    ));
                }
                unresolved_ask |= verdict == "ask";
            }
            let accept = match doc.get("accept_guardian_ask") {
                Some(Json::Bool(b)) => *b,
                _ => return Err("accept_guardian_ask must be a boolean".into()),
            };
            let expect = doc.get("expect").ok_or("missing expect")?;
            let want_execute = match expect.get("execute") {
                Some(Json::Bool(b)) => *b,
                _ => return Err("expect.execute must be a boolean".into()),
            };
            let want_writes = enum_field(expect, "writes", &["none", "per-plan"])?;
            let got_execute = execute_allowed(&engine, unresolved_ask, accept)
                .ok_or_else(|| format!("engine {engine:?} is not approvable (§5)"))?;
            if got_execute != want_execute {
                return Err(format!(
                    "execute-gate mismatch: vector says execute={want_execute}, §§5-6 give \
                     {got_execute} (unresolved_ask={unresolved_ask}, accept={accept})"
                ));
            }
            let got_writes = if got_execute { "per-plan" } else { "none" };
            if got_writes != want_writes {
                return Err(format!(
                    "execute-gate writes mismatch: vector says {want_writes:?}, §§5-6 give \
                     {got_writes:?} (refusal writes nothing)"
                ));
            }
        }
        other => return Err(format!("unknown vector kind {other:?}")),
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// See module header for this component's role.
    fn vectors_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../vectors")
    }

    /// See module header for this component's role.
    fn all_vectors() -> Vec<(PathBuf, String)> {
        let mut out = Vec::new();
        for sub in [
            "route",
            "guardian",
            "launch-plan",
            "pipeline",
            "execute-gate",
        ] {
            let dir = vectors_dir().join(sub);
            let mut entries: Vec<_> = std::fs::read_dir(&dir)
                .unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "json"))
                .collect();
            entries.sort();
            for p in entries {
                let text = std::fs::read_to_string(&p).unwrap();
                out.push((p, text));
            }
        }
        out
    }

    #[test]
    fn every_vector_parses_and_validates() {
        let vectors = all_vectors();
        assert_eq!(
            vectors.len(),
            35,
            "expected 35 vectors, got {}",
            vectors.len()
        );
        for (path, text) in &vectors {
            let doc = parse(text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            validate(&doc).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        }
    }

    #[test]
    fn route_coverage_includes_required_cases() {
        let names: Vec<String> = all_vectors()
            .iter()
            .filter_map(|(_, t)| parse(t).ok())
            .filter(|d| d.get("kind").and_then(Json::as_str) == Some("route"))
            .filter_map(|d| d.get("name").and_then(Json::as_str).map(String::from))
            .collect();
        for required in [
            "pe32plus-x64",
            "pe32-i386",
            "macho64-x64",
            "elf64-x64",
            "mz-dos",
            "com-extension",
            "elf32-i386",
            "macho32-i386",
            "unknown",
            "pe32plus-arm64-wrong-arch",
        ] {
            assert!(names.iter().any(|n| n == required), "missing {required}");
        }
    }

    #[test]
    fn router_rules() {
        assert_eq!(route("elf", "x86_64", 64), ("native", "native-elf"));
        // i386 PE -> Wine via WoW64, not amd64-only.
        assert_eq!(route("pe", "i386", 32), ("wine", "windows-pe"));
        assert_eq!(route("pe", "x86_64", 64), ("wine", "windows-pe"));
        assert_eq!(route("macho", "aarch64", 64), ("vm-later", "wrong-arch"));
        assert_eq!(route("elf", "none", 64), ("deny", "unsupported-arch"));
        assert_eq!(route("unknown", "none", 0), ("deny", "unknown-format"));
        assert_eq!(route("com", "none", 16), ("dos", "dos-binary"));
        // i386 is native/darling too, not wine-only (§4 rules 1, 3).
        assert_eq!(route("elf", "i386", 32), ("native", "native-elf"));
        assert_eq!(route("macho", "i386", 32), ("darling", "macos-macho"));
        // Bits coherence (§4 rule 7): incoherent denies before route.
        assert_eq!(route("elf", "x86_64", 32), ("deny", "unsupported-arch"));
        assert_eq!(route("elf", "aarch64", 32), ("deny", "unsupported-arch"));
        assert_eq!(route("elf", "aarch64", 64), ("vm-later", "wrong-arch"));
        assert_eq!(route("pe", "i386", 64), ("deny", "unsupported-arch"));
        assert_eq!(route("mz-dos", "i386", 16), ("dos", "dos-binary"));
        assert_eq!(route("mz-dos", "x86_64", 64), ("deny", "unsupported-arch"));
        assert_eq!(route("unknown", "x86_64", 64), ("deny", "unknown-format"));
        assert_eq!(ENGINES, ["native", "wine", "darling", "dos"]);
        assert_eq!(ENGINES_LATER, ["qemu", "wasm"]);
    }

    #[test]
    fn validator_rejects_bad_vectors() {
        for bad in [
            // wrong expected route
            r#"{"kind":"route","name":"x","input":{"format":"pe","arch":"x86_64","bits":64},"expect":{"route":"darling","reason":"macos-macho"}}"#,
            // enum outside schema
            r#"{"kind":"route","name":"x","input":{"format":"zip","arch":"x86_64","bits":64},"expect":{"route":"deny","reason":"unknown-format"}}"#,
            // unknown capability
            r#"{"kind":"guardian","name":"x","engine":"wine","verdicts":{"root":"allow"}}"#,
            // qemu/wasm are documented later, not guardian engines yet
            r#"{"kind":"guardian","name":"x","engine":"qemu","verdicts":{"display":"allow"}}"#,
            r#"{"kind":"guardian","name":"x","engine":"wasm","verdicts":{"display":"allow"}}"#,
            // deny/vm-later must not have a plan
            r#"{"kind":"launch-plan","name":"x","plan":{"route":"deny","engine":"native","argv":["x"],"env":{},"cwd":"/","container_dir":null,"guardian":{},"limits":{"timeout_secs":0,"memory_mb":0}}}"#,
            r#"{"kind":"launch-plan","name":"x","plan":{"route":"vm-later","engine":"dos","argv":["x"],"env":{},"cwd":"/","container_dir":null,"guardian":{},"limits":{"timeout_secs":0,"memory_mb":0}}}"#,
            // route/engine mismatch
            r#"{"kind":"launch-plan","name":"x","plan":{"route":"wine","engine":"darling","argv":["x"],"env":{},"cwd":"/","container_dir":null,"guardian":{},"limits":{"timeout_secs":0,"memory_mb":0}}}"#,
            // guardian vector must cover exactly the nine capabilities
            r#"{"kind":"guardian","name":"x","engine":"wine","verdicts":{"display":"allow"}}"#,
            // guardian verdicts must equal the §5 defaults (no upgrades)
            r#"{"kind":"guardian","name":"x","engine":"wine","verdicts":{"display":"allow","audio":"allow","fs-read-home":"allow","fs-write-home":"ask","network":"ask","clipboard":"ask","devices":"ask","fs-read-system":"deny","spawn-process":"deny"}}"#,
            r#"{"kind":"guardian","name":"x","engine":"native","verdicts":{"display":"allow","audio":"allow","fs-read-home":"allow","fs-write-home":"allow","network":"ask","clipboard":"allow","devices":"allow","fs-read-system":"allow","spawn-process":"allow"}}"#,
            // launch-plan guardian map may be a subset, but may not
            // upgrade a deny/ask capability to allow
            r#"{"kind":"launch-plan","name":"x","plan":{"route":"wine","engine":"wine","argv":["wine","/a/example.exe"],"env":{"WINEPREFIX":"/p/example-0123456789abcdef"},"cwd":"/p/example-0123456789abcdef","container_dir":"/p/example-0123456789abcdef","guardian":{"spawn-process":"allow"},"limits":{"timeout_secs":0,"memory_mb":0}}}"#,
            r#"{"kind":"launch-plan","name":"x","plan":{"route":"darling","engine":"darling","argv":["darling","/a/app"],"env":{},"cwd":"/c","container_dir":"/c","guardian":{"network":"allow"},"limits":{"timeout_secs":0,"memory_mb":0}}}"#,
            // per-app-only Wine prefix is not per-hash+app
            r#"{"kind":"launch-plan","name":"x","plan":{"route":"wine","engine":"wine","argv":["wine","/a/example.exe"],"env":{"WINEPREFIX":"/p/example"},"cwd":"/p/example","container_dir":"/p/example","guardian":{},"limits":{"timeout_secs":0,"memory_mb":0}}}"#,
            // native plan must not claim a container; foreign must have one
            r#"{"kind":"launch-plan","name":"x","plan":{"route":"native","engine":"native","argv":["/a/app"],"env":{},"cwd":"/a","container_dir":"/c","guardian":{},"limits":{"timeout_secs":0,"memory_mb":0}}}"#,
            r#"{"kind":"launch-plan","name":"x","plan":{"route":"dos","engine":"dos","argv":["dosbox","/a/app"],"env":{},"cwd":"/c","container_dir":null,"guardian":{},"limits":{"timeout_secs":0,"memory_mb":0}}}"#,
            // pipeline: routable without plan / with upgraded guardian
            r#"{"kind":"pipeline","name":"x","input":{"format":"elf","arch":"x86_64","bits":64},"expect":{"route":"native","reason":"native-elf","plan":false,"guardian":null}}"#,
            r#"{"kind":"pipeline","name":"x","input":{"format":"pe","arch":"x86_64","bits":64},"expect":{"route":"wine","reason":"windows-pe","plan":true,"guardian":{"display":"allow"}}}"#,
            // pipeline: deny/vm-later with plan or guardian verdicts
            r#"{"kind":"pipeline","name":"x","input":{"format":"unknown","arch":"none","bits":0},"expect":{"route":"deny","reason":"unknown-format","plan":true,"guardian":null}}"#,
            r#"{"kind":"pipeline","name":"x","input":{"format":"pe","arch":"aarch64","bits":64},"expect":{"route":"vm-later","reason":"wrong-arch","plan":false,"guardian":{"display":"allow"}}}"#,
            // pipeline: incoherent bits claimed routable
            r#"{"kind":"pipeline","name":"x","input":{"format":"elf","arch":"x86_64","bits":32},"expect":{"route":"native","reason":"native-elf","plan":true,"guardian":null}}"#,
            // execute gate: unresolved ask must refuse, zero writes (§§5-6)
            r#"{"kind":"execute-gate","name":"x","engine":"wine","guardian":{"display":"allow","audio":"allow","fs-read-home":"ask","fs-write-home":"ask","network":"ask","clipboard":"ask","devices":"ask","fs-read-system":"deny","spawn-process":"deny"},"accept_guardian_ask":false,"expect":{"execute":true,"writes":"per-plan"}}"#,
            r#"{"kind":"execute-gate","name":"x","engine":"dos","guardian":{"display":"allow","audio":"allow","fs-read-home":"ask","fs-write-home":"ask","network":"ask","clipboard":"ask","devices":"ask","fs-read-system":"deny","spawn-process":"deny"},"accept_guardian_ask":false,"expect":{"execute":false,"writes":"per-plan"}}"#,
            // explicit accept is allow-once: it does execute
            r#"{"kind":"execute-gate","name":"x","engine":"darling","guardian":{"display":"allow","audio":"allow","fs-read-home":"ask","fs-write-home":"ask","network":"ask","clipboard":"ask","devices":"ask","fs-read-system":"deny","spawn-process":"deny"},"accept_guardian_ask":true,"expect":{"execute":false,"writes":"none"}}"#,
            // later engines are not approvable, flag or not
            r#"{"kind":"execute-gate","name":"x","engine":"qemu","guardian":{"display":"allow","audio":"allow","fs-read-home":"ask","fs-write-home":"ask","network":"ask","clipboard":"ask","devices":"ask","fs-read-system":"deny","spawn-process":"deny"},"accept_guardian_ask":true,"expect":{"execute":true,"writes":"per-plan"}}"#,
            // accept flag / resolution never upgrades a deny default
            r#"{"kind":"execute-gate","name":"x","engine":"wine","guardian":{"display":"allow","audio":"allow","fs-read-home":"allow","fs-write-home":"allow","network":"allow","clipboard":"allow","devices":"allow","fs-read-system":"deny","spawn-process":"allow"},"accept_guardian_ask":true,"expect":{"execute":true,"writes":"per-plan"}}"#,
            // .COM provenance/size contract (§4): magic-claimed com
            r#"{"kind":"route","name":"x","input":{"format":"com","arch":"none","bits":16,"format_source":"magic","file_size":100},"expect":{"route":"dos","reason":"dos-binary"}}"#,
            // com without provenance or size
            r#"{"kind":"route","name":"x","input":{"format":"com","arch":"none","bits":16},"expect":{"route":"dos","reason":"dos-binary"}}"#,
            // empty and oversize .com stay unknown/deny, never dos
            r#"{"kind":"route","name":"x","input":{"format":"com","arch":"none","bits":16,"format_source":"extension","file_size":0},"expect":{"route":"dos","reason":"dos-binary"}}"#,
            r#"{"kind":"route","name":"x","input":{"format":"com","arch":"none","bits":16,"format_source":"extension","file_size":65281},"expect":{"route":"dos","reason":"dos-binary"}}"#,
            // extension provenance is com-only; known magic wins
            r#"{"kind":"route","name":"x","input":{"format":"elf","arch":"x86_64","bits":64,"format_source":"extension","file_size":100},"expect":{"route":"native","reason":"native-elf"}}"#,
            // com arch is none only
            r#"{"kind":"route","name":"x","input":{"format":"com","arch":"i386","bits":16,"format_source":"extension","file_size":100},"expect":{"route":"dos","reason":"dos-binary"}}"#,
            // pipeline com with upgraded guardian (dos defaults unchanged)
            r#"{"kind":"pipeline","name":"x","input":{"format":"com","arch":"none","bits":16,"format_source":"extension","file_size":100},"expect":{"route":"dos","reason":"dos-binary","plan":true,"guardian":{"display":"allow","audio":"allow","fs-read-home":"allow","fs-write-home":"ask","network":"ask","clipboard":"ask","devices":"ask","fs-read-system":"deny","spawn-process":"deny"}}}"#,
            // missing explicit accept flag is not an implicit yes
            r#"{"kind":"execute-gate","name":"x","engine":"wine","guardian":{"display":"allow","audio":"allow","fs-read-home":"ask","fs-write-home":"ask","network":"ask","clipboard":"ask","devices":"ask","fs-read-system":"deny","spawn-process":"deny"},"expect":{"execute":false,"writes":"none"}}"#,
        ] {
            let doc = parse(bad).unwrap();
            assert!(validate(&doc).is_err(), "should reject: {bad}");
        }
    }

    #[test]
    fn guardian_default_table_matches_spec_section_5() {
        assert_eq!(CAPABILITIES.len(), 9);
        for cap in CAPABILITIES {
            assert_eq!(default_guardian_verdict("native", cap), Some("allow"));
            // qemu/wasm: not approvable, no verdict at all.
            assert_eq!(default_guardian_verdict("qemu", cap), None);
            assert_eq!(default_guardian_verdict("wasm", cap), None);
        }
        for engine in ["wine", "darling", "dos"] {
            for (cap, want) in [
                ("fs-read-home", "ask"),
                ("fs-write-home", "ask"),
                ("fs-read-system", "deny"),
                ("network", "ask"),
                ("spawn-process", "deny"),
                ("clipboard", "ask"),
                ("display", "allow"),
                ("audio", "allow"),
                ("devices", "ask"),
            ] {
                assert_eq!(default_guardian_verdict(engine, cap), Some(want));
            }
        }
        assert_eq!(default_guardian_verdict("wine", "fs-home"), None);
        assert_eq!(default_guardian_verdict("nope", "display"), None);
    }

    #[test]
    fn execute_gate_rules() {
        for engine in ["wine", "darling", "dos"] {
            // Unresolved ask refuses without the explicit flag.
            assert_eq!(execute_allowed(engine, true, false), Some(false));
            // Explicit accept is allow-once for that launch.
            assert_eq!(execute_allowed(engine, true, true), Some(true));
            // Resolved asks need no flag.
            assert_eq!(execute_allowed(engine, false, false), Some(true));
        }
        assert_eq!(execute_allowed("native", false, false), Some(true));
        // Later engines: not approvable even with the flag.
        assert_eq!(execute_allowed("qemu", false, true), None);
        assert_eq!(execute_allowed("wasm", true, true), None);
    }

    #[test]
    fn json_parser_basics() {
        assert!(parse(r#"{"a":[1,true,null,"x\né"]}"#).is_ok());
        assert!(
            parse(r#"{"a":1,"a":2}"#).is_err(),
            "duplicate keys rejected"
        );
        assert!(parse("{").is_err());
        assert!(parse("{} extra").is_err());
    }
}
