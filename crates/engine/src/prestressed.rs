//! Simply supported prestressed concrete beam, rectangular section, bonded tendons (pre- or post-tensioned)
//! to EN 1992-1-1:2004: tendon stress limits (5.10.2.1, 5.10.3), concrete stress limits at transfer (5.10.2.2) and
//! in service (7.2), decompression / crack limitation (7.3.1 Table 7.1N), ULS flexure (6.1) and shear (6.2.2 with
//! the prestress term). Losses are input as percentages (immediate and time-dependent) — the engineer's loss
//! calculation per 5.10.4–5.10.6 is outside this module and is stated as an input.
use crate::module::*;
use crate::params;
use crate::trace::Trace;
use serde_json::Value;

pub fn def() -> ModDef {
    ModDef {
        id: "prestressed",
        name: "Prestressed beam",
        title: "Prestressed concrete beam (bonded, simply supported)",
        subtitle: "EN 1992-1-1:2004 · Transfer and service stresses, decompression, ULS flexure and shear, rectangular section",
        available: true,
        has_check_mode: false,
        fields: vec![
            fld("span", "Span L", "mm", "Geometry", 12000.0),
            fld("b", "Width b", "mm", "Geometry", 400.0),
            fld("h", "Depth h", "mm", "Geometry", 800.0),
            fld("e", "Tendon eccentricity at mid-span e (below centroid)", "mm", "Prestress", 250.0),
            fld("ap", "Tendon area A p", "mm²", "Prestress", 1500.0),
            fld("sigma_pm0", "Tendon stress after immediate losses σ pm0", "MPa", "Prestress", 1300.0),
            fld("loss_lt", "Time-dependent losses", "%", "Prestress", 15.0),
            fld("fpk", "Tendon tensile strength f pk", "MPa", "Materials", 1860.0),
            fld("fp01k", "Tendon 0.1% proof stress f p0.1k", "MPa", "Materials", 1600.0),
            fld("fck", "fck", "MPa", "Materials", 40.0),
            fld("fck_t", "Concrete strength at transfer f ck(t)", "MPa", "Materials", 28.0),
            fld("gk", "Superimposed dead load g k (excl. self-weight)", "kN/m", "Actions", 8.0),
            fld("qk", "Imposed load q k", "kN/m", "Actions", 12.0),
            fld("psi2", "Quasi-permanent factor ψ 2", "-", "Actions", 0.3),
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
    let (span, b, h, e, ap, s_pm0, loss, fpk, fp01k, fck, fck_t, gk, qk, psi2) =
        (x[0], x[1], x[2], x[3], x[4], x[5], x[6], x[7], x[8], x[9], x[10], x[11], x[12], x[13]);
    let mut errs = vec![];
    if e >= h / 2.0 - 40.0 {
        errs.push("Eccentricity leaves less than 40 mm to the soffit: reduce e".to_string());
    }
    if !(25.0..=90.0).contains(&fck) {
        errs.push("fck must be between 25 and 90 MPa for prestressed members".to_string());
    }
    if fck_t > fck {
        errs.push("f ck(t) cannot exceed fck".to_string());
    }
    if fp01k >= fpk {
        errs.push("f p0.1k must be less than f pk".to_string());
    }
    if loss >= 50.0 {
        errs.push("Time-dependent losses must be below 50 %".to_string());
    }
    if psi2 > 1.0 {
        errs.push("ψ 2 must not exceed 1.0".to_string());
    }
    if !errs.is_empty() {
        return fail(errs);
    }
    let mut t = Trace::new();
    let (s1, s2, s3, s4, s5, s6) = (
        "1. Design data",
        "2. Section and actions",
        "3. Tendon stress limits",
        "4. Stresses at transfer",
        "5. Stresses in service",
        "6. Ultimate limit state",
    );
    t.step(s1, "Member, prestress and materials", "", "", &format!("L = {} mm;  b × h = {} × {} mm;  e = {} mm;  A_p = {} mm^{{2}};  σ_pm0 = {} MPa;  long-term losses {} %;  f_pk = {} MPa;  f_p0.1k = {} MPa;  f_ck = {} MPa;  f_ck(t) = {} MPa;  g_k = {} kN/m;  q_k = {} kN/m;  ψ_2 = {}", span, b, h, e, ap, s_pm0, loss, fpk, fp01k, fck, fck_t, gk, qk, psi2), "", "Straight or draped tendon with the stated eccentricity at mid-span; stresses checked at mid-span. Compression positive.");
    let a = b * h;
    let z = b * h * h / 6.0;
    let lm = span / 1000.0;
    let sw = 25.0 * b * h / 1e6;
    let p0 = s_pm0 * ap; // N
    let pinf = p0 * (1.0 - loss / 100.0);
    let m_sw = sw * lm * lm / 8.0 * 1e6; // Nmm
    let m_k = (sw + gk + qk) * lm * lm / 8.0 * 1e6;
    let m_qp = (sw + gk + psi2 * qk) * lm * lm / 8.0 * 1e6;
    t.step(
        s2,
        "Section properties and moments",
        "",
        "A = b·h;  Z = b·h^{2}/6;  M = w·L^{2}/8",
        &format!("A = {:.0} mm^{{2}};  Z = {:.3}×10^{{6}} mm^{{3}};  self-weight = 25 × b × h = {:.2} kN/m", a, z / 1e6, sw),
        &format!("M_{{sw}} = {:.1};  M_{{k}} = {:.1};  M_{{qp}} = {:.1} kNm", m_sw / 1e6, m_k / 1e6, m_qp / 1e6),
        "",
    );
    t.step(
        s2,
        "Prestressing force",
        "EN 1992-1-1 cl. 5.10.3",
        "P_{m0} = σ_{pm0}·A_p;   P_{m,∞} = P_{m0}·(1 − losses)",
        &format!("= {} × {} ;  × (1 − {}/100)", s_pm0, ap, loss),
        &format!("P_{{m0}} = {:.0} kN;  P_{{m,∞}} = {:.0} kN", p0 / 1e3, pinf / 1e3),
        "Losses are user inputs (calculate per cl. 5.10.4-5.10.6).",
    );
    let s_max_jack = (0.8 * fpk).min(0.9 * fp01k);
    let s_max_pm0 = (0.75 * fpk).min(0.85 * fp01k);
    t.step(
        s3,
        "Maximum tendon stress after transfer",
        "EN 1992-1-1 cl. 5.10.2.1(1), 5.10.3(2)",
        "σ_{p,max} = min(0.8f_{pk} ; 0.9f_{p0.1k}) at tensioning;   σ_{pm0} ≤ min(0.75f_{pk} ; 0.85f_{p0.1k})",
        &format!("σ_p,max = {:.0} MPa;  limit after transfer = {:.0} MPa", s_max_jack, s_max_pm0),
        &format!("σ_{{pm0}} = {} MPa", s_pm0),
        "Recommended values; confirm the National Annex.",
    );
    let mut checks = vec![chk(
        "Tendon stress after transfer",
        "EN 1992-1-1 5.10.3(2)",
        format!("{:.0} MPa", s_pm0),
        format!("{:.0} MPa", s_max_pm0),
        s_pm0 / s_max_pm0,
        s_pm0 <= s_max_pm0,
    )];
    // transfer
    let fctm_t = 0.30 * fck_t.powf(2.0 / 3.0);
    let top_t = p0 / a - p0 * e / z + m_sw / z;
    let bot_t = p0 / a + p0 * e / z - m_sw / z;
    let lim_c_t = 0.6 * fck_t;
    t.step(
        s4,
        "Fibre stresses at transfer (P m0 + self-weight)",
        "EN 1992-1-1 cl. 5.10.2.2(5), 7.1(2)",
        "σ_{top} = P/A − P·e/Z + M_{sw}/Z;   σ_{bot} = P/A + P·e/Z − M_{sw}/Z;   σ_c ≤ 0.6f_{ck}(t);   σ_t ≥ −f_{ctm}(t)",
        &format!("P/A = {:.2};  P·e/Z = {:.2};  M_sw/Z = {:.2} MPa;  f_ctm(t) = {:.2} MPa", p0 / a, p0 * e / z, m_sw / z, fctm_t),
        &format!("σ_{{top}} = {:.2} MPa;  σ_{{bot}} = {:.2} MPa", top_t, bot_t),
        "Positive = compression.",
    );
    checks.push(chk(
        "Transfer: compression (soffit)",
        "EN 1992-1-1 5.10.2.2(5)",
        format!("{:.2} MPa", bot_t.max(top_t)),
        format!("{:.2} MPa", lim_c_t),
        bot_t.max(top_t) / lim_c_t,
        bot_t.max(top_t) <= lim_c_t,
    ));
    let tens_t = (-top_t.min(bot_t)).max(0.0);
    checks.push(chk(
        "Transfer: tension (top fibre)",
        "EN 1992-1-1 7.1(2)",
        format!("{:.2} MPa", tens_t),
        format!("{:.2} MPa", fctm_t),
        tens_t / fctm_t,
        tens_t <= fctm_t,
    ));
    // service
    let fctm = 0.30 * fck.powf(2.0 / 3.0);
    let top_k = pinf / a - pinf * e / z + m_k / z;
    let bot_k = pinf / a + pinf * e / z - m_k / z;
    let top_qp = pinf / a - pinf * e / z + m_qp / z;
    let bot_qp = pinf / a + pinf * e / z - m_qp / z;
    t.step(s5, "Fibre stresses in service (P m,∞)", "EN 1992-1-1 cl. 7.2(2), 7.2(3), 7.3.1 Table 7.1N", "Characteristic: σ_c ≤ 0.6f_{ck} (7.2(2));  quasi-permanent: σ_c ≤ 0.45f_{ck} (7.2(3), linear creep);  decompression: soffit remains in compression under the quasi-permanent combination (bonded tendons, XC2-XC4)", &format!("char.: σ_top = {:.2}, σ_bot = {:.2} MPa;  q-p: σ_top = {:.2}, σ_bot = {:.2} MPa", top_k, bot_k, top_qp, bot_qp), &format!("0.6f_ck = {:.1};  0.45f_ck = {:.1};  f_ctm = {:.2} MPa", 0.6 * fck, 0.45 * fck, fctm), "");
    let ck = top_k.max(bot_k);
    checks.push(chk(
        "Service: compression, characteristic",
        "EN 1992-1-1 7.2(2)",
        format!("{:.2} MPa", ck),
        format!("{:.2} MPa", 0.6 * fck),
        ck / (0.6 * fck),
        ck <= 0.6 * fck,
    ));
    let cqp = top_qp.max(bot_qp);
    checks.push(chk(
        "Service: compression, quasi-permanent",
        "EN 1992-1-1 7.2(3)",
        format!("{:.2} MPa", cqp),
        format!("{:.2} MPa", 0.45 * fck),
        cqp / (0.45 * fck),
        cqp <= 0.45 * fck,
    ));
    let tens_k = (-bot_k).max(0.0);
    checks.push(chk(
        "Service: tension, characteristic (uncracked)",
        "EN 1992-1-1 7.1(2)",
        format!("{:.2} MPa", tens_k),
        format!("{:.2} MPa", fctm),
        tens_k / fctm,
        tens_k <= fctm,
    ));
    // decompression: bot_qp >= 0; utilisation as demand moment over decompression moment
    let m_dec = (pinf / a + pinf * e / z) * z; // moment that brings the soffit to zero stress
    checks.push(chk(
        "Decompression, quasi-permanent",
        "EN 1992-1-1 7.3.1 Table 7.1N",
        format!("{:.1} kNm", m_qp / 1e6),
        format!("{:.1} kNm", m_dec / 1e6),
        m_qp / m_dec,
        bot_qp >= -1e-9,
    ));
    // ULS flexure
    let w_ed = ps.gamma_g * (sw + gk) + ps.gamma_q * qk;
    let m_ed = w_ed * lm * lm / 8.0 * 1e6;
    let dp = h / 2.0 + e;
    let fcd = ps.alpha_cc * fck / ps.gamma_c;
    let fpd = 0.9 * fpk / ps.gamma_s;
    let xu = ap * fpd / (0.8 * b * fcd);
    let mrd = ap * fpd * (dp - 0.4 * xu);
    let ep_ok = xu / dp <= 0.45;
    t.step(s6, "ULS moment resistance (tendon at design strength)", "EN 1992-1-1 cl. 3.3.6(7), 3.1.7, 6.1", "f_{pd} = 0.9f_{pk}/γ_s;   x = A_p·f_{pd}/(0.8·b·f_{cd});   M_{Rd} = A_p·f_{pd}·(d_p − 0.4x);   x/d_p ≤ 0.45 for the tendon to reach f_pd", &format!("w_Ed = {:.2} kN/m;  M_Ed = {:.1} kNm;  d_p = {:.0} mm;  f_pd = {:.0} MPa;  x = {:.1} mm (x/d_p = {:.3})", w_ed, m_ed / 1e6, dp, fpd, xu, xu / dp), &format!("M_{{Rd}} = {:.1} kNm", mrd / 1e6), "Untensioned reinforcement conservatively ignored. Horizontal top branch of the tendon stress-strain diagram (cl. 3.3.6(7)).");
    checks.push(chk(
        "ULS flexure",
        "EN 1992-1-1 6.1",
        format!("{:.1} kNm", m_ed / 1e6),
        format!("{:.1} kNm", mrd / 1e6),
        m_ed / mrd,
        m_ed <= mrd && ep_ok,
    ));
    // ULS shear at the support
    let v_ed = w_ed * lm / 2.0 * 1e3;
    let d = dp;
    let k = (1.0 + (200.0 / d).sqrt()).min(2.0);
    let rho = (ap / (b * d)).min(0.02);
    let sigma_cp = (pinf / a).min(0.2 * fcd);
    let vmin = 0.035 * k.powf(1.5) * fck.sqrt();
    let vrdc = ((0.18 / ps.gamma_c * k * (100.0 * rho * fck).powf(1.0 / 3.0)).max(vmin) + 0.15 * sigma_cp) * b * d;
    t.step(
        s6,
        "Shear resistance without shear reinforcement, with prestress",
        "EN 1992-1-1 cl. 6.2.2(1), Eq 6.2a/b",
        "V_{Rd,c} = [max(C_{Rd,c}·k·(100ρ_l f_{ck})^{1/3} ; v_{min}) + k_1·σ_{cp}]·b·d,  k_1 = 0.15,  σ_cp = P_{m,∞}/A ≤ 0.2f_{cd}",
        &format!("V_Ed = {:.1} kN;  k = {:.3};  ρ_l = {:.5};  σ_cp = {:.2} MPa", v_ed / 1e3, k, rho, sigma_cp),
        &format!("V_{{Rd,c}} = {:.1} kN", vrdc / 1e3),
        "Bonded tendons count in ρ_l. Where V_Ed > V_Rd,c, design links to cl. 6.2.3 (use the RC beam module's shear design).",
    );
    checks.push(chk(
        "ULS shear, no links",
        "EN 1992-1-1 6.2.2(1)",
        format!("{:.1} kN", v_ed / 1e3),
        format!("{:.1} kN", vrdc / 1e3),
        v_ed / vrdc,
        v_ed <= vrdc,
    ));
    let summary = vec![
        kv("P m0 / P m,∞", format!("{:.0} / {:.0} kN", p0 / 1e3, pinf / 1e3)),
        kv("Transfer stresses top / bottom", format!("{:.2} / {:.2} MPa", top_t, bot_t)),
        kv("Service (char.) top / bottom", format!("{:.2} / {:.2} MPa", top_k, bot_k)),
        kv("Service (q-p) top / bottom", format!("{:.2} / {:.2} MPa", top_qp, bot_qp)),
        kv("M Ed / M Rd", format!("{:.1} / {:.1} kNm", m_ed / 1e6, mrd / 1e6)),
        kv("V Ed / V Rd,c", format!("{:.1} / {:.1} kN", v_ed / 1e3, vrdc / 1e3)),
    ];
    let mut res = finish(
        t,
        checks,
        &ps.status,
        summary,
        vec![],
        vec![("AMBER", format!("Prestress losses ({} % long-term, immediate losses included in σ pm0) are inputs: verify them by calculation to cl. 5.10.4-5.10.6.", loss))],
        vec![
            "Implemented: tendon stress limits, transfer and service fibre stresses at mid-span, decompression, uncracked tension limit, ULS flexure with the tendon at f pd, ULS shear without links including σ cp.".into(),
            "NOT calculated here: prestress losses (inputs), end-block bursting and anchorage zones (cl. 8.10.3), transmission length (8.10.2), stresses near supports, deflection and camber, untensioned reinforcement, flanged sections.".into(),
            "A PASS applies only to the checks listed and within the stated assumptions. It is not an approval by a registered engineer.".into(),
        ],
        Drawing::Prestressed { b, h, e, ap },
    );
    res.outputs = vec![out("reaction", "Support reaction (ULS)", v_ed / 1e3, "kN"), out("m_ed", "Design moment M Ed", m_ed / 1e6, "kNm")];
    res
}
