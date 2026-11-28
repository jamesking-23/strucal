//! Two-way spanning rectangular RC slab panel under uniform load, per metre width (EN 1992-1-1:2004 section design).
//!
//! Method basis (documented assumption): EN 1992-1-1 does not tabulate moment coefficients for two-way slabs. The
//! bending moments use the coefficients of BS 8110-1:1997 Table 3.14 (restrained panels, derived from yield-line
//! analysis) and cl. 3.5.3.3 / Eq 15 (simply supported panels whose corners are not held down). These coefficients
//! are the ones reproduced for Eurocode 2 design in The Concrete Centre, "How to design concrete structures using
//! Eurocode 2", chapter 3 (Slabs), and are used with the EN 1990 ULS load. The sections are then designed and
//! verified to EN 1992-1-1 (flexure, minimum steel, spacing, shear, span/depth deflection). Shear is taken
//! conservatively as v = n·lx/2 in both directions (one-way strip assumption, always on the safe side of the
//! BS 8110 Table 3.15 shear coefficients).
use crate::module::*;
use crate::params;
use crate::trace::Trace;
use serde_json::Value;
use std::f64::consts::PI;

const RATIOS: [f64; 8] = [1.0, 1.1, 1.2, 1.3, 1.4, 1.5, 1.75, 2.0];

/// One edge-condition case of BS 8110-1 Table 3.14: short-span coefficients (negative at continuous edge, positive
/// at mid-span) by ly/lx, and the long-span coefficients (independent of ly/lx).
struct Case {
    name: &'static str,
    sx_neg: Option<[f64; 8]>,
    sx_pos: [f64; 8],
    sy_neg: Option<f64>,
    sy_pos: f64,
    /// EN 1992-1-1 Table 7.4N structural system factor K for the span/depth check.
    k: f64,
}

fn cases() -> [Case; 9] {
    [
        Case {
            name: "Interior panel",
            sx_neg: Some([0.031, 0.037, 0.042, 0.046, 0.050, 0.053, 0.059, 0.063]),
            sx_pos: [0.024, 0.028, 0.032, 0.035, 0.037, 0.040, 0.044, 0.048],
            sy_neg: Some(0.032),
            sy_pos: 0.024,
            k: 1.5,
        },
        Case {
            name: "One short edge discontinuous",
            sx_neg: Some([0.039, 0.044, 0.048, 0.052, 0.055, 0.058, 0.063, 0.067]),
            sx_pos: [0.029, 0.033, 0.036, 0.039, 0.041, 0.043, 0.047, 0.050],
            sy_neg: Some(0.037),
            sy_pos: 0.028,
            k: 1.3,
        },
        Case {
            name: "One long edge discontinuous",
            sx_neg: Some([0.039, 0.049, 0.056, 0.062, 0.068, 0.073, 0.082, 0.089]),
            sx_pos: [0.030, 0.036, 0.042, 0.047, 0.051, 0.055, 0.062, 0.067],
            sy_neg: Some(0.037),
            sy_pos: 0.028,
            k: 1.3,
        },
        Case {
            name: "Two adjacent edges discontinuous",
            sx_neg: Some([0.047, 0.056, 0.063, 0.069, 0.074, 0.078, 0.087, 0.093]),
            sx_pos: [0.036, 0.042, 0.047, 0.051, 0.055, 0.059, 0.065, 0.070],
            sy_neg: Some(0.045),
            sy_pos: 0.034,
            k: 1.3,
        },
        Case {
            name: "Two short edges discontinuous",
            sx_neg: Some([0.046, 0.050, 0.054, 0.057, 0.060, 0.062, 0.067, 0.070]),
            sx_pos: [0.034, 0.038, 0.040, 0.043, 0.045, 0.047, 0.050, 0.053],
            sy_neg: None,
            sy_pos: 0.034,
            k: 1.3,
        },
        Case {
            name: "Two long edges discontinuous",
            sx_neg: None,
            sx_pos: [0.034, 0.046, 0.056, 0.065, 0.072, 0.078, 0.091, 0.100],
            sy_neg: Some(0.045),
            sy_pos: 0.034,
            k: 1.3,
        },
        Case {
            name: "Three edges discontinuous (one long edge continuous)",
            sx_neg: Some([0.057, 0.065, 0.071, 0.076, 0.081, 0.084, 0.092, 0.098]),
            sx_pos: [0.043, 0.048, 0.053, 0.057, 0.060, 0.063, 0.069, 0.074],
            sy_neg: None,
            sy_pos: 0.044,
            k: 1.3,
        },
        Case {
            name: "Three edges discontinuous (one short edge continuous)",
            sx_neg: None,
            sx_pos: [0.042, 0.054, 0.063, 0.071, 0.078, 0.084, 0.096, 0.105],
            sy_neg: Some(0.058),
            sy_pos: 0.044,
            k: 1.3,
        },
        Case {
            name: "Four edges discontinuous",
            sx_neg: None,
            sx_pos: [0.055, 0.065, 0.074, 0.081, 0.087, 0.092, 0.103, 0.111],
            sy_neg: None,
            sy_pos: 0.056,
            k: 1.0,
        },
    ]
}

fn interp(row: &[f64; 8], r: f64) -> f64 {
    let r = r.clamp(1.0, 2.0);
    for i in 0..7 {
        if r <= RATIOS[i + 1] {
            return row[i] + (row[i + 1] - row[i]) * (r - RATIOS[i]) / (RATIOS[i + 1] - RATIOS[i]);
        }
    }
    row[7]
}

pub fn def() -> ModDef {
    let mut opts = vec![(0.0, "Simply supported, corners free to lift (cl. 3.5.3.3)")];
    let names = [
        "1 Interior panel (restrained)",
        "2 One short edge discontinuous",
        "3 One long edge discontinuous",
        "4 Two adjacent edges discontinuous",
        "5 Two short edges discontinuous",
        "6 Two long edges discontinuous",
        "7 Three edges discontinuous, one long continuous",
        "8 Three edges discontinuous, one short continuous",
        "9 Four edges discontinuous, corners held down",
    ];
    for (i, n) in names.iter().enumerate() {
        opts.push(((i + 1) as f64, *n));
    }
    ModDef {
        id: "twoway",
        name: "Two-way slab",
        title: "Two-way spanning RC slab panel",
        subtitle: "EN 1992-1-1:2004 section design · Moment coefficients of BS 8110-1 Table 3.14 / Eq 15, per metre width",
        available: true,
        has_check_mode: false,
        fields: vec![
            fld("lx", "Short span l x", "mm", "Geometry", 5000.0),
            fld("ly", "Long span l y", "mm", "Geometry", 6000.0),
            fld_opt("case", "Edge conditions (BS 8110-1 Table 3.14 case)", "Geometry", 1.0, opts),
            fld("h", "Slab thickness h", "mm", "Geometry", 200.0),
            fld("cover", "Nominal cover c", "mm", "Geometry", 25.0),
            fld("bar_dia", "Bar diameter φ (both directions)", "mm", "Reinforcement", 12.0),
            fld("fck", "fck", "MPa", "Materials", 30.0),
            fld("fyk", "fyk", "MPa", "Materials", 500.0),
            fld("gk", "Superimposed dead load g k (excl. self-weight)", "kN/m²", "Actions", 1.5),
            fld("qk", "Imposed load q k", "kN/m²", "Actions", 3.0),
        ],
    }
}

pub fn run(v: &Value) -> ModResult {
    let d0 = def();
    let ps = match v.get("param_set").and_then(|p| p.as_str()).and_then(params::get) {
        Some(p) => p,
        None => return fail(vec!["Unknown or unavailable parameter set - select one explicitly".into()]),
    };
    // case 0 (simply supported) is a valid choice: probe the positive-number check with 1
    let case_no = match num(v, "case") {
        Some(c) if c.fract() == 0.0 && (0.0..=9.0).contains(&c) => c as usize,
        _ => return fail(vec!["Edge conditions must be a case from 0 to 9".into()]),
    };
    let mut probe = v.clone();
    if let Some(o) = probe.as_object_mut() {
        o.insert("case".into(), serde_json::json!(1.0));
    }
    let x = match require(&probe, &d0, false) {
        Ok(x) => x,
        Err(e) => return fail(e),
    };
    let (lx, ly, h, cover, phi, fck, fyk, gk, qk) = (x[0], x[1], x[3], x[4], x[5], x[6], x[7], x[8], x[9]);
    let mut errs = vec![];
    if ly < lx {
        errs.push("l y must be the longer span (l y ≥ l x)".to_string());
    }
    if !(12.0..=50.0).contains(&fck) {
        errs.push("fck must be within 12-50 MPa".to_string());
    }
    if h < 100.0 || h > 500.0 {
        errs.push("Slab thickness must be between 100 and 500 mm".to_string());
    }
    if h - cover - 1.5 * phi < 50.0 {
        errs.push("Effective depth of the inner layer below 50 mm: increase h or reduce cover/bar size".to_string());
    }
    if !errs.is_empty() {
        return fail(errs);
    }
    let r = ly / lx;
    let mut t = Trace::new();
    let (s1, s2, s3, s4, s5) =
        ("1. Design data and method", "2. Actions and moments", "3. Flexural design", "4. Shear", "5. Serviceability: deflection");
    t.step(s1, "Panel, materials and loads", "", "", &format!("l_x = {} mm;  l_y = {} mm;  l_y/l_x = {:.3};  h = {} mm;  cover = {} mm;  H{} both ways;  f_ck = {} MPa;  f_yk = {} MPa;  g_k = {} kN/m^{{2}};  q_k = {} kN/m^{{2}}", lx, ly, r, h, cover, phi, fck, fyk, gk, qk), "", "Rectangular panel, uniformly loaded, supported on all four edges by beams or walls.");
    t.step(s1, "Method basis", "BS 8110-1:1997 Table 3.14, cl. 3.5.3.3 Eq 15; The Concrete Centre 'How to design concrete structures using Eurocode 2' ch. 3", "m_{sx} = β_{sx}·n·l_x^{2};   m_{sy} = β_{sy}·n·l_x^{2}", "EN 1992-1-1 gives no moment coefficients for two-way slabs; the yield-line-based BS 8110 coefficients are used with the EN 1990 ULS load", "Documented assumption", "Valid for ly/lx ≤ 2; beyond 2 the panel acts essentially one-way and the ly/lx = 2 coefficients are used.");
    if r > 2.0 {
        t.step(
            s1,
            "Aspect ratio above 2",
            "BS 8110-1 Table 3.14",
            "",
            &format!("l_y/l_x = {:.2} > 2.0", r),
            "Coefficients at l_y/l_x = 2.0 used",
            "Consider designing as a one-way slab.",
        );
    }
    let sw = 25.0 * h / 1000.0;
    let n = ps.gamma_g * (gk + sw) + ps.gamma_q * qk;
    t.step(
        s2,
        "Design load",
        "EN 1990 Eq 6.10",
        "n = γ_G·(g_k + 25·h) + γ_Q·q_k",
        &format!("= {:.2} × ({} + {:.2}) + {:.2} × {}", ps.gamma_g, gk, sw, ps.gamma_q, qk),
        &format!("n = {:.2} kN/m^{{2}}", n),
        &format!("Parameter set: {} [{}]", ps.label, ps.status),
    );
    let lxm = lx / 1000.0;
    let (bx_pos, bx_neg, by_pos, by_neg, k_sys, case_name) = if case_no == 0 {
        let r4 = r.min(2.0).powi(4);
        let ax = r4 / (8.0 * (1.0 + r4));
        let ay = r.min(2.0).powi(2) / (8.0 * (1.0 + r4));
        t.step(
            s2,
            "Moment coefficients, simply supported panel",
            "BS 8110-1 cl. 3.5.3.3, Eq 15 (Table 3.13)",
            "α_{sx} = (l_y/l_x)^{4} / {8[1 + (l_y/l_x)^{4}]};   α_{sy} = (l_y/l_x)^{2} / {8[1 + (l_y/l_x)^{4}]}",
            &format!("l_y/l_x = {:.3}", r.min(2.0)),
            &format!("α_{{sx}} = {:.4};  α_{{sy}} = {:.4}", ax, ay),
            "Corners not held down; no torsion reinforcement required.",
        );
        (ax, None, ay, None, 1.0, "Simply supported, corners free to lift")
    } else {
        let c = &cases()[case_no - 1];
        let bxp = interp(&c.sx_pos, r);
        let bxn = c.sx_neg.as_ref().map(|row| interp(row, r));
        t.step(
            s2,
            "Moment coefficients, restrained panel",
            "BS 8110-1 Table 3.14",
            "β_{sx} interpolated linearly in l_y/l_x;  β_{sy} independent of l_y/l_x",
            &format!("Case {}: {}", case_no, c.name),
            &format!(
                "β_{{sx}}+ = {:.4};  β_{{sx}}− = {};  β_{{sy}}+ = {:.3};  β_{{sy}}− = {}",
                bxp,
                bxn.map(|b| format!("{:.4}", b)).unwrap_or_else(|| "— (edge discontinuous)".into()),
                c.sy_pos,
                c.sy_neg.map(|b| format!("{:.3}", b)).unwrap_or_else(|| "—".into())
            ),
            "Torsion reinforcement is required at discontinuous corners (BS 8110-1 cl. 3.5.3.5): detail on drawings.",
        );
        (bxp, bxn, c.sy_pos, c.sy_neg, c.k, c.name)
    };
    let m = |b: f64| b * n * lxm * lxm;
    let (mx_p, my_p) = (m(bx_pos), m(by_pos));
    let mx_n = bx_neg.map(m);
    let my_n = by_neg.map(m);
    t.step(
        s2,
        "Design moments per metre width",
        "",
        "m = β·n·l_x^{2}",
        &format!("n·l_x^{{2}} = {:.2} × {:.3}^{{2}} = {:.2} kNm/m", n, lxm, n * lxm * lxm),
        &format!(
            "m_{{sx}}+ = {:.2};  m_{{sy}}+ = {:.2};  m_{{sx}}− = {};  m_{{sy}}− = {} kNm/m",
            mx_p,
            my_p,
            mx_n.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "—".into()),
            my_n.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "—".into())
        ),
        "",
    );
    let v_ed = n * lxm / 2.0;
    let fcd = ps.alpha_cc * fck / ps.gamma_c;
    let fyd = fyk / ps.gamma_s;
    let mut checks = vec![];
    let mut summary = vec![
        kv("Edge conditions", if case_no == 0 { case_name.to_string() } else { format!("Case {}: {}", case_no, case_name) }),
        kv("Design load n", format!("{:.2} kN/m²", n)),
    ];
    // short span bottom (outer layer)
    let s_max_p = (2.0 * h).min(250.0);
    let s_max_g = (3.0 * h).min(400.0);
    let design = |t: &mut Trace, name: &str, mom: f64, v: f64, cov: f64, smax: f64, checks: &mut Vec<crate::rc_beam::Check>| {
        slab_member_smax(t, s3, name, mom, v, h, cov, phi, fck, fcd, fyd, fyk, ps.gamma_c, smax, checks)
    };
    let mut steel = vec![];
    let mut asreq_x = 0.0;
    let mut dx = 0.0;
    let mut asprov_x = 0.0;
    for (label, mom, cov, shear) in [
        ("Short span, mid-span (B1)", Some(mx_p), cover, true),
        ("Long span, mid-span (B2)", Some(my_p), cover + phi, true),
        ("Short span, continuous edge (T)", mx_n, cover, false),
        ("Long span, continuous edge (T)", my_n, cover + phi, false),
    ] {
        let Some(mom) = mom else { continue };
        let mut local = vec![];
        // principal (short-span) steel in the area of maximum moment: s ≤ 2h ≤ 250 mm; elsewhere s ≤ 3h ≤ 400 mm
        let smax = if label.starts_with("Short span") { s_max_p } else { s_max_g };
        match design(&mut t, label, mom, if shear { v_ed } else { 0.0 }, cov, smax, &mut local) {
            Ok((asp, s, d)) => {
                if label.starts_with("Short span, mid") {
                    let as_req_flex = mom * 1e6
                        / (fyd * (0.95 * d).min(d / 2.0 * (1.0 + (1.0 - 2.0 * mom * 1e6 / (1000.0 * d * d * fcd)).max(0.0).sqrt())));
                    asreq_x = as_req_flex;
                    dx = d;
                    asprov_x = asp;
                }
                steel.push(kv(label, format!("H{} @ {:.0}  ({:.0} mm²/m, d = {:.0} mm)", phi, s, asp, d)));
                for c in local {
                    if shear || !c.name.contains("shear") {
                        checks.push(c);
                    }
                }
            }
            Err(e) => return fail(vec![e]),
        }
    }
    // spacing rules for two-way slabs (principal / secondary)
    t.step(
        s3,
        "Maximum bar spacing in areas of maximum moment",
        "EN 1992-1-1 cl. 9.3.1.1(3)",
        "s_{max,slabs} = 2h ≤ 250 mm (principal reinforcement in areas of concentrated load or maximum moment)",
        &format!("= min(2 × {} ; 250)", h),
        &format!("s_{{max}} = {:.0} mm", s_max_p),
        "Applied to the short-span mid-span steel.",
    );
    let s_x = 1000.0 * PI * phi * phi / 4.0 / asprov_x.max(1.0);
    checks.push(chk(
        "Bar spacing at maximum moment",
        "EN 1992-1-1 9.3.1.1(3)",
        format!("{:.0} mm", s_x),
        format!("{:.0} mm max", s_max_p),
        s_x / s_max_p,
        s_x <= s_max_p + 1e-9,
    ));
    t.step(
        s4,
        "Shear per metre width",
        "Conservative one-way strip assumption",
        "v_{Ed} = n·l_x/2",
        &format!("= {:.2} × {:.3} / 2", n, lxm),
        &format!("v_{{Ed}} = {:.1} kN/m (both directions)", v_ed),
        "Always on the safe side of the BS 8110 Table 3.15 shear coefficients.",
    );
    // deflection (short span)
    let rho0 = fck.sqrt() / 1000.0;
    let rho = asreq_x.max(1e-9) / (1000.0 * dx);
    let basic = if rho <= rho0 {
        k_sys * (11.0 + 1.5 * fck.sqrt() * rho0 / rho + 3.2 * fck.sqrt() * (rho0 / rho - 1.0).powf(1.5))
    } else {
        k_sys * (11.0 + 1.5 * fck.sqrt() * rho0 / rho)
    };
    let modf = ((500.0 / fyk) * (asprov_x / asreq_x.max(1e-9))).min(1.5);
    // Eq 7.16 grows without bound for very lightly reinforced slabs; limit the basic ratio to 40K (the cap given in
    // the UK National Annex, NA.2 Table NA.5 note) as a conservative engineering bound.
    let basic = basic.min(40.0 * k_sys);
    let allow = basic * modf;
    let actual = lx / dx;
    t.step(s5, "Span/effective depth, short span", "EN 1992-1-1 cl. 7.4.2, Eq 7.16a/b, Table 7.4N (two-way slabs checked on the shorter span)", "ρ_0 = √f_{ck}·10^{−3};  ρ = A_{s,req}/(b·d);  l/d = K[11 + 1.5√f_{ck}ρ_0/ρ (+ 3.2√f_{ck}(ρ_0/ρ − 1)^{3/2})];  × (500/f_{yk})(A_{s,prov}/A_{s,req}) ≤ 1.5", &format!("K = {};  ρ_0 = {:.5};  ρ = {:.5};  basic = {:.1};  factor = {:.2}", k_sys, rho0, rho, basic, modf), &format!("(l/d)_{{allow}} = {:.1};  (l/d)_{{actual}} = {:.0}/{:.1} = {:.1}", allow, lx, dx, actual), "K = 1.0 simply supported, 1.3 one or more edges discontinuous, 1.5 interior panel (Table 7.4N). Basic ratio limited to 40K (conservative bound for lightly reinforced slabs).");
    checks.push(chk(
        "Deflection (span/depth)",
        "EN 1992-1-1 7.4.2",
        format!("{:.1}", actual),
        format!("{:.1} allowed", allow),
        actual / allow,
        actual <= allow,
    ));
    summary.push(kv("l y / l x", format!("{:.3}", r)));
    summary.push(kv("m sx+ / m sy+", format!("{:.2} / {:.2} kNm/m", mx_p, my_p)));
    if mx_n.is_some() || my_n.is_some() {
        summary.push(kv(
            "m sx− / m sy−",
            format!(
                "{} / {} kNm/m",
                mx_n.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "—".into()),
                my_n.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "—".into())
            ),
        ));
    }
    summary.extend(steel);
    let mut extra = vec![(
        "INFO",
        "Moment coefficients from BS 8110-1 Table 3.14 / Eq 15 (documented method basis); section design to EN 1992-1-1.".to_string(),
    )];
    if case_no != 0 {
        extra.push(("INFO", "Provide torsion reinforcement at corners where edges are discontinuous (BS 8110-1 cl. 3.5.3.5).".to_string()));
    }
    let mut res = finish(
        t,
        checks,
        &ps.status,
        summary,
        vec![],
        extra,
        vec![
            "Implemented: BS 8110 coefficient moments (9 restrained cases and the simply supported panel), EN 1992-1-1 flexure, minimum steel, bar spacing, conservative shear, span/depth deflection on the short span.".into(),
            "Assumptions: uniform load, rectangular panel supported on all edges, adjacent spans and loads similar (coefficient method conditions). Openings, point loads, and unequal adjacent spans require a yield-line or finite-element analysis.".into(),
            "A PASS applies only to the checks listed and within the stated assumptions. It is not an approval by a registered engineer.".into(),
        ],
        Drawing::TwoWay { lx, ly, h, case: case_no as u32 },
    );
    res.outputs = vec![out("n", "Design load n", n, "kN/m²"), out("v_edge", "Edge reaction (per m, conservative)", v_ed, "kN/m")];
    res
}
