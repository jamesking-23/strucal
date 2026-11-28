// INTENTS bank for the Tier 1 offline router. Each intent maps to one typed, deterministic function (handlers.ts).
// Examples are deliberately varied — formal, casual and Ugandan English / Luganda / Swahili phrasing — so the
// bge-small embedding generalises to how engineers actually type. Matching: cosine similarity ≥ 0.72 executes the
// command directly (after parameter extraction succeeds); below that the message goes to Tier 2/3.

export type IntentId =
  | "greet_user" | "help_menu" | "open_module" | "set_input" | "show_verdict" | "governing_check" | "list_failing"
  | "export_sheet" | "reset_inputs" | "toggle_theme" | "navigate" | "bar_area" | "bar_spacing_area" | "concrete_class"
  | "steel_grade" | "convert_units" | "udl_moment" | "point_moment" | "self_weight" | "uls_load" | "formula_lookup" | "engine_version";

export interface Intent { id: IntentId; label: string; examples: string[] }

export const INTENT_THRESHOLD = 0.72;

export const INTENTS: Intent[] = [
  { id: "greet_user", label: "Greeting", examples: ["hello", "hi there", "good morning StruCal", "hey, how are you", "oli otya", "gyebale ko ssebo", "how far boss", "habari, I need some help"] },
  { id: "help_menu", label: "What the assistant can do", examples: ["what can you do", "help", "show me the commands", "how do I use this assistant", "eh banange, what can I ask you", "list your features", "menu please", "nkole ki wano, what are my options"] },
  { id: "open_module", label: "Open a calculation module", examples: ["open the steel beam module", "switch to punching shear", "take me to the two-way slab", "I want to design a column", "load the retaining wall calculator", "go to masonry wall", "design a prestressed beam", "mpa the pad footing calc"] },
  { id: "set_input", label: "Set an input value", examples: ["set width to 300", "change fck to 35", "make the span 6000", "depth = 600", "put the moment at 250", "use a cover of 40", "update shear to 150 kN", "kale, set b to 350"] },
  { id: "show_verdict", label: "Current result", examples: ["does it pass", "is my design ok", "what is the result", "pass or fail?", "is the member adequate", "check the status", "did the beam pass", "status yange eri etya"] },
  { id: "governing_check", label: "Governing check", examples: ["which check governs", "what is the governing limit state", "what is the highest utilisation", "what controls the design", "show me the critical check", "which ratio is the worst", "what governs here", "the most stressed check"] },
  { id: "list_failing", label: "Failing checks", examples: ["what is failing", "which checks fail", "show the failed checks", "why does it fail", "list the problems", "what needs fixing", "errors in the design", "what went wrong eh"] },
  { id: "export_sheet", label: "Export the calculation sheet", examples: ["export the calculation sheet", "download the report", "print to pdf", "save it as a word document", "give me the calc sheet", "export as html", "I need the report for my supervisor", "print the calculation"] },
  { id: "reset_inputs", label: "Reset inputs", examples: ["reset the inputs", "start over", "restore the default values", "clear everything", "go back to defaults", "reset this module", "anza upya, reset it", "begin again from scratch"] },
  { id: "toggle_theme", label: "Switch theme", examples: ["switch to dark mode", "use the light theme", "change the theme", "turn on dark mode", "make it dark", "obsidian theme please", "drafting theme", "the screen is too bright"] },
  { id: "navigate", label: "Go to a page", examples: ["go to projects", "open the standards page", "show my account", "take me to the home page", "open the formula registry", "go to account settings", "open the workbench", "show me my project list"] },
  { id: "bar_area", label: "Bar area", examples: ["area of a 20mm bar", "what is the area of 4H20", "steel area for 3T16", "H25 area", "how much steel in 5 no. H12", "area of a y16 bar", "As for 6H20", "cross-sectional area of 2 H32"] },
  { id: "bar_spacing_area", label: "Bar spacing area per metre", examples: ["H12 at 150 gives how much steel per metre", "area of T10 @ 200", "steel per metre for H16@250", "mm2 per m for y12 at 125", "As provided by H10 at 150 centres", "what does H20 at 200 give per metre"] },
  { id: "concrete_class", label: "Concrete class properties", examples: ["properties of C30/37", "what is fctm for C25", "Ecm of C40/50 concrete", "fcd for C30", "tell me about grade 30 concrete", "strength of C35 concrete", "C28/35 values"] },
  { id: "steel_grade", label: "Steel grade properties", examples: ["fy of S355", "S275 properties", "what is the ultimate strength of S235", "epsilon for S460", "yield strength of S355 steel", "S355 fu value"] },
  { id: "convert_units", label: "Unit conversion", examples: ["convert 100 kN to kips", "250 MPa in psi", "how many feet is 6 m", "12 in to mm", "50 kNm to kip ft", "5 kPa to psf", "1000 mm2 in in2", "change 30 ksi into MPa"] },
  { id: "udl_moment", label: "UDL span moment", examples: ["moment for 10 kN/m over 6 m", "bending moment w = 12 kN/m span 5 m", "simply supported beam 8 kN/m on a 4 m span moment", "wl2/8 for 15 kN/m and 7 m", "max moment for a UDL of 20 kN/m over 5 m"] },
  { id: "point_moment", label: "Central point load moment", examples: ["50 kN point load on a 4 m span moment", "central point load 30 kN over 6 m", "PL/4 for 80 kN and 5 m", "moment from a 40 kN load at midspan of 3 m"] },
  { id: "self_weight", label: "Concrete self-weight", examples: ["self weight of a 300x600 beam", "dead load of a 250 by 500 concrete beam", "weight per metre of a 300x450 section", "how heavy is a 230x450 beam per metre"] },
  { id: "uls_load", label: "ULS factored load", examples: ["ULS load for gk 5 qk 3", "factored load dead 10 live 5", "1.35gk + 1.5qk with gk 4 qk 2.5", "design load with permanent 6 and variable 3"] },
  { id: "formula_lookup", label: "Formula registry lookup", examples: ["show the formula for punching shear", "which clause covers crack control", "what is EC2 6.4", "registry entry for torsion", "where is the deflection rule", "clause for lateral torsional buckling", "find the formula for bearing pressure"] },
  { id: "engine_version", label: "Engine version", examples: ["what version is the engine", "engine version", "which StruCal version am I on", "what build is this"] },
];

const STOP = new Set(["the", "a", "an", "of", "to", "for", "is", "me", "my", "and", "in", "on", "it", "this", "please", "i", "what", "how", "do"]);
const tokens = (s: string) => s.toLowerCase().replace(/[^a-z0-9φ/@ ]/g, " ").split(/\s+/).filter((w) => w && !STOP.has(w));

/**
 * Lexical fallback used when the embedding model cannot load (very old browser, blocked WASM): best Dice
 * coefficient over the intent examples, scaled into the same 0-1 range. It is deliberately stricter than the
 * embedding path, so an uncertain message goes online rather than running a wrong command.
 */
export function lexicalScores(msg: string): { id: IntentId; score: number }[] {
  const q = new Set(tokens(msg));
  return INTENTS.map((it) => {
    let best = 0;
    for (const ex of it.examples) {
      const e = new Set(tokens(ex));
      const inter = [...q].filter((w) => e.has(w)).length;
      const dice = (2 * inter) / Math.max(1, q.size + e.size);
      best = Math.max(best, dice);
    }
    return { id: it.id, score: best };
  }).sort((a, b) => b.score - a.score);
}
