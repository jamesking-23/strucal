// Parameter extraction for the offline router: numbers, bar notation, material classes, units and spans are parsed
// with regular expressions BEFORE any deterministic function runs, so a command never executes on a guess.

export type Bars = { n: number; dia: number; spacing?: number };

const num = (s: string) => Number(s.replace(",", "."));

/** All plain numbers in a message, in order. */
export function numbers(msg: string): number[] {
  return Array.from(msg.matchAll(/(?<![A-Za-z])-?\d+(?:[.,]\d+)?/g)).map((m) => num(m[0])).filter((x) => Number.isFinite(x));
}

/** Reinforcement such as "4H20", "4 no. H20", "H12@150", "T16 at 200", "y10", "20 mm bar", "φ16". */
export function bars(msg: string): Bars | null {
  const s = msg.replace(/Ø|ø|⌀/g, "φ");
  let m = s.match(/(\d{1,2})\s*(?:no\.?\s*|x\s*|×\s*)?[HhTtYy](\d{1,2})\b/);
  if (m) return { n: Number(m[1]), dia: Number(m[2]) };
  m = s.match(/\b[HhTtYyφ]\s?(\d{1,2})\s*(?:@|at|c\/c|centres|spacing)\s*(\d{2,3})/i);
  if (m) return { n: 1, dia: Number(m[1]), spacing: Number(m[2]) };
  m = s.match(/\b[HhTtYyφ]\s?(\d{1,2})\b/);
  if (m) return { n: 1, dia: Number(m[1]) };
  m = s.match(/(\d{1,2})\s*mm\s*(?:diameter\s*)?bars?/i);
  if (m) return { n: 1, dia: Number(m[1]) };
  return null;
}

/** Concrete class "C30/37", "C30", "grade 30 concrete" → fck. */
export function concreteFck(msg: string): number | null {
  let m = msg.match(/\bC\s?(\d{2})(?:\s*\/\s*\d{2})?\b/i);
  if (m) return Number(m[1]);
  m = msg.match(/(?:grade|class)\s*(\d{2})\s*(?:concrete)?/i);
  if (m && /concrete/i.test(msg)) return Number(m[1]);
  return null;
}

/** Structural steel grade "S355" → fy. */
export function steelFy(msg: string): number | null {
  const m = msg.match(/\bS\s?(235|275|355|460)\b/i);
  return m ? Number(m[1]) : null;
}

const UNIT_ALIASES: [RegExp, string][] = [
  [/^(kn·?m|knm|kilonewton.?met(?:er|re)s?)$/i, "kNm"], [/^(kn|kilonewtons?)$/i, "kN"], [/^(kips?|k)$/i, "kip"], [/^(kip.?ft|kip·ft|k.?ft)$/i, "kipft"],
  [/^(lbf|lbs?|pounds?)$/i, "lbf"], [/^(tonnes?|t)$/i, "tonne"], [/^(mpa|n\/mm2|n\/mm²)$/i, "MPa"], [/^(kpa|kn\/m2|kn\/m²)$/i, "kPa"],
  [/^psi$/i, "psi"], [/^ksi$/i, "ksi"], [/^psf$/i, "psf"], [/^(mm|millimet(?:er|re)s?)$/i, "mm"], [/^(m|met(?:er|re)s?)$/i, "m"],
  [/^(in|inch(?:es)?|")$/i, "in"], [/^(ft|feet|foot|')$/i, "ft"], [/^(mm2|mm²)$/i, "mm2"], [/^(in2|in²|sq\.?\s*in)$/i, "in2"],
];
export function unit(u: string): string | null {
  const t = u.trim();
  for (const [re, name] of UNIT_ALIASES) if (re.test(t)) return name;
  return null;
}

/** "convert 100 kN to kips", "250 MPa in psi", "how many feet is 6 m". */
export function conversion(msg: string): { value: number; from: string; to: string } | null {
  const m = msg.match(/(-?\d+(?:[.,]\d+)?)\s*([a-zA-Z²"'·./0-9]+?)\s+(?:to|in|into|as)\s+([a-zA-Z²"'·./0-9]+)/i);
  if (m) {
    const from = unit(m[2]);
    const to = unit(m[3]);
    if (from && to) return { value: num(m[1]), from, to };
  }
  const q = msg.match(/how many\s+([a-zA-Z²"']+)\s+(?:is|are|in)\s+(-?\d+(?:[.,]\d+)?)\s*([a-zA-Z²"'·./]+)/i);
  if (q) {
    const to = unit(q[1]);
    const from = unit(q[3]);
    if (from && to) return { value: num(q[2]), from, to };
  }
  return null;
}

/** "10 kN/m over 6 m", "w = 12 kN/m, span 5 m" → load and span (m). Spans given in mm are converted. */
export function udl(msg: string): { w: number; span: number } | null {
  const w = msg.match(/(\d+(?:[.,]\d+)?)\s*kn\s*\/\s*m(?!\s*[²2])/i);
  const sp = msg.match(/(?:span|over|length|l\s*=)\s*(?:of\s*)?(\d+(?:[.,]\d+)?)\s*(mm|m)\b/i) ?? msg.match(/(\d+(?:[.,]\d+)?)\s*(mm|m)\s*(?:span|long)/i);
  if (!w || !sp) return null;
  const span = sp[2].toLowerCase() === "mm" ? num(sp[1]) / 1000 : num(sp[1]);
  return { w: num(w[1]), span };
}

/** "50 kN point load on a 4 m span". */
export function pointLoad(msg: string): { p: number; span: number } | null {
  const p = msg.match(/(\d+(?:[.,]\d+)?)\s*kn(?!\s*\/)(?!m)/i);
  const sp = msg.match(/(\d+(?:[.,]\d+)?)\s*(mm|m)\b(?:\s*span)?/i);
  if (!p || !sp) return null;
  const span = sp[2].toLowerCase() === "mm" ? num(sp[1]) / 1000 : num(sp[1]);
  return { p: num(p[1]), span };
}

/** Section size "300x500", "300 by 500 mm", "b=300 h=500". */
export function section(msg: string): { b: number; h: number } | null {
  let m = msg.match(/(\d{2,4})\s*(?:x|×|by)\s*(\d{2,4})/i);
  if (m) return { b: Number(m[1]), h: Number(m[2]) };
  const b = msg.match(/\bb\s*=\s*(\d{2,4})/i);
  const h = msg.match(/\bh\s*=\s*(\d{2,4})/i);
  if (b && h) return { b: Number(b[1]), h: Number(h[1]) };
  return null;
}

/** "gk 5 qk 3", "dead 5 live 3". */
export function gkqk(msg: string): { gk: number; qk: number } | null {
  const g = msg.match(/(?:gk|g_k|dead(?:\s*load)?|permanent)\s*(?:=|of|is)?\s*(\d+(?:[.,]\d+)?)/i);
  const q = msg.match(/(?:qk|q_k|live(?:\s*load)?|imposed|variable)\s*(?:=|of|is)?\s*(\d+(?:[.,]\d+)?)/i);
  return g && q ? { gk: num(g[1]), qk: num(q[1]) } : null;
}

/** "set width to 300", "make fck 35", "depth = 600" → field phrase and value. */
export function assignment(msg: string): { phrase: string; value: number } | null {
  const m = msg.match(/(?:set|change|make|put|use|update)?\s*(?:the\s+)?([a-zA-Zφγψ][\w\sφγψ,.()-]{0,40}?)\s*(?:to|=|:|as|at)\s*(-?\d+(?:[.,]\d+)?)/i);
  return m ? { phrase: m[1].trim().toLowerCase(), value: num(m[2]) } : null;
}

/**
 * Key numbers / conditions of a general question: standard identifiers that change the answer (material classes,
 * clause numbers, bar sizes). They become part of the cache key so "C30/37" never returns a "C40/50" answer.
 */
export function keyNumbers(msg: string): string[] {
  const out = new Set<string>();
  for (const m of msg.matchAll(/\bC\s?\d{2}\s*\/\s*\d{2}\b|\bC\d{2}\b/gi)) out.add(m[0].replace(/\s/g, "").toUpperCase());
  for (const m of msg.matchAll(/\bS\s?(235|275|355|460)\b/gi)) out.add(`S${m[1]}`);
  for (const m of msg.matchAll(/\b(?:EN|BS)\s?\d{3,4}(?:-\d(?:-\d)?)?\b/gi)) out.add(m[0].replace(/\s/g, "").toUpperCase());
  for (const m of msg.matchAll(/\b(?:cl(?:ause)?\.?|table|eq(?:uation)?\.?)\s*(\d+(?:\.\d+)*[A-Z]?)/gi)) out.add(`#${m[1]}`);
  for (const m of msg.matchAll(/\b[HTY](\d{1,2})\b/g)) out.add(`H${m[1]}`);
  return Array.from(out).sort();
}

/**
 * Dynamic personal numbers: values that describe the user's own member (dimensions, loads, stresses with units) or
 * references to "my/this" design. Such questions are answered but never written to the shared cache.
 */
export function hasPersonalNumbers(msg: string): boolean {
  return /\b\d+(?:[.,]\d+)?\s*(?:mm|cm|m|kn|knm|kn\/m|kn\/m2|kpa|mpa|n\/mm2|kg|t|%|°)\b/i.test(msg)
    || /\b(?:my|our|this|these)\s+(?:beam|column|slab|wall|footing|design|calc|calculation|result|project|section|member)\b/i.test(msg);
}
