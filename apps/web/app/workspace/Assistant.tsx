// StruCal Assistant window: a non-modal floating panel docked bottom-right. Conversation thread with the 3-tier
// pipeline (offline commands → shared cache → online model), calculation explanations, and "fill inputs from a
// description" with explicit confirmation. It never calculates design values itself: offline numbers come from the
// Rust engine, online text only explains them.
"use client";
import { useCallback, useEffect, useRef, useState } from "react";
import Link from "next/link";
import { useSession } from "../../lib/session";
import { askAssistantFull, OFFLINE_MESSAGE, OfflineError, parseProposal, type AssistantTask } from "../../lib/assistant";
import { modelStatus, prepareAssistant, respond, type Source } from "../../lib/assistant/pipeline";
import { onEmbedderStatus } from "../../lib/assistant/embedder";
import { toPlainText } from "../../lib/assistant/plain";
import type { AssistantApp } from "../../lib/assistant/handlers";
import { visibleFields } from "../../lib/form";
import type { FormValues, ModDef, ModResult } from "../../lib/types";
import { Button, Spinner } from "../ui/primitives";
import { IconClose, IconSpark } from "../ui/icons";

type Props = { open: boolean; onClose: () => void; def: ModDef; values: FormValues; res: ModResult | null; onApply: (patch: Record<string, number>) => void; app: AssistantApp };
type Proposal = { proposals: Record<string, number>; missing: string[]; notes: string };
type Msg = { id: number; role: "user" | "assistant"; text: string; source?: Source; proposal?: Proposal };

const CALC_ACTIONS: [AssistantTask, string][] = [["summarise", "Summarise"], ["governing", "Why it governs"], ["explain", "Explain working"], ["missing", "What's missing"]];
const SUGGEST = ["Does it pass?", "Which check governs?", "Area of 4H20", "Properties of C30/37", "Open two-way slab", "What is lateral torsional buckling?"];
const SOURCE_LABEL: Record<Source, string> = { offline: "Offline · engine", cache: "Cached answer", online: "Online · AI explanation", notice: "" };

let nextId = 1;

export default function Assistant({ open, onClose, def, values, res, onApply, app }: Props) {
  const auth = useSession();
  const signedIn = auth.status === "signed-in";
  const [msgs, setMsgs] = useState<Msg[]>([]);
  const [q, setQ] = useState("");
  const [busy, setBusy] = useState(false);
  const [mode, setMode] = useState<"ask" | "describe">("ask");
  const [model, setModel] = useState(modelStatus());
  const [step, setStep] = useState(-1);
  const list = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLTextAreaElement>(null);

  useEffect(() => onEmbedderStatus(() => setModel(modelStatus())), []);
  useEffect(() => { if (open) { prepareAssistant(); input.current?.focus(); } }, [open]);
  useEffect(() => { setStep(-1); }, [def.id]);
  useEffect(() => { list.current?.scrollTo({ top: list.current.scrollHeight, behavior: "smooth" }); }, [msgs, busy]);
  useEffect(() => {
    if (!open) return;
    const key = (e: KeyboardEvent) => { if (e.key === "Escape") onClose(); };
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [open, onClose]);

  const fields = visibleFields(def, values.mode);
  const calcContext = useCallback(() => ({
    module: def.title, module_id: def.id, mode: values.mode, parameter_set_status: res?.param_status,
    inputs: Object.fromEntries(fields.map((f) => [f.label, `${values[f.key]} ${f.unit}`.trim()])),
    summary: res?.summary, checks: res?.checks, observations: res?.observations, scope_notes: res?.scope_notes, errors: res?.errors,
    step: step >= 0 ? res?.trace.steps[step] : undefined,
    trace: res?.trace.steps.map((s, i) => ({ n: i + 1, section: s.section, title: s.title, reference: s.reference, calculation: s.calculation, output: s.output, comment: s.comment })),
    trace_hash: res?.trace_hash,
  }), [def, values, res, fields, step]);

  const push = (m: Omit<Msg, "id">) => setMsgs((all) => [...all, { ...m, id: nextId++ }]);

  const send = async (text: string) => {
    const t = text.trim();
    if (!t || busy) return;
    setQ("");
    push({ role: "user", text: t });
    setBusy(true);
    try {
      if (mode === "describe") {
        if (!signedIn) { push({ role: "assistant", text: "Filling inputs from a description uses the online model and needs a StruCal account. Sign in on the Account page.", source: "notice" }); return; }
        const r = await askAssistantFull("propose", t, { module: def.title, allowed_fields: fields.map((f) => ({ key: f.key, label: f.label, unit: f.unit })), current_inputs: Object.fromEntries(def.fields.map((f) => [f.key, values[f.key]])) });
        const p = parseProposal(r.answer, new Set(fields.map((f) => f.key)));
        push({ role: "assistant", text: Object.keys(p.proposals).length ? "Proposed inputs. Review each value before applying." : "No input values could be taken from the description.", source: "online", proposal: p });
      } else {
        const r = await respond(t, app, { signedIn, calcContext });
        push({ role: "assistant", text: r.text, source: r.source });
      }
    } catch (e) {
      push({ role: "assistant", text: e instanceof OfflineError ? OFFLINE_MESSAGE : e instanceof Error ? e.message : String(e), source: "notice" });
    } finally {
      setBusy(false);
    }
  };

  const calcAction = async (task: AssistantTask, label: string) => {
    if (busy) return;
    push({ role: "user", text: label + (task === "explain" && step >= 0 ? `: step ${step + 1}` : "") });
    setBusy(true);
    try {
      const r = await askAssistantFull(task, "", calcContext());
      push({ role: "assistant", text: toPlainText(r.answer), source: "online" });
    } catch (e) {
      push({ role: "assistant", text: e instanceof OfflineError ? OFFLINE_MESSAGE : e instanceof Error ? e.message : String(e), source: "notice" });
    } finally {
      setBusy(false);
    }
  };

  if (!open) return null;
  const fieldOf = (k: string) => def.fields.find((f) => f.key === k);
  const modelLabel = model === "ready" ? "Offline model ready" : model === "loading" ? "Loading offline model…" : model === "unavailable" ? "Offline keyword mode" : "Offline";

  return (
    <section className="asw" role="dialog" aria-modal="false" aria-labelledby="asw-title">
      <header className="asw-h">
        <span className="ai-ico" data-active="true" data-busy={busy || undefined} aria-hidden><IconSpark width={13} height={13} /></span>
        <div className="asw-t">
          <h2 id="asw-title">StruCal Assistant</h2>
          <span className="asw-sub mono"><i className={`asw-dot ${model}`} aria-hidden />{modelLabel}{signedIn ? " · online answers on" : ""}</span>
        </div>
        <span className="grow" />
        <Button size="sm" icon variant="ghost" onClick={onClose} aria-label="Close assistant"><IconClose width={14} height={14} /></Button>
      </header>

      <div className="asw-body" ref={list} aria-live="polite">
        {msgs.length === 0 && (
          <div className="asw-empty">
            <p>Commands and quick engineering values run offline on the calculation engine. General questions use the shared answer cache, then the online model.</p>
            <div className="asw-chips">{SUGGEST.map((s) => <button key={s} type="button" className="asw-chip" onClick={() => send(s)}>{s}</button>)}</div>
          </div>
        )}
        {msgs.map((m) => (
          <div key={m.id} className={`asw-msg ${m.role}${m.source === "notice" ? " notice" : ""}`}>
            <div className="asw-text">{m.text}</div>
            {m.proposal && Object.keys(m.proposal.proposals).length > 0 && (
              <div className="asw-prop">
                <table className="tbl"><thead><tr><th>Input</th><th className="r">Now</th><th className="r">Proposed</th></tr></thead><tbody>
                  {Object.entries(m.proposal.proposals).map(([k, v]) => <tr key={k}><td>{fieldOf(k)?.label}</td><td className="m r faint">{String(values[k])}</td><td className="m r"><b>{v}</b> {fieldOf(k)?.unit}</td></tr>)}
                </tbody></table>
                {m.proposal.missing.length > 0 && <p className="small asw-warn">Still needed: {m.proposal.missing.join("; ")}</p>}
                <div className="row"><Button size="sm" variant="primary" onClick={() => { onApply(m.proposal!.proposals); push({ role: "assistant", text: "Applied. The calculation has been re-run with the confirmed values.", source: "offline" }); }}>Apply to inputs</Button></div>
              </div>
            )}
            {m.role === "assistant" && m.source && SOURCE_LABEL[m.source] && <span className={`asw-src ${m.source}`}>{SOURCE_LABEL[m.source]}</span>}
          </div>
        ))}
        {busy && <div className="asw-msg assistant"><div className="row"><Spinner /><span className="muted small">Working…</span></div></div>}
      </div>

      {signedIn && res?.ok && (
        <div className="asw-calc">
          <span className="label">This calculation</span>
          <div className="asw-calc-row">
            {CALC_ACTIONS.map(([t, l]) => <button key={t} type="button" className="asw-act" disabled={busy} onClick={() => calcAction(t, l)}>{l}</button>)}
            <select className="select asw-step" value={step} onChange={(e) => setStep(Number(e.target.value))} aria-label="Step to explain">
              <option value={-1}>All steps</option>
              {res.trace.steps.map((s, i) => <option key={i} value={i}>{String(i + 1).padStart(2, "0")} · {s.title}</option>)}
            </select>
          </div>
        </div>
      )}
      {auth.status === "signed-out" && <div className="asw-signin"><span>Offline commands work without an account.</span><Link className="btn sm" href="/account">Sign in for online answers</Link></div>}

      <form className="asw-compose" onSubmit={(e) => { e.preventDefault(); void send(q); }}>
        <div className="asw-modes" role="tablist" aria-label="Input mode">
          <button type="button" role="tab" aria-selected={mode === "ask"} onClick={() => setMode("ask")}>Ask or command</button>
          <button type="button" role="tab" aria-selected={mode === "describe"} onClick={() => setMode("describe")}>Fill inputs from a description</button>
        </div>
        <div className="asw-input">
          <textarea ref={input} value={q} onChange={(e) => setQ(e.target.value)} rows={2} maxLength={2000} aria-label="Message"
            placeholder={mode === "ask" ? "Ask, or type a command: \"set width to 300\", \"area of 4H20\"" : "e.g. 300 wide, 500 deep beam, C30/37, 200 kNm and 120 kN"}
            onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); void send(q); } }} />
          <Button type="submit" variant="primary" size="sm" disabled={busy || !q.trim()}>Send</Button>
        </div>
        <p className="asw-fine">The assistant explains; the engine calculates. Verify against the ledger and the standard.</p>
      </form>
    </section>
  );
}
