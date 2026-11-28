//! Torsion with shear in a rectangular RC beam (EN 1992-1-1:2004 cl. 6.3): thin-walled closed section model,
//! cracking torque, crushing interaction with shear (Eq 6.29), torsion links and longitudinal steel (Eq 6.28),
//! combined link requirement with shear (Eq 6.8) and torsion link spacing (cl. 9.2.3).
use crate::module::*;
use crate::params;
use crate::trace::Trace;
use serde_json::Value;
use std::f64::consts::PI;

pub fn def() -> ModDef {
    ModDef {
        id: "torsion",
        name: "RC torsion",
        title: "Reinforced concrete beam in torsion and shear",
        subtitle: "EN 1992-1-1:2004 · Thin-walled closed section, Eq 6.26-6.30, combined links and longitudinal steel",
        available: true,
        has_check_mode: false,
        fields: vec![
            fld("t_ed", "Design torsional moment T Ed", "kNm", "Actions - ULS", 25.0),
            fld("v_ed", "Design shear force V Ed", "kN", "Actions - ULS", 150.0),
            fld("b", "Width b", "mm", "Geometry", 300.0),
            fld("h", "Depth h", "mm", "Geometry", 600.0),
            fld("cover", "Nominal cover to links", "mm", "Geometry", 30.0),
            fld("link_dia", "Link φ (closed links)", "mm", "Reinforcement", 10.0),
            fld("link_spacing", "Link spacing s", "mm", "Reinforcement", 100.0),
            fld("bar_dia", "Longitudinal corner bar φ", "mm", "Reinforcement", 16.0),
            fld("asl_prov", "Longitudinal steel available for torsion ΣA sl", "mm²", "Reinforcement", 1200.0),
            fld_opt(
                "theta",
                "Strut inclination θ",
                "Reinforcement",
                45.0,
                vec![(45.0, "45° (cot θ = 1.0)"), (35.0, "35°"), (30.0, "30°"), (21.8, "21.8° (cot θ = 2.5)")],
            ),
            fld("fck", "fck", "MPa", "Materials", 30.0),
            fld("fyk", "fyk", "MPa", "Materials", 500.0),
        ],
    }
}

pub fn run(v: &Value) -> ModResult {
    let d0 = def();
    let ps = match v.get("param_set").and_then(|p| p.as_str()).and_then(params::get) {
        Some(p) => p,
        None => return fail(vec!["Unknown or unavailable parameter set - select one explicitly".into()]),
    };
    let x = match require(v, &d0, false) {
        Ok(x) => x,
        Err(e) => return fail(e),
    };
    let (t_ed, v_ed, b, h, cover, ld, s, bar, asl_prov, theta_deg, fck, fyk) =
        (x[0], x[1], x[2], x[3], x[4], x[5], x[6], x[7], x[8], x[9], x[10], x[11]);
    let mut errs = vec![];
    if !(21.8..=45.0).contains(&theta_deg) {
        errs.push("θ must be between 21.8° and 45° (cl. 6.2.3(2))".to_string());
    }
    if !(12.0..=50.0).contains(&fck) {
        errs.push("fck must be within 12-50 MPa".to_string());
    }
    if b.min(h) <= 2.0 * (cover + ld + bar) {
        errs.push("Section too small for the cover and bar sizes".to_string());
    }
    if !errs.is_empty() {
        return fail(errs);
    }
    let th = theta_deg.to_radians();
    let (cot, tan) = (1.0 / th.tan(), th.tan());
    let fcd = ps.alpha_cc * fck / ps.gamma_c;
    let fyd = fyk / ps.gamma_s;
    let nu = 0.6 * (1.0 - fck / 250.0);
    let mut t = Trace::new();
    let (s1, s2, s3, s4, s5) =
        ("1. Design data", "2. Thin-walled section", "3. Cracking torque and crushing", "4. Reinforcement", "5. Detailing");
    t.step(s1, "Section, actions and materials", "", "", &format!("T_{{Ed}} = {} kNm;  V_{{Ed}} = {} kN;  b × h = {} × {} mm;  cover {} mm;  H{} links @ {} mm;  corner bars H{};  ΣA_sl = {} mm^{{2}};  θ = {}°;  f_ck = {} MPa;  f_yk = {} MPa", t_ed, v_ed, b, h, cover, ld, s, bar, asl_prov, theta_deg, fck, fyk), "", "Solid rectangular section treated as an equivalent thin-walled closed section (cl. 6.3.2(1)). Closed links anchored by laps or hooks (cl. 9.2.3(1)).");
    let a = b * h;
    let u = 2.0 * (b + h);
    let c_bar = cover + ld + bar / 2.0;
    let tef = (a / u).max(2.0 * c_bar).min(b / 2.0);
    let ak = (b - tef) * (h - tef);
    let uk = 2.0 * ((b - tef) + (h - tef));
    t.step(
        s2,
        "Effective wall thickness and enclosed area",
        "EN 1992-1-1 cl. 6.3.2(1), Figure 6.11",
        "t_{ef} = A/u ≥ 2·(distance from edge to bar centre);   A_k = (b − t_{ef})(h − t_{ef});   u_k = 2[(b − t_{ef}) + (h − t_{ef})]",
        &format!("A/u = {:.0}/{:.0} = {:.1} mm;  2c = {:.1} mm", a, u, a / u, 2.0 * c_bar),
        &format!("t_{{ef}} = {:.1} mm;  A_{{k}} = {:.0} mm^{{2}};  u_{{k}} = {:.0} mm", tef, ak, uk),
        "",
    );
    let fctk005 = 0.7 * 0.30 * fck.powf(2.0 / 3.0);
    let fctd = 1.0 * fctk005 / ps.gamma_c;
    let trdc = 2.0 * ak * tef * fctd;
    let d = h - cover - ld - bar / 2.0;
    let z = 0.9 * d;
    let k = (1.0 + (200.0 / d).sqrt()).min(2.0);
    let vrdc = (0.035 * k.powf(1.5) * fck.sqrt()) * b * d;
    let only_min = t_ed * 1e6 / trdc + v_ed * 1e3 / vrdc <= 1.0;
    t.step(
        s3,
        "Cracking torque and minimum-reinforcement criterion",
        "EN 1992-1-1 cl. 6.3.2(1) Eq 6.26, 6.3.2(5) Eq 6.31",
        "T_{Rd,c} = 2·A_k·t_{ef}·f_{ctd};   T_{Ed}/T_{Rd,c} + V_{Ed}/V_{Rd,c} ≤ 1.0 → minimum reinforcement only",
        &format!("f_ctd = {:.2} MPa;  T_Rd,c = {:.1} kNm;  V_Rd,c (v_min, conservative) = {:.1} kN", fctd, trdc / 1e6, vrdc / 1e3),
        if only_min { "Criterion met: minimum reinforcement sufficient" } else { "Criterion not met: design torsion reinforcement" },
        "V_Rd,c taken as v_min·b·d (no credit for tension steel) — conservative.",
    );
    let trdmax = 2.0 * nu * ps.alpha_cw * fcd * ak * tef * th.sin() * th.cos();
    let vrdmax = ps.alpha_cw * b * z * nu * fcd / (cot + tan);
    let inter = t_ed * 1e6 / trdmax + v_ed * 1e3 / vrdmax;
    t.step(s3, "Concrete strut crushing under torsion and shear", "EN 1992-1-1 cl. 6.3.2(4) Eq 6.29, 6.30; 6.2.3 Eq 6.9", "T_{Rd,max} = 2ν·α_{cw}·f_{cd}·A_k·t_{ef}·sinθ·cosθ;   V_{Rd,max} = α_{cw}·b·z·ν·f_{cd}/(cotθ + tanθ);   T_{Ed}/T_{Rd,max} + V_{Ed}/V_{Rd,max} ≤ 1", &format!("ν = {:.3};  T_Rd,max = {:.1} kNm;  V_Rd,max = {:.1} kN", nu, trdmax / 1e6, vrdmax / 1e3), &format!("{:.3}", inter), "");
    let asw_t = t_ed * 1e6 / (2.0 * ak * fyd * cot); // per leg per mm
    let asw_v = v_ed * 1e3 / (z * fyd * cot); // two legs per mm
    let req_leg = asw_t + asw_v / 2.0;
    let prov_leg = PI * ld * ld / 4.0 / s;
    let asl_req = t_ed * 1e6 * uk * cot / (2.0 * ak * fyd);
    t.step(s4, "Torsion and shear links", "EN 1992-1-1 cl. 6.3.2(3) Eq 6.28; 6.2.3(3) Eq 6.8", "A_{sw,t}/s = T_{Ed}/(2A_k·f_{yd}·cotθ) per leg;   A_{sw,v}/s = V_{Ed}/(z·f_{yd}·cotθ) all legs;   per outer leg: A_{sw,t}/s + A_{sw,v}/(2s)", &format!("A_sw,t/s = {:.3};  A_sw,v/s = {:.3} mm^{{2}}/mm;  provided per leg = π × {}^{{2}}/4 / {} = {:.3} mm^{{2}}/mm", asw_t, asw_v, ld, s, prov_leg), &format!("required per leg = {:.3} mm^{{2}}/mm", req_leg), "Two-leg closed links assumed.");
    t.step(
        s4,
        "Longitudinal torsion reinforcement",
        "EN 1992-1-1 cl. 6.3.2(3) Eq 6.28",
        "ΣA_{sl} = T_{Ed}·u_k·cotθ/(2A_k·f_{yd})",
        &format!("= {}×10^{{6}} × {:.0} × {:.3} / (2 × {:.0} × {:.1})", t_ed, uk, cot, ak, fyd),
        &format!("ΣA_{{sl,req}} = {:.0} mm^{{2}};  provided = {:.0} mm^{{2}}", asl_req, asl_prov),
        "Distribute around the perimeter with a bar in each corner (cl. 9.2.3(4)); may be reduced in the compression chord.",
    );
    let s_lim = (uk / 8.0).min(b.min(h)).min(0.75 * d);
    t.step(
        s5,
        "Torsion link spacing",
        "EN 1992-1-1 cl. 9.2.3(3); 9.2.2(6)",
        "s ≤ min(u_k/8 ; min(b, h) ; 0.75d)",
        &format!("= min({:.0} ; {:.0} ; {:.0})", uk / 8.0, b.min(h), 0.75 * d),
        &format!("s_{{max}} = {:.0} mm", s_lim),
        "",
    );
    let checks = vec![
        chk("Strut crushing T + V", "EN 1992-1-1 6.3.2(4) Eq 6.29", format!("{:.3}", inter), "1.000".into(), inter, inter <= 1.0),
        chk(
            "Links (torsion + shear, per leg)",
            "EN 1992-1-1 6.3.2(3), 6.2.3",
            format!("{:.3} mm²/mm", req_leg),
            format!("{:.3} mm²/mm", prov_leg),
            req_leg / prov_leg,
            prov_leg >= req_leg,
        ),
        chk(
            "Longitudinal torsion steel",
            "EN 1992-1-1 6.3.2(3)",
            format!("{:.0} mm²", asl_req),
            format!("{:.0} mm²", asl_prov),
            asl_req / asl_prov,
            asl_prov >= asl_req,
        ),
        chk(
            "Torsion link spacing",
            "EN 1992-1-1 9.2.3(3)",
            format!("{:.0} mm", s),
            format!("{:.0} mm max", s_lim),
            s / s_lim,
            s <= s_lim + 1e-9,
        ),
    ];
    let summary = vec![
        kv("t ef / A k / u k", format!("{:.1} mm / {:.0} mm² / {:.0} mm", tef, ak, uk)),
        kv("T Rd,c / T Rd,max", format!("{:.1} / {:.1} kNm", trdc / 1e6, trdmax / 1e6)),
        kv("Minimum reinforcement only", if only_min { "yes".into() } else { "no".into() }),
        kv("Links required per leg", format!("{:.3} mm²/mm", req_leg)),
        kv("ΣA sl required", format!("{:.0} mm²", asl_req)),
    ];
    let mut res = finish(
        t,
        checks,
        &ps.status,
        summary,
        vec![],
        vec![],
        vec![
            "Implemented: thin-walled section properties, cracking torque criterion, crushing interaction with shear, combined torsion/shear links, longitudinal torsion steel, link spacing.".into(),
            "NOT implemented: hollow or flanged sections (subdivision, cl. 6.3.1(3)), warping torsion, torsion in prestressed members, reduction of ΣA sl in the compression chord.".into(),
            "A PASS applies only to the checks listed and within the stated assumptions. It is not an approval by a registered engineer.".into(),
        ],
        Drawing::Beam { b, h, cover, link_dia: ld, bar_dia: bar, n_bars: 2 },
    );
    res.outputs = vec![out("t_ed", "Torsional moment T Ed", t_ed, "kNm")];
    res
}
