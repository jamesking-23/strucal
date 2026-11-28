//! Quick deterministic lookups and small calculations used by the StruCal Assistant's offline router (Tier 1).
//! Every number the assistant states comes from here or from a module run — never from a language model.
//! Answers are plain text: no Markdown, no LaTeX; Unicode symbols only (π, ×, ÷, ², √).
use serde_json::{json, Value};
use std::f64::consts::PI;

/// Result of a quick calculation.
fn ok(text: String, value: f64, unit: &str) -> Value {
    json!({ "ok": true, "text": text, "value": value, "unit": unit })
}
fn err(text: &str) -> Value {
    json!({ "ok": false, "text": text })
}
fn arg(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(|x| x.as_f64()).filter(|x| x.is_finite())
}
fn fmt(x: f64) -> String {
    if (x - x.round()).abs() < 1e-9 && x.abs() < 1e12 {
        format!("{:.0}", x)
    } else if x.abs() >= 100.0 {
        format!("{:.1}", x)
    } else if x.abs() >= 1.0 {
        format!("{:.2}", x)
    } else {
        format!("{:.4}", x)
    }
}

/// EN 1992-1-1 Table 3.1 properties for a characteristic cylinder strength (MPa): (fcm, fctm, Ecm GPa).
pub fn concrete_props(fck: f64) -> (f64, f64, f64) {
    let fcm = fck + 8.0;
    let fctm = if fck <= 50.0 { 0.30 * fck.powf(2.0 / 3.0) } else { 2.12 * (1.0 + fcm / 10.0).ln() };
    let ecm = 22.0 * (fcm / 10.0).powf(0.3);
    (fcm, fctm, ecm)
}

const CLASSES: [(&str, f64, f64); 12] = [
    ("C12/15", 12.0, 15.0),
    ("C16/20", 16.0, 20.0),
    ("C20/25", 20.0, 25.0),
    ("C25/30", 25.0, 30.0),
    ("C28/35", 28.0, 35.0),
    ("C30/37", 30.0, 37.0),
    ("C32/40", 32.0, 40.0),
    ("C35/45", 35.0, 45.0),
    ("C40/50", 40.0, 50.0),
    ("C45/55", 45.0, 55.0),
    ("C50/60", 50.0, 60.0),
    ("C55/67", 55.0, 67.0),
];
// EN 1993-1-1 Table 3.1, t ≤ 40 mm
const STEEL: [(&str, f64, f64); 4] = [("S235", 235.0, 360.0), ("S275", 275.0, 430.0), ("S355", 355.0, 490.0), ("S460", 460.0, 540.0)];

fn conversion(from: &str, to: &str) -> Option<(f64, f64)> {
    // (factor, offset): to = from × factor + offset
    let t: &[(&str, &str, f64)] = &[
        ("kn", "kip", 0.224_808_9),
        ("kip", "kn", 4.448_222),
        ("kn", "lbf", 224.808_9),
        ("kn", "kgf", 101.971_6),
        ("kn", "tonne", 0.101_971_6),
        ("tonne", "kn", 9.806_65),
        ("knm", "kipft", 0.737_562_1),
        ("kipft", "knm", 1.355_818),
        ("mpa", "psi", 145.037_7),
        ("psi", "mpa", 0.006_894_757),
        ("mpa", "ksi", 0.145_037_7),
        ("ksi", "mpa", 6.894_757),
        ("mpa", "kpa", 1000.0),
        ("kpa", "mpa", 0.001),
        ("kpa", "psf", 20.885_43),
        ("psf", "kpa", 0.047_880_26),
        ("mm", "in", 1.0 / 25.4),
        ("in", "mm", 25.4),
        ("m", "ft", 1.0 / 0.3048),
        ("ft", "m", 0.3048),
        ("mm", "m", 0.001),
        ("m", "mm", 1000.0),
        ("mm2", "in2", 1.0 / 645.16),
        ("in2", "mm2", 645.16),
        ("knm2", "kpa", 1.0),
        ("kpa", "knm2", 1.0),
        ("knm", "nmm", 1e6),
        ("nmm", "knm", 1e-6),
    ];
    t.iter().find(|(a, b, _)| *a == from && *b == to).map(|(_, _, f)| (*f, 0.0))
}

fn norm_unit(u: &str) -> String {
    u.to_lowercase()
        .replace(['·', '.', ' ', '/', '-', '^'], "")
        .replace('²', "2")
        .replace("kipsft", "kipft")
        .replace("kips", "kip")
        .replace("kpsi", "ksi")
}

/// Runs a quick calculation. `kind` names the function; `args` carries named numeric arguments.
pub fn quick(kind: &str, args: &Value) -> Value {
    match kind {
        "bar_area" => {
            let Some(d) = arg(args, "dia").filter(|d| *d > 0.0 && *d <= 50.0) else {
                return err("Give a bar diameter between 6 and 50 mm.");
            };
            let n = arg(args, "n").unwrap_or(1.0).max(1.0).round();
            let a1 = PI * d * d / 4.0;
            let a = n * a1;
            if n > 1.0 {
                ok(
                    format!("{}H{} = {} × π × {}² ÷ 4 = {} mm²  (one bar {} mm²)", fmt(n), fmt(d), fmt(n), fmt(d), fmt(a), fmt(a1)),
                    a,
                    "mm²",
                )
            } else {
                ok(format!("H{}: A = π × {}² ÷ 4 = {} mm²", fmt(d), fmt(d), fmt(a)), a, "mm²")
            }
        }
        "bar_spacing_area" => {
            let (Some(d), Some(s)) = (arg(args, "dia"), arg(args, "spacing")) else {
                return err("Give a bar diameter and a spacing, for example H12 at 150.");
            };
            if !(d > 0.0 && s > 0.0) {
                return err("Bar diameter and spacing must be positive.");
            }
            let a = 1000.0 * PI * d * d / 4.0 / s;
            ok(format!("H{} @ {} c/c gives A = 1000 × π × {}² ÷ (4 × {}) = {} mm²/m", fmt(d), fmt(s), fmt(d), fmt(s), fmt(a)), a, "mm²/m")
        }
        "concrete_class" => {
            let fck = arg(args, "fck");
            let Some((name, fck, fcu)) = CLASSES.iter().copied().find(|c| Some(c.1) == fck) else {
                return err("Known classes: C12/15 to C55/67. Give fck, for example C30/37.");
            };
            let (fcm, fctm, ecm) = concrete_props(fck);
            let gc = arg(args, "gamma_c").unwrap_or(1.5);
            let acc = arg(args, "alpha_cc").unwrap_or(1.0);
            let fcd = acc * fck / gc;
            ok(
                format!(
                    "{name} (EN 1992-1-1 Table 3.1)\nfck = {} MPa, fck,cube = {} MPa\nfcm = fck + 8 = {} MPa\nfctm = {} MPa\nEcm = 22 × (fcm ÷ 10)^0.3 = {} GPa\nfcd = αcc × fck ÷ γc = {} × {} ÷ {} = {} MPa",
                    fmt(fck), fmt(fcu), fmt(fcm), fmt(fctm), fmt(ecm), fmt(acc), fmt(fck), fmt(gc), fmt(fcd)
                ),
                fcd,
                "MPa",
            )
        }
        "steel_grade" => {
            let fy = arg(args, "fy");
            let Some((name, fy, fu)) = STEEL.iter().copied().find(|s| Some(s.1) == fy) else {
                return err("Known grades: S235, S275, S355, S460.");
            };
            ok(
                format!(
                    "{name} (EN 1993-1-1 Table 3.1, t ≤ 40 mm)\nfy = {} MPa\nfu = {} MPa\nε = √(235 ÷ fy) = {}",
                    fmt(fy),
                    fmt(fu),
                    fmt((235.0 / fy).sqrt())
                ),
                fy,
                "MPa",
            )
        }
        "rebar_design_strength" => {
            let fyk = arg(args, "fyk").unwrap_or(500.0);
            let gs = arg(args, "gamma_s").unwrap_or(1.15);
            let fyd = fyk / gs;
            ok(format!("fyd = fyk ÷ γs = {} ÷ {} = {} MPa", fmt(fyk), fmt(gs), fmt(fyd)), fyd, "MPa")
        }
        "udl_moment" => {
            let (Some(w), Some(l)) = (arg(args, "w"), arg(args, "span")) else { return err("Give a load in kN/m and a span in m.") };
            let m = w * l * l / 8.0;
            let v = w * l / 2.0;
            ok(
                format!(
                    "Simply supported span with UDL\nM = w × L² ÷ 8 = {} × {}² ÷ 8 = {} kNm\nV = w × L ÷ 2 = {} kN",
                    fmt(w),
                    fmt(l),
                    fmt(m),
                    fmt(v)
                ),
                m,
                "kNm",
            )
        }
        "point_moment" => {
            let (Some(p), Some(l)) = (arg(args, "p"), arg(args, "span")) else { return err("Give a point load in kN and a span in m.") };
            let m = p * l / 4.0;
            ok(
                format!(
                    "Simply supported span, central point load\nM = P × L ÷ 4 = {} × {} ÷ 4 = {} kNm\nV = P ÷ 2 = {} kN",
                    fmt(p),
                    fmt(l),
                    fmt(m),
                    fmt(p / 2.0)
                ),
                m,
                "kNm",
            )
        }
        "self_weight" => {
            let (Some(b), Some(h)) = (arg(args, "b"), arg(args, "h")) else { return err("Give the section width and depth in mm.") };
            let g = arg(args, "density").unwrap_or(25.0);
            let w = g * b * h / 1e6;
            ok(format!("Self-weight = γ × b × h = {} × {} × {} ÷ 10⁶ = {} kN/m", fmt(g), fmt(b), fmt(h), fmt(w)), w, "kN/m")
        }
        "uls_load" => {
            let (Some(g), Some(q)) = (arg(args, "gk"), arg(args, "qk")) else { return err("Give gk and qk.") };
            let gg = arg(args, "gamma_g").unwrap_or(1.35);
            let gq = arg(args, "gamma_q").unwrap_or(1.5);
            let w = gg * g + gq * q;
            ok(
                format!("ULS (EN 1990 Eq 6.10) = γG × gk + γQ × qk = {} × {} + {} × {} = {}", fmt(gg), fmt(g), fmt(gq), fmt(q), fmt(w)),
                w,
                "",
            )
        }
        "convert" => {
            let Some(x) = arg(args, "value") else { return err("Give a value to convert.") };
            let from = norm_unit(args.get("from").and_then(|v| v.as_str()).unwrap_or(""));
            let to = norm_unit(args.get("to").and_then(|v| v.as_str()).unwrap_or(""));
            let Some((f, o)) = conversion(&from, &to) else {
                return err("Supported: kN↔kip, lbf, tonne; kNm↔kip·ft; MPa↔psi, ksi, kPa; kPa↔psf; mm↔in, m; m↔ft; mm²↔in².");
            };
            let y = x * f + o;
            ok(
                format!("{} {} = {} {}", fmt(x), args["from"].as_str().unwrap_or(""), fmt(y), args["to"].as_str().unwrap_or("")),
                y,
                args["to"].as_str().unwrap_or(""),
            )
        }
        _ => err("Unknown quick calculation."),
    }
}

pub fn quick_json(kind: &str, args: &str) -> String {
    let v: Value = serde_json::from_str(args).unwrap_or(Value::Null);
    serde_json::to_string(&quick(kind, &v)).unwrap_or_else(|_| "{\"ok\":false,\"text\":\"Internal error\"}".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bar_areas() {
        let r = quick("bar_area", &json!({"dia": 20, "n": 4}));
        assert!((r["value"].as_f64().unwrap() - 1256.637).abs() < 0.01);
        assert!(r["text"].as_str().unwrap().contains("4H20"));
        let r = quick("bar_spacing_area", &json!({"dia": 12, "spacing": 150}));
        assert!((r["value"].as_f64().unwrap() - 753.98).abs() < 0.01);
    }
    #[test]
    fn concrete_and_conversion() {
        let r = quick("concrete_class", &json!({"fck": 30}));
        assert!((r["value"].as_f64().unwrap() - 20.0).abs() < 1e-9);
        assert!(r["text"].as_str().unwrap().contains("fctm = 2.90"));
        let r = quick("convert", &json!({"value": 100, "from": "kN", "to": "kip"}));
        assert!((r["value"].as_f64().unwrap() - 22.48089).abs() < 1e-4);
        assert!(!quick("convert", &json!({"value": 1, "from": "kN", "to": "furlong"}))["ok"].as_bool().unwrap());
    }
    #[test]
    fn plain_text_only() {
        for (k, a) in [("bar_area", json!({"dia": 16})), ("udl_moment", json!({"w": 10, "span": 6})), ("steel_grade", json!({"fy": 355}))] {
            let t = quick(k, &a)["text"].as_str().unwrap().to_string();
            assert!(!t.contains(['*', '#', '`', '$', '\\']), "{t}");
        }
    }
}
