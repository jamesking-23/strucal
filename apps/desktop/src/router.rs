//! Tier 1 of the StruCal Assistant on the desktop: an offline intent router.
//!
//! The web edition embeds each message with a local bge-small-en-v1.5 model; the native build carries no ONNX runtime,
//! so this router uses the same intent bank in lexical form (keywords plus regular-expression parameter extraction).
//! Every number in an answer comes from the deterministic engine (`strucal_engine::quick` or the current result).
//! Messages that match no intent go to the online assistant (Tier 3) when signed in. The desktop sends no embedding,
//! so its questions are answered fresh and are not written to the shared cache.
use regex::Regex;
use serde_json::{json, Value};
use std::sync::OnceLock;
use strucal_engine::module::{ModDef, ModResult};

/// What the window should do with a routed message.
#[derive(Debug, PartialEq)]
pub enum Action {
    /// Show this plain-text answer (offline, engine-computed).
    Text(String),
    /// Open module `idx` and show the message.
    Open(usize, String),
    /// Set field `field` of the current module to `value` and re-run.
    Set(usize, f64, String),
    /// Restore the current module's default inputs.
    Reset(String),
    /// No offline intent matched: ask the online assistant.
    Online,
}

pub struct Ctx<'a> {
    pub defs: &'a [ModDef],
    pub mi: usize,
    pub mode: &'a str,
    pub result: Option<&'a ModResult>,
}

fn re(cell: &'static OnceLock<Regex>, pat: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pat).expect("valid router pattern"))
}
macro_rules! rx {
    ($pat:expr) => {{
        static CELL: OnceLock<Regex> = OnceLock::new();
        re(&CELL, $pat)
    }};
}

fn num(s: &str) -> f64 {
    s.replace(',', ".").parse().unwrap_or(f64::NAN)
}
fn fmt(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e12 {
        format!("{x:.0}")
    } else {
        format!("{x:.3}").trim_end_matches('0').trim_end_matches('.').to_string()
    }
}
fn pct(u: f64) -> String {
    format!("{:.0}%", u * 100.0)
}

// ---------- parameter extraction (mirrors apps/web/lib/assistant/params.ts) ----------

#[derive(Debug, PartialEq)]
pub struct Bars {
    pub n: f64,
    pub dia: f64,
    pub spacing: Option<f64>,
}

pub fn bars(msg: &str) -> Option<Bars> {
    let s = msg.replace(['Ø', 'ø', '⌀'], "φ");
    if let Some(c) = rx!(r"(\d{1,2})\s*(?:no\.?\s*|x\s*|×\s*)?[HhTtYy](\d{1,2})\b").captures(&s) {
        return Some(Bars { n: num(&c[1]), dia: num(&c[2]), spacing: None });
    }
    if let Some(c) = rx!(r"(?i)(?:^|[^a-z])[htyφ]\s?(\d{1,2})\s*(?:@|at|c/c|centres|spacing)\s*(\d{2,3})").captures(&s) {
        return Some(Bars { n: 1.0, dia: num(&c[1]), spacing: Some(num(&c[2])) });
    }
    if let Some(c) = rx!(r"(?i)(?:^|[^a-z])[htyφ]\s?(\d{1,2})\b").captures(&s) {
        return Some(Bars { n: 1.0, dia: num(&c[1]), spacing: None });
    }
    rx!(r"(?i)(\d{1,2})\s*mm\s*(?:diameter\s*)?bars?").captures(&s).map(|c| Bars { n: 1.0, dia: num(&c[1]), spacing: None })
}
pub fn concrete_fck(msg: &str) -> Option<f64> {
    if let Some(c) = rx!(r"(?i)\bC\s?(\d{2})(?:\s*/\s*\d{2})?\b").captures(msg) {
        return Some(num(&c[1]));
    }
    let lower = msg.to_lowercase();
    rx!(r"(?i)(?:grade|class)\s*(\d{2})").captures(msg).filter(|_| lower.contains("concrete")).map(|c| num(&c[1]))
}
pub fn steel_fy(msg: &str) -> Option<f64> {
    rx!(r"(?i)\bS\s?(235|275|355|460)\b").captures(msg).map(|c| num(&c[1]))
}
fn unit(u: &str) -> Option<&'static str> {
    let t = u.trim().to_lowercase();
    Some(match t.as_str() {
        "knm" | "kn·m" | "kn.m" => "kNm",
        "kn" | "kilonewton" | "kilonewtons" => "kN",
        "kip" | "kips" | "k" => "kip",
        "kipft" | "kip·ft" | "kip-ft" | "kft" => "kipft",
        "lbf" | "lb" | "lbs" | "pound" | "pounds" => "lbf",
        "tonne" | "tonnes" | "t" => "tonne",
        "mpa" | "n/mm2" | "n/mm²" => "MPa",
        "kpa" | "kn/m2" | "kn/m²" => "kPa",
        "psi" => "psi",
        "ksi" => "ksi",
        "psf" => "psf",
        "mm" | "millimetre" | "millimetres" | "millimeter" | "millimeters" => "mm",
        "m" | "metre" | "metres" | "meter" | "meters" => "m",
        "in" | "inch" | "inches" | "\"" => "in",
        "ft" | "feet" | "foot" | "'" => "ft",
        "mm2" | "mm²" => "mm2",
        "in2" | "in²" => "in2",
        _ => return None,
    })
}
pub fn conversion(msg: &str) -> Option<(f64, &'static str, &'static str)> {
    let m = msg.replace("kip ft", "kipft").replace("kip-ft", "kipft");
    if let Some(c) = rx!(r#"(?i)(-?\d+(?:[.,]\d+)?)\s*([a-z²"'·./0-9]+?)\s+(?:to|in|into|as)\s+([a-z²"'·./0-9]+)"#).captures(&m) {
        if let (Some(f), Some(t)) = (unit(&c[2]), unit(&c[3])) {
            return Some((num(&c[1]), f, t));
        }
    }
    let c = rx!(r#"(?i)how many\s+([a-z²"']+)\s+(?:is|are|in)\s+(-?\d+(?:[.,]\d+)?)\s*([a-z²"'·./]+)"#).captures(&m)?;
    Some((num(&c[2]), unit(&c[3])?, unit(&c[1])?))
}
fn span_m(v: &str, u: &str) -> f64 {
    if u.eq_ignore_ascii_case("mm") {
        num(v) / 1000.0
    } else {
        num(v)
    }
}
pub fn udl(msg: &str) -> Option<(f64, f64)> {
    let w = rx!(r"(?i)(\d+(?:[.,]\d+)?)\s*kn\s*/\s*m(?:[^²2]|$)").captures(msg)?;
    let sp = rx!(r"(?i)(?:span|over|length|l\s*=)\s*(?:of\s*)?(?:a\s*)?(\d+(?:[.,]\d+)?)\s*(mm|m)\b")
        .captures(msg)
        .or_else(|| rx!(r"(?i)(\d+(?:[.,]\d+)?)\s*(mm|m)\s*(?:span|long)").captures(msg))?;
    Some((num(&w[1]), span_m(&sp[1], &sp[2])))
}
pub fn point_load(msg: &str) -> Option<(f64, f64)> {
    let p = rx!(r"(?i)(\d+(?:[.,]\d+)?)\s*kn(?:\s|$|[^/m])").captures(msg)?;
    let sp = rx!(r"(?i)(\d+(?:[.,]\d+)?)\s*(mm|m)\b").captures(msg)?;
    Some((num(&p[1]), span_m(&sp[1], &sp[2])))
}
pub fn section(msg: &str) -> Option<(f64, f64)> {
    rx!(r"(?i)(\d{2,4})\s*(?:x|×|by)\s*(\d{2,4})").captures(msg).map(|c| (num(&c[1]), num(&c[2])))
}
pub fn gkqk(msg: &str) -> Option<(f64, f64)> {
    let g = rx!(r"(?i)(?:gk|g_k|dead(?:\s*load)?|permanent)\s*(?:=|of|is)?\s*(\d+(?:[.,]\d+)?)").captures(msg)?;
    let q = rx!(r"(?i)(?:qk|q_k|live(?:\s*load)?|imposed|variable)\s*(?:=|of|is)?\s*(\d+(?:[.,]\d+)?)").captures(msg)?;
    Some((num(&g[1]), num(&q[1])))
}
pub fn assignment(msg: &str) -> Option<(String, f64)> {
    let c = rx!(r"(?i)^\s*(?:\w+,\s*)?(?:set|change|make|put|use|update)?\s*(?:the\s+)?([a-zφγψ][\w\sφγψ,.()-]{0,40}?)\s*(?:to|=|:|as|at)\s*(-?\d+(?:[.,]\d+)?)").captures(msg)?;
    Some((c[1].trim().to_lowercase(), num(&c[2])))
}

// ---------- lookups ----------

fn words(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 1).map(String::from).collect()
}

/// Finds the module a message names: by id, then by the best overlap with its name and title.
pub fn find_module(msg: &str, defs: &[ModDef]) -> Option<usize> {
    let lower = msg.to_lowercase();
    let ws = words(msg);
    let stop = [
        "open",
        "the",
        "module",
        "switch",
        "to",
        "go",
        "take",
        "me",
        "design",
        "load",
        "calc",
        "calculator",
        "want",
        "mpa",
        "a",
        "an",
        "for",
        "check",
    ];
    let ws: Vec<&String> = ws.iter().filter(|w| !stop.contains(&w.as_str())).collect();
    if ws.is_empty() {
        return None;
    }
    let mut best: Option<(usize, f64)> = None;
    for (i, d) in defs.iter().enumerate().filter(|(_, d)| d.available) {
        let id_bonus = if ws.iter().any(|w| w.as_str() == d.id) { 1.5 } else { 0.0 };
        let name = format!("{} {}", d.name, d.title).to_lowercase().replace('-', " ");
        let nws = words(&name);
        let hits = ws.iter().filter(|w| nws.iter().any(|n| n == **w || (w.len() > 3 && n.starts_with(w.as_str())))).count() as f64;
        let phrase_bonus = if lower.contains(&d.name.to_lowercase()) { 2.0 } else { 0.0 };
        let score = hits / ws.len() as f64 + phrase_bonus + id_bonus;
        if score > 0.0 && best.is_none_or(|(_, s)| score > s) {
            best = Some((i, score));
        }
    }
    best.filter(|(_, s)| *s >= 0.5).map(|(i, _)| i)
}

/// Finds an input of `def` by key or label words.
pub fn find_field(phrase: &str, def: &ModDef, mode: &str) -> Option<usize> {
    let p = phrase.trim().to_lowercase();
    let alias = match p.as_str() {
        "width" | "breadth" => "b",
        "depth" | "height" | "thickness" => "h",
        "concrete" | "concrete strength" => "fck",
        "steel" => "fyk",
        "dead" | "dead load" => "gk",
        "live" | "live load" | "imposed" => "qk",
        other => other,
    };
    let usable = |f: &&strucal_engine::module::Field| !f.check_only || mode == "check";
    if let Some(i) = def.fields.iter().filter(usable).position(|f| f.key.eq_ignore_ascii_case(alias)) {
        let key = def.fields.iter().filter(usable).nth(i).map(|f| f.key)?;
        return def.fields.iter().position(|f| f.key == key);
    }
    let pw = words(&p);
    let mut best: Option<(usize, usize)> = None;
    for (i, f) in def.fields.iter().enumerate().filter(|(_, f)| usable(f)) {
        let lw = words(f.label);
        let hits = pw.iter().filter(|w| lw.iter().any(|l| l == *w || (w.len() > 3 && l.starts_with(w.as_str())))).count();
        if hits > 0 && best.is_none_or(|(_, h)| hits > h) {
            best = Some((i, hits));
        }
    }
    best.map(|(i, _)| i)
}

fn quick(kind: &str, args: Value) -> String {
    let r = strucal_engine::quick::quick(kind, &args);
    r["text"].as_str().unwrap_or("").to_string()
}

pub const HELP: &str = "WHAT I CAN DO OFFLINE\n\nBar areas: \"area of 4H20\", \"H12 at 150 per metre\"\nMaterials: \"properties of C30/37\", \"fy of S355\"\nQuick checks: \"moment for 10 kN/m over 6 m\", \"50 kN point load on a 4 m span\", \"self weight of a 300x600 beam\", \"ULS load gk 5 qk 3\"\nConversions: \"convert 100 kN to kips\"\nYour calculation: \"does it pass\", \"which check governs\", \"what is failing\"\nControl: \"open punching shear\", \"set depth to 600\", \"reset inputs\"\n\nANYTHING ELSE\n\nOther questions go to the online assistant when you are signed in.";

fn verdict(r: &ModResult) -> String {
    if !r.ok {
        return format!("The calculation cannot run yet:\n{}", r.errors.join("\n"));
    }
    if r.checks.is_empty() {
        return "This module reports results without utilisation checks. See the summary.".into();
    }
    let fails = r.checks.iter().filter(|c| !c.pass).count();
    format!(
        "RESULT\n\n{} · maximum utilisation η = {:.3} ({}) · {} of {} checks pass.{}",
        if r.overall_pass { "PASS" } else { "FAIL" },
        r.max_util,
        pct(r.max_util),
        r.checks.len() - fails,
        r.checks.len(),
        if r.overall_pass && r.max_util >= 0.85 { "\nAt or above the 0.85 review threshold: check the governing case." } else { "" }
    )
}

/// Routes one message. Rules are ordered from the most specific parameter patterns to general commands.
pub fn route(message: &str, cx: &Ctx) -> Action {
    let msg = message.trim();
    let low = msg.to_lowercase();
    if msg.is_empty() {
        return Action::Text("Type a question or a command. Try \"help\".".into());
    }
    let has = |pat: &Regex| pat.is_match(&low);
    // open-ended knowledge questions belong online unless they name a lookup
    let open_ended = has(rx!(r"^\s*(what|why|how|explain|describe|tell me|difference)\b"))
        && !has(rx!(r"\b(area of|properties of|convert|version|moment for|self weight|fy of|fctm|ecm|fcd|governs?|pass|failing|result)\b"));

    if has(rx!(r"^\s*(hi|hello|hey|hiya|good (morning|afternoon|evening)|oli otya|gyebale|habari|how far|mwasuze)\b")) {
        return Action::Text("Hello. I can work out bar areas, material properties, quick moments and unit conversions offline, and read your current calculation. Type \"help\" for the list.".into());
    }
    if has(rx!(r"^\s*(help|menu|commands)\b|what can you do|what can i ask|list your features|how do i use (this|the) assistant")) {
        return Action::Text(HELP.into());
    }
    if let Some((v, f, t)) = conversion(msg).filter(|_| has(rx!(r"\b(convert|to|in|into|how many)\b"))) {
        return Action::Text(quick("convert", json!({"value": v, "from": f, "to": t})));
    }
    if let Some(b) = bars(msg) {
        if let Some(s) = b.spacing {
            return Action::Text(quick("bar_spacing_area", json!({"dia": b.dia, "spacing": s})));
        }
        if has(rx!(r"\b(area|as|steel|how much|mm2|mm²)\b")) || rx!(r"^\s*\d*\s*[hty]\d{1,2}\s*\??$").is_match(&low) {
            return Action::Text(quick("bar_area", json!({"dia": b.dia, "n": b.n})));
        }
    }
    if let Some(fck) = concrete_fck(msg).filter(|_| has(rx!(r"propert|fctm|ecm|fcd|strength|values|about|modulus|^\s*c\d{2}"))) {
        return Action::Text(quick("concrete_class", json!({"fck": fck})));
    }
    if let Some(fy) = steel_fy(msg).filter(|_| has(rx!(r"propert|\bfy\b|\bfu\b|yield|ultimate|epsilon|ε|strength|value|^\s*s\d{3}"))) {
        return Action::Text(quick("steel_grade", json!({"fy": fy})));
    }
    if has(rx!(r"moment|wl2|wl²|bending")) {
        if let Some((w, l)) = udl(msg) {
            return Action::Text(quick("udl_moment", json!({"w": w, "span": l})));
        }
        if let Some((p, l)) = point_load(msg).filter(|_| has(rx!(r"point|central|midspan|mid-span|pl/4|load"))) {
            return Action::Text(quick("point_moment", json!({"p": p, "span": l})));
        }
    }
    if let Some((b, h)) = section(msg).filter(|_| has(rx!(r"self.?weight|weight|heavy|dead load"))) {
        return Action::Text(quick("self_weight", json!({"b": b, "h": h})));
    }
    if let Some((g, q)) = gkqk(msg).filter(|_| has(rx!(r"uls|factored|design load|1\.35|load"))) {
        return Action::Text(quick("uls_load", json!({"gk": g, "qk": q})));
    }
    if has(rx!(r"engine version|which (strucal )?version|what version|what build")) {
        return Action::Text(format!("StruCal engine v{} (deterministic, native build).", strucal_engine::ENGINE_VERSION));
    }
    if !open_ended && has(rx!(r"\bgovern|critical check|highest utili|worst|what controls|most stressed")) {
        return Action::Text(match cx.result {
            Some(r) if r.ok && !r.checks.is_empty() => {
                let g = r.checks.iter().max_by(|a, b| a.utilisation.total_cmp(&b.utilisation)).expect("non-empty");
                format!(
                    "GOVERNING CHECK\n\n{} ({})\nEd = {}\nRd = {}\nη = Ed ÷ Rd = {:.3} ({}), {}.",
                    g.name,
                    g.reference,
                    g.demand,
                    g.capacity,
                    g.utilisation,
                    pct(g.utilisation),
                    if !g.pass {
                        "fails"
                    } else if g.utilisation >= 0.85 {
                        "passes, at or above the 0.85 review threshold"
                    } else {
                        "passes"
                    }
                )
            }
            Some(r) if r.ok => "This module has no utilisation checks.".into(),
            _ => "The calculation cannot run yet; fix the highlighted inputs first.".into(),
        });
    }
    if !open_ended && has(rx!(r"\b(fail(s|ing|ed)?|what went wrong|problems|needs fixing)\b")) {
        return Action::Text(match cx.result {
            Some(r) if r.ok => {
                let f: Vec<String> = r
                    .checks
                    .iter()
                    .filter(|c| !c.pass)
                    .map(|c| format!("{} ({}): η = {:.3}", c.name, c.reference, c.utilisation))
                    .collect();
                if f.is_empty() {
                    "No check fails.".into()
                } else {
                    format!("FAILING CHECKS\n\n{}", f.join("\n"))
                }
            }
            Some(r) => format!("The calculation cannot run:\n{}", r.errors.join("\n")),
            None => "No calculation has run yet.".into(),
        });
    }
    if has(rx!(
        r"does it pass|is (my|the|this) (design|member|beam|column|slab|footing) (ok|adequate|safe)|pass or fail|what is the result|check the status|did (it|the \w+) pass|\bstatus\b"
    )) {
        return Action::Text(cx.result.map(verdict).unwrap_or_else(|| "No calculation has run yet.".into()));
    }
    if has(rx!(r"^\s*(reset|start over|restore the default|clear everything|go back to defaults|begin again)")) {
        return Action::Reset(format!("{} inputs restored to their defaults. The calculation has been re-run.", cx.defs[cx.mi].name));
    }
    if has(rx!(r"^\s*(open|switch to|go to|take me to|load|i want to design|design an?|mpa)\b")) {
        if let Some(i) = find_module(msg, cx.defs) {
            return Action::Open(i, format!("Opened {}. {}", cx.defs[i].name, cx.defs[i].subtitle));
        }
    }
    if has(rx!(r"^\s*(\w+,\s*)?(set|change|make|put|use|update)\b|^\s*[a-zφγψ][\w ]{0,30}\s*=\s*-?\d")) {
        if let Some((phrase, value)) = assignment(msg) {
            let d = &cx.defs[cx.mi];
            return match find_field(&phrase, d, cx.mode) {
                Some(i) => {
                    let f = &d.fields[i];
                    if let Some(opts) = &f.options {
                        if !opts.iter().any(|(v, _)| *v == value) {
                            let list: Vec<String> = opts.iter().map(|(v, l)| format!("{} ({})", fmt(*v), l)).collect();
                            return Action::Text(format!("{} accepts: {}.", f.label, list.join(", ")));
                        }
                    }
                    let u = if f.unit.is_empty() || f.unit == "-" { String::new() } else { format!(" {}", f.unit) };
                    Action::Set(i, value, format!("{} set to {}{}. The calculation has been re-run.", f.label, fmt(value), u))
                }
                None => Action::Text(format!(
                    "I could not find an input called \"{phrase}\" in {}. Inputs: {}.",
                    d.name,
                    d.fields.iter().filter(|f| !f.check_only || cx.mode == "check").map(|f| f.label).collect::<Vec<_>>().join(", ")
                )),
            };
        }
    }
    Action::Online
}

/// Keeps assistant text plain: strips Markdown and LaTeX remnants (same rule as the web `toPlainText`).
pub fn plain(text: &str) -> String {
    let mut t = text.replace("\r\n", "\n").replace("```", "").replace('`', "");
    for (a, b) in [
        ("\\times", "×"),
        ("\\cdot", "·"),
        ("\\div", "÷"),
        ("\\leq", "≤"),
        ("\\geq", "≥"),
        ("\\le", "≤"),
        ("\\ge", "≥"),
        ("\\pi", "π"),
        ("\\gamma", "γ"),
        ("\\eta", "η"),
        ("\\sigma", "σ"),
        ("\\phi", "φ"),
        ("\\alpha", "α"),
        ("\\beta", "β"),
        ("\\approx", "≈"),
        ("^2", "²"),
        ("^3", "³"),
        ("**", ""),
        ("__", ""),
    ] {
        t = t.replace(a, b);
    }
    let lines: Vec<String> = t
        .lines()
        .map(|l| {
            let s = l.trim_start();
            if let Some(h) = s.strip_prefix('#') {
                h.trim_start_matches('#').trim().to_uppercase()
            } else if let Some(r) = s.strip_prefix("- ").or_else(|| s.strip_prefix("* ")).or_else(|| s.strip_prefix("• ")) {
                r.to_string()
            } else {
                l.to_string()
            }
        })
        .collect();
    let t = lines.join("\n").replace(['$', '\\', '*', '#'], "");
    let mut out = String::new();
    let mut blank = 0;
    for l in t.lines() {
        if l.trim().is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        out.push_str(l.trim_end());
        out.push('\n');
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use strucal_engine::modules;

    fn ctx(defs: &[ModDef]) -> Ctx<'_> {
        Ctx { defs, mi: 0, mode: "design", result: None }
    }
    fn text(a: Action) -> String {
        match a {
            Action::Text(t) | Action::Open(_, t) | Action::Set(_, _, t) | Action::Reset(t) => t,
            Action::Online => "ONLINE".into(),
        }
    }

    #[test]
    fn parses_bar_notation() {
        assert_eq!(bars("area of 4H20"), Some(Bars { n: 4.0, dia: 20.0, spacing: None }));
        assert_eq!(bars("H12 at 150 per metre"), Some(Bars { n: 1.0, dia: 12.0, spacing: Some(150.0) }));
        assert_eq!(bars("5 no. T16").map(|b| b.n), Some(5.0));
    }

    #[test]
    fn engine_answers_offline() {
        let defs = modules::defs();
        let c = ctx(&defs);
        assert!(text(route("area of 4H20", &c)).contains("1256.6"));
        assert!(text(route("H12 at 150 per metre", &c)).contains("754"));
        assert!(text(route("properties of C30/37", &c)).contains("fcd"));
        assert!(text(route("convert 100 kN to kips", &c)).contains("22.4"));
        assert!(text(route("moment for 10 kN/m over 6 m", &c)).contains("45"));
        assert!(text(route("oli otya", &c)).starts_with("Hello"));
        assert!(text(route("help", &c)).contains("OFFLINE"));
        assert_eq!(route("what is lateral torsional buckling?", &c), Action::Online);
    }

    #[test]
    fn opens_modules_and_sets_inputs() {
        let defs = modules::defs();
        let c = ctx(&defs);
        match route("open punching shear", &c) {
            Action::Open(i, _) => assert_eq!(defs[i].id, "punching"),
            a => panic!("{a:?}"),
        }
        match route("take me to the two-way slab", &c) {
            Action::Open(i, _) => assert_eq!(defs[i].id, "twoway"),
            a => panic!("{a:?}"),
        }
        let beam = defs.iter().position(|d| d.id == "beam").expect("beam module");
        let c = Ctx { defs: &defs, mi: beam, mode: "design", result: None };
        match route("set depth to 600", &c) {
            Action::Set(i, v, _) => {
                assert_eq!(defs[beam].fields[i].key, "h");
                assert_eq!(v, 600.0);
            }
            a => panic!("{a:?}"),
        }
    }

    #[test]
    fn plain_text_rule() {
        let p = plain("## Result\n- **η** = $M_{Ed} \\div M_{Rd}$\n* x^2");
        assert!(!p.contains(['*', '#', '$', '\\']));
        assert!(p.starts_with("RESULT"));
        assert!(p.contains('÷') && p.contains('²'));
    }
}
