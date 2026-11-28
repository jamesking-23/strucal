// Plain-text output rule for every assistant answer, whichever tier produced it: no Markdown (asterisks, hash
// signs, line-start dashes, backticks, tables) and no LaTeX (dollar signs, backslashes). Equations use keyboard
// symbols and Unicode (π, ×, ÷, ², √). Sections use ALL CAPS headings and blank lines.
// The same normaliser runs in the assistant Edge Function; this copy guards cached and offline answers too.

const LATEX: [RegExp, string][] = [
  [/\\frac\{([^{}]*)\}\{([^{}]*)\}/g, "($1) ÷ ($2)"], [/\\sqrt\{([^{}]*)\}/g, "√($1)"], [/\\times/g, "×"], [/\\cdot/g, "·"],
  [/\\div/g, "÷"], [/\\leq?/g, "≤"], [/\\geq?/g, "≥"], [/\\pi/g, "π"], [/\\gamma/g, "γ"], [/\\varphi|\\phi/g, "φ"], [/\\eta/g, "η"],
  [/\\alpha/g, "α"], [/\\beta/g, "β"], [/\\sigma/g, "σ"], [/\\tau/g, "τ"], [/\\rho/g, "ρ"], [/\\varepsilon|\\epsilon/g, "ε"], [/\\lambda/g, "λ"],
  [/\\chi/g, "χ"], [/\\mu/g, "μ"], [/\\nu/g, "ν"], [/\\theta/g, "θ"], [/\\delta/g, "δ"], [/\\Delta/g, "Δ"], [/\\approx/g, "≈"], [/\\pm/g, "±"],
  [/\\text\{([^{}]*)\}/g, "$1"], [/\\mathrm\{([^{}]*)\}/g, "$1"], [/\\left|\\right/g, ""],
];

/** Normalises any text to the assistant's plain-text format. Idempotent. */
export function toPlainText(input: string): string {
  let t = input.replace(/\r\n/g, "\n");
  t = t.replace(/```[a-zA-Z]*\n?([\s\S]*?)```/g, "$1").replace(/`([^`]*)`/g, "$1");
  // flatten sub/superscripts first so nested arguments (\frac{M_{Ed}}{M_{Rd}}) resolve
  t = t.replace(/\^\{?2\}?/g, "²").replace(/\^\{?3\}?/g, "³").replace(/_\{([^{}]*)\}/g, "$1").replace(/\^\{([^{}]*)\}/g, "^($1)");
  for (const [a, b] of LATEX) t = t.replace(a, b);
  t = t.replace(/\$+/g, "").replace(/\\/g, "");
  t = t.replace(/^\s{0,3}#{1,6}\s*(.+)$/gm, (_m, h: string) => h.toUpperCase());
  t = t.replace(/\*\*([^*]+)\*\*/g, "$1").replace(/__([^_]+)__/g, "$1");
  t = t.replace(/(^|[^*])\*([^*\n]+)\*/g, "$1$2");
  t = t.replace(/^\s*[-*•]\s+/gm, "");
  t = t.replace(/^\s*\|.*\|\s*$/gm, (row) => row.replace(/\|/g, " ").replace(/\s{2,}/g, "  ").trim());
  t = t.replace(/^\s*:?-{3,}:?(\s*\|?\s*:?-{3,}:?)*\s*$/gm, "");
  t = t.replace(/\*/g, "").replace(/#/g, "");
  return t.replace(/[ \t]+\n/g, "\n").replace(/\n{3,}/g, "\n\n").trim();
}

/** True when text already satisfies the plain-text rule. */
export function isPlainText(t: string): boolean {
  return !/[*#`$\\]/.test(t) && !/^\s*-\s/m.test(t);
}
