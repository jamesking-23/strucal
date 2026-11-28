//! Pad footing under vertical load, moment and horizontal load: geotechnical stability checks (EN 1997-1:2004 with
//! the recommended partial factors of Annex A): bearing pressure distribution with eccentricity (SLS, against the
//! allowable pressure supplied by the geotechnical engineer), limit of eccentricity (cl. 6.5.4), overturning (EQU,
//! Table A.2) and sliding (cl. 6.5.3, drained, Design Approach 1 Combination 1). The reinforced concrete design of
//! the base under concentric load is in the "Pad footing" module.
use crate::module::*;
use crate::params;
use crate::trace::Trace;
use serde_json::Value;

pub fn def() -> ModDef {
    ModDef {
        id: "padecc",
        name: "Pad footing (eccentric)",
        title: "Pad footing with moment and horizontal load (stability)",
        subtitle: "EN 1997-1:2004 · Eccentric bearing pressure, eccentricity limit, overturning (EQU) and sliding (DA1-1)",
        available: true,
        has_check_mode: false,
        fields: vec![
            fld("ng", "Permanent vertical load N G,k", "kN", "Characteristic actions", 600.0),
            fld("nq", "Variable vertical load N Q,k", "kN", "Characteristic actions", 300.0),
            fld("mg", "Permanent moment M G,k (about the B axis)", "kNm", "Characteristic actions", 40.0),
            fld("mq", "Variable moment M Q,k", "kNm", "Characteristic actions", 80.0),
            fld("hq", "Variable horizontal load H Q,k (at top of footing)", "kN", "Characteristic actions", 40.0),
            fld("bx", "Footing length B (in the direction of the moment)", "mm", "Footing", 2400.0),
            fld("by", "Footing width L", "mm", "Footing", 2000.0),
            fld("d", "Footing depth D", "mm", "Footing", 600.0),
            fld("q_allow", "Allowable bearing pressure q allow", "kPa", "Ground", 300.0),
            fld("phi", "Soil friction angle φ′ (design value δ = φ′)", "°", "Ground", 30.0),
        ],
    }
}

pub fn run(v: &Value) -> ModResult {
    let d0 = def();
    let ps = match v.get("param_set").and_then(|p| p.as_str()).and_then(params::get) {
        Some(p) => p,
        None => return fail(vec!["Unknown or unavailable parameter set - select one explicitly".into()]),
    };
    // moments and horizontal load may be zero
    let mut probe = v.clone();
    for k in ["mg", "mq", "hq"] {
        if num(v, k) == Some(0.0) {
            if let Some(o) = probe.as_object_mut() {
                o.insert(k.into(), serde_json::json!(1e-9));
            }
        }
    }
    let x = match require(&probe, &d0, false) {
        Ok(x) => x,
        Err(e) => return fail(e),
    };
    let (ng, nq, mg, mq, hq, bx, by, dd, q_allow, phi) =
        (x[0], x[1], x[2].max(0.0), x[3].max(0.0), x[4].max(0.0), x[5], x[6], x[7], x[8], x[9]);
    let mut errs = vec![];
    if !(15.0..=45.0).contains(&phi) {
        errs.push("φ′ must be between 15° and 45°".to_string());
    }
    if !errs.is_empty() {
        return fail(errs);
    }
    let (b, l, dm) = (bx / 1000.0, by / 1000.0, dd / 1000.0);
    let w = 25.0 * b * l * dm;
    let mut t = Trace::new();
    let (s1, s2, s3, s4) = ("1. Design data", "2. Bearing pressure (SLS)", "3. Overturning (EQU)", "4. Sliding (DA1-1)");
    t.step(s1, "Footing, actions and ground", "", "", &format!("N_G,k = {} kN;  N_Q,k = {} kN;  M_G,k = {} kNm;  M_Q,k = {} kNm;  H_Q,k = {} kN;  B × L × D = {} × {} × {} mm;  q_allow = {} kPa;  φ′ = {}°", ng, nq, mg, mq, hq, bx, by, dd, q_allow, phi), "", "Moment acts about the axis parallel to L; horizontal load in the direction of B, applied at the top of the footing. Backfill weight and passive resistance conservatively ignored.");
    t.step(
        s1,
        "Self-weight of the footing",
        "",
        "W = 25 kN/m^{3} × B × L × D",
        &format!("= 25 × {:.2} × {:.2} × {:.2}", b, l, dm),
        &format!("W = {:.1} kN", w),
        &format!("Parameter set: {} [{}]", ps.label, ps.status),
    );
    // SLS bearing
    let n = ng + nq + w;
    let m = mg + mq + hq * dm;
    let e = m / n;
    let (qmax, qmin, full) = if e <= b / 6.0 {
        (n / (b * l) * (1.0 + 6.0 * e / b), n / (b * l) * (1.0 - 6.0 * e / b), true)
    } else {
        (2.0 * n / (3.0 * l * (b / 2.0 - e).max(1e-6)), 0.0, false)
    };
    t.step(
        s2,
        "Eccentricity and pressure distribution (characteristic combination)",
        "Statics; EN 1997-1 cl. 6.6 (allowable pressure from the geotechnical report)",
        "N = N_G + N_Q + W;  M = M_G + M_Q + H_Q·D;  e = M/N;  e ≤ B/6: q = N/(B·L)·(1 ± 6e/B);  e > B/6: q_max = 2N/[3L(B/2 − e)]",
        &format!("N = {:.1} kN;  M = {:.1} kNm;  e = {:.3} m;  B/6 = {:.3} m", n, m, e, b / 6.0),
        &format!(
            "q_{{max}} = {:.1} kPa;  q_{{min}} = {:.1} kPa ({})",
            qmax,
            qmin,
            if full { "full contact" } else { "partial contact, triangular" }
        ),
        "",
    );
    let mut checks = vec![chk(
        "Bearing pressure q max (SLS)",
        "EN 1997-1 6.6 / allowable",
        format!("{:.1} kPa", qmax),
        format!("{:.1} kPa", q_allow),
        qmax / q_allow,
        qmax <= q_allow,
    )];
    t.step(
        s2,
        "Limit of eccentricity",
        "EN 1997-1 cl. 6.5.4(1)",
        "e ≤ B/3 (special precautions beyond this limit)",
        &format!("e = {:.3} m;  B/3 = {:.3} m", e, b / 3.0),
        if e <= b / 3.0 { "Within the limit" } else { "Exceeds B/3" },
        "",
    );
    checks.push(chk(
        "Eccentricity limit (B/3)",
        "EN 1997-1 6.5.4",
        format!("{:.3} m", e),
        format!("{:.3} m", b / 3.0),
        e / (b / 3.0),
        e <= b / 3.0,
    ));
    // EQU
    let (g_stb, g_dst, q_dst) = (0.9, 1.1, 1.5);
    let m_stb = g_stb * (ng + w) * b / 2.0;
    let m_dst = g_dst * mg + q_dst * (mq + hq * dm);
    t.step(s3, "Overturning about the toe", "EN 1997-1 cl. 2.4.7.2, Annex A Table A.2 (EQU)", "M_{stb,d} = γ_{G,stb}·(N_G + W)·B/2;   M_{dst,d} = γ_{G,dst}·M_G + γ_{Q,dst}·(M_Q + H_Q·D);   γ_G,stb = 0.9, γ_G,dst = 1.1, γ_Q,dst = 1.5", &format!("M_stb = 0.9 × ({} + {:.1}) × {:.2}/2;  M_dst = 1.1 × {} + 1.5 × ({} + {} × {:.2})", ng, w, b, mg, mq, hq, dm), &format!("M_{{stb,d}} = {:.1} kNm;  M_{{dst,d}} = {:.1} kNm", m_stb, m_dst), "Favourable variable vertical load ignored.");
    checks.push(chk(
        "Overturning (EQU)",
        "EN 1997-1 2.4.7.2",
        format!("{:.1} kNm", m_dst),
        format!("{:.1} kNm", m_stb),
        m_dst / m_stb,
        m_dst <= m_stb,
    ));
    // sliding DA1-1: actions factored (1.0 favourable permanent, 1.5 variable), material factor 1.0
    let h_d = 1.5 * hq;
    let r_d = (ng + w) * phi.to_radians().tan();
    t.step(
        s4,
        "Sliding resistance, drained",
        "EN 1997-1 cl. 6.5.3(8) Eq 6.3a, (10); Annex A DA1 Combination 1",
        "H_d = γ_Q·H_Q,k;   R_d = V′_d·tan δ_d,  V′_d = 1.0·(N_G + W) (favourable),  δ = φ′ (cast in situ),  γ_R,h = 1.0",
        &format!("H_d = 1.5 × {} ;  R_d = ({} + {:.1}) × tan {}°", hq, ng, w, phi),
        &format!("H_{{d}} = {:.1} kN;  R_{{d}} = {:.1} kN", h_d, r_d),
        "Combination 2 (factored φ′) should also be checked by the geotechnical engineer; undrained sliding is not covered.",
    );
    checks.push(chk(
        "Sliding (DA1-1)",
        "EN 1997-1 6.5.3",
        format!("{:.1} kN", h_d),
        format!("{:.1} kN", r_d),
        if r_d > 0.0 { h_d / r_d } else { 9.99 },
        h_d <= r_d,
    ));
    let summary = vec![
        kv("Self-weight W", format!("{:.1} kN", w)),
        kv("e / B", format!("{:.3} m / {:.2} m", e, b)),
        kv("q max / q min", format!("{:.1} / {:.1} kPa", qmax, qmin)),
        kv("Contact", if full { "full".into() } else { "partial (uplift at the heel)".into() }),
        kv("M stb,d / M dst,d", format!("{:.1} / {:.1} kNm", m_stb, m_dst)),
        kv("R d / H d", format!("{:.1} / {:.1} kN", r_d, h_d)),
    ];
    let mut res = finish(
        t,
        checks,
        &ps.status,
        summary,
        vec![],
        vec![("AMBER", "The allowable bearing pressure and φ′ must come from the geotechnical investigation for this site.".to_string())],
        vec![
            "Implemented: eccentric bearing pressure (full and partial contact), eccentricity limit, overturning (EQU), drained sliding (DA1-1).".into(),
            "NOT implemented: biaxial eccentricity, bearing resistance from soil parameters (Annex D), settlement, undrained sliding, DA1 Combination 2, the RC design of the base (see Pad footing).".into(),
            "A PASS applies only to the checks listed and within the stated assumptions. It is not an approval by a registered engineer.".into(),
        ],
        Drawing::Pad { bx, by, cx: (bx * 0.2).min(600.0), cy: (by * 0.2).min(600.0), h: dd },
    );
    res.outputs = vec![out("qmax", "Maximum bearing pressure", qmax, "kPa")];
    res
}
