//! Steel column base plate under axial compression (EN 1993-1-8:2005 cl. 6.2.5, 6.2.8.2; EN 1992-1-1 cl. 6.7 for the
//! concentration factor): design bearing strength of the joint, effective bearing width c around the I-section
//! footprint (T-stub model), compression resistance and plate projection.
use crate::module::*;
use crate::params;
use crate::trace::Trace;
use serde_json::Value;

pub fn def() -> ModDef {
    ModDef {
        id: "baseplate",
        name: "Column base plate",
        title: "Steel column base plate (axial compression)",
        subtitle: "EN 1993-1-8:2005 · Effective area (T-stub) method, cl. 6.2.5 and 6.2.8.2, grout and foundation bearing",
        available: true,
        has_check_mode: false,
        fields: vec![
            fld("n_ed", "Axial compression N Ed (ULS)", "kN", "Actions - ULS", 1500.0),
            fld("h", "Column depth h", "mm", "Column (HEB 240 shown)", 240.0),
            fld("b", "Column flange width b", "mm", "Column (HEB 240 shown)", 240.0),
            fld("tw", "Column web thickness t w", "mm", "Column (HEB 240 shown)", 10.0),
            fld("tf", "Column flange thickness t f", "mm", "Column (HEB 240 shown)", 17.0),
            fld("hp", "Base plate length h p", "mm", "Base plate", 400.0),
            fld("bp", "Base plate width b p", "mm", "Base plate", 400.0),
            fld("tp", "Base plate thickness t p", "mm", "Base plate", 25.0),
            fld("fyp", "Plate yield strength f y", "MPa", "Base plate", 275.0),
            fld("hc", "Foundation length (under the plate)", "mm", "Foundation", 900.0),
            fld("bc", "Foundation width (under the plate)", "mm", "Foundation", 900.0),
            fld("fck", "Foundation concrete fck", "MPa", "Foundation", 25.0),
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
    let (n_ed, h, b, tw, tf, hp, bp, tp, fyp, hc, bc, fck) = (x[0], x[1], x[2], x[3], x[4], x[5], x[6], x[7], x[8], x[9], x[10], x[11]);
    let mut errs = vec![];
    if hp < h || bp < b {
        errs.push("The base plate must be at least as large as the column footprint".to_string());
    }
    if hc < hp || bc < bp {
        errs.push("The foundation must be at least as large as the base plate".to_string());
    }
    if 2.0 * tf >= h || tw >= b {
        errs.push("Column section dimensions are inconsistent".to_string());
    }
    if !(235.0..=460.0).contains(&fyp) {
        errs.push("Plate fy must be between 235 and 460 MPa".to_string());
    }
    if !(12.0..=50.0).contains(&fck) {
        errs.push("fck must be within 12-50 MPa".to_string());
    }
    if !errs.is_empty() {
        return fail(errs);
    }
    let mut t = Trace::new();
    let (s1, s2, s3) = ("1. Design data", "2. Bearing strength of the joint", "3. Effective area and resistance");
    t.step(s1, "Column, plate and foundation", "", "", &format!("N_{{Ed}} = {} kN;  column {} × {} × {} × {} mm;  plate {} × {} × {} mm, f_y = {} MPa;  foundation {} × {} mm, f_ck = {} MPa", n_ed, h, b, tw, tf, hp, bp, tp, fyp, hc, bc, fck), "", "Concentric axial compression; grout of strength at least 0.2 × foundation strength and thickness ≤ 0.2 × smallest plate width (β_j = 2/3, cl. 6.2.5(7)). Holding-down bolts and shear transfer are checked separately.");
    let fcd = ps.alpha_cc * fck / ps.gamma_c;
    let alpha = ((hc * bc) / (hp * bp)).sqrt().min(3.0);
    let beta_j = 2.0 / 3.0;
    let fjd = beta_j * alpha * fcd;
    t.step(
        s2,
        "Design bearing strength",
        "EN 1993-1-8 cl. 6.2.5(7) Eq 6.6; EN 1992-1-1 cl. 6.7(2) Eq 6.63",
        "α = √(A_{c1}/A_{c0}) ≤ 3.0;   f_{jd} = β_j·α·f_{cd},  β_j = 2/3",
        &format!("f_cd = {:.2} MPa;  α = √({:.0} × {:.0} / ({:.0} × {:.0})) = {:.3}", fcd, hc, bc, hp, bp, alpha),
        &format!("f_{{jd}} = {:.2} MPa", fjd),
        "The foundation dimensions under the plate define A_c1 (distribution at 1:2 is assumed available).",
    );
    let c = tp * (fyp / (3.0 * fjd * ps.gamma_m0)).sqrt();
    t.step(
        s3,
        "Effective bearing width",
        "EN 1993-1-8 cl. 6.2.5(4) Eq 6.5",
        "c = t_p·√[f_y/(3·f_{jd}·γ_{M0})]",
        &format!("= {} × √[{} / (3 × {:.2} × {:.2})]", tp, fyp, fjd, ps.gamma_m0),
        &format!("c = {:.1} mm", c),
        "",
    );
    // effective area: two flange T-stubs + web T-stub, each limited by the plate edges
    let ox = (hp - h) / 2.0;
    let oy = (bp - b) / 2.0;
    let cx = c.min(ox);
    let cy = c.min(oy);
    let inward = c.min((h - 2.0 * tf) / 2.0);
    let flange = (b + 2.0 * cy) * (tf + cx + inward);
    let web_len = (h - 2.0 * tf - 2.0 * c).max(0.0);
    let web = web_len * (tw + 2.0 * c).min(bp);
    let aeff = (2.0 * flange + web).min(hp * bp);
    let nrd = aeff * fjd;
    t.step(s3, "Effective area and compression resistance", "EN 1993-1-8 cl. 6.2.5(3), Figure 6.4; cl. 6.2.8.2(1)", "A_{eff} = 2·(b + 2c)·(t_f + 2c) + (h − 2t_f − 2c)·(t_w + 2c)  (each T-stub limited by the plate edges);   N_{j,Rd} = A_{eff}·f_{jd}", &format!("plate projections: {:.1} mm (length), {:.1} mm (width);  flange T-stub = {:.0} mm^{{2}};  web T-stub = {:.0} mm^{{2}}", ox, oy, flange, web), &format!("A_{{eff}} = {:.0} mm^{{2}};  N_{{j,Rd}} = {:.0} kN", aeff, nrd / 1e3), "Where the T-stubs overlap (c large), A_eff is limited to the plate area.");
    let checks = vec![chk(
        "Compression resistance N j,Rd",
        "EN 1993-1-8 6.2.8.2",
        format!("{:.0} kN", n_ed),
        format!("{:.0} kN", nrd / 1e3),
        n_ed * 1e3 / nrd,
        n_ed * 1e3 <= nrd,
    )];
    let summary = vec![
        kv("α / f jd", format!("{:.3} / {:.2} MPa", alpha, fjd)),
        kv("Effective width c", format!("{:.1} mm", c)),
        kv("A eff", format!("{:.0} mm²", aeff)),
        kv("N j,Rd", format!("{:.0} kN", nrd / 1e3)),
    ];
    let mut res = finish(
        t,
        checks,
        &ps.status,
        summary,
        vec![],
        vec![("INFO", "Where the projection is smaller than c the effective area is truncated at the plate edge; the compression check governs.".to_string())],
        vec![
            "Implemented: concentration factor α, f jd with β j = 2/3, effective width c, T-stub effective area, compression resistance.".into(),
            "NOT implemented: bending moment at the base (cl. 6.2.8.3), holding-down bolts in tension, shear transfer (friction, bolts or shear key), column-to-plate welds, grout and anchor design.".into(),
            "A PASS applies only to the checks listed and within the stated assumptions. It is not an approval by a registered engineer.".into(),
        ],
        Drawing::BasePlate { hp, bp, h, b, tw, tf, c },
    );
    res.outputs = vec![out("n_ed", "Axial force N Ed", n_ed, "kN"), out("reaction", "Foundation load (ULS)", n_ed, "kN")];
    res
}
