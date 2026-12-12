// "Models per step" and "Compare models": measured benchmark scores side by side with real build statistics.
import { useEffect, useState } from "react";
import { BarChart3, FlaskConical, Info, Save } from "lucide-react";
import { api, errorText } from "../lib/api";
import { bytes, duration, when } from "../lib/format";
import { useJob } from "../lib/useJob";
import type { BenchmarkResult, ModelStat, ProviderStatus, Settings } from "../lib/types";
import { Activity } from "./Pipeline";
import { Modal, useToast } from "./ui";

function Score({ v }: { v: number | null | undefined }) {
  if (v === null || v === undefined) return <span className="faint">—</span>;
  return <span className={`score ${v >= 75 ? "hi" : v >= 45 ? "mid" : "lo"}`}>{Math.round(v)}</span>;
}

export function ModelRoles({ settings, providers, onChange }: { settings: Settings; providers: ProviderStatus[]; onChange: (s: Settings) => void }) {
  const toast = useToast();
  const [s, setS] = useState(settings);
  useEffect(() => setS(settings), [settings]);
  const models = providers.find((p) => p.id === settings.provider)?.models.map((m) => m.name) ?? [];
  const pick = (key: "model_analysis" | "model_code" | "model_fix", label: string, hint: string) => (
    <div className="field">
      <label>{label}</label>
      <select className="select" value={s[key]} onChange={(e) => setS({ ...s, [key]: e.target.value })}>
        <option value="">Same as the main model ({settings.model || "none"})</option>
        {models.map((m) => <option key={m} value={m}>{m}</option>)}
      </select>
      <span className="hint">{hint}</span>
    </div>
  );
  return (
    <div className="panel" style={{ marginBottom: 18 }}>
      <h3>Use different models for different steps (optional)</h3>
      <p className="small muted" style={{ marginTop: -6 }}>For example a fast model for planning and a stronger coding model for writing and repairing the app.</p>
      <div className="grid g3">
        {pick("model_analysis", "Understanding & planning", "Reads your description and plans screens and data.")}
        {pick("model_code", "Writing the screens", "Writes the Kotlin / Jetpack Compose code.")}
        {pick("model_fix", "Repairing mistakes", "Fixes build errors; a strong coding model helps most here.")}
      </div>
      <div className="row" style={{ marginTop: 10 }}>
        <button className="btn sm" onClick={async () => { try { onChange(await api.saveSettings(s)); toast("Saved", "ok"); } catch (e) { toast(errorText(e), "err"); } }}><Save />Save</button>
      </div>
    </div>
  );
}

export function ModelCompare({ providers }: { providers: ProviderStatus[] }) {
  const toast = useToast();
  const [data, setData] = useState<{ real_builds: ModelStat[]; benchmarks: { model: string; created: string; result: BenchmarkResult }[] } | null>(null);
  const [job, setJob] = useState<string | null>(null);
  const [model, setModel] = useState("");
  const [withBuild, setWithBuild] = useState(false);
  const [detail, setDetail] = useState<BenchmarkResult | null>(null);
  const [help, setHelp] = useState(false);
  const st = useJob(job);
  const all = providers.flatMap((p) => p.models.map((m) => m.name));
  const load = () => api.modelStats().then(setData).catch(() => {});
  useEffect(() => { load(); }, []);
  useEffect(() => { if (!model && all[0]) setModel(all[0]); }, [all.join()]);
  useEffect(() => {
    if (!st.result) return;
    if (st.result.status === "ok") { toast(`Test of ${model} finished`, "ok"); setDetail(st.result.data); }
    else if (st.result.status !== "cancelled") toast(st.result.message, "err");
    setJob(null); load();
  }, [st.result]);

  const names = Array.from(new Set([...(data?.benchmarks.map((b) => b.model) ?? []), ...(data?.real_builds.map((r) => r.model) ?? [])]));
  return (
    <div className="panel flat" style={{ marginBottom: 18 }}>
      <div className="panel-row"><BarChart3 size={16} /><b>Compare models</b><button className="icon-btn" onClick={() => setHelp(true)} title="How is this measured?"><Info /></button><span className="grow" />
        <select className="select" style={{ width: 240 }} value={model} onChange={(e) => setModel(e.target.value)}>{all.map((m) => <option key={m}>{m}</option>)}</select>
        <label className="check small" title="Also builds a real app with Gradle (takes several minutes)"><input type="checkbox" checked={withBuild} onChange={(e) => setWithBuild(e.target.checked)} />include a real app build</label>
        <button className="btn sm" disabled={!model || !!job} onClick={async () => { try { setJob(await api.benchmarkStart(model, withBuild)); } catch (e) { toast(errorText(e), "err"); } }}><FlaskConical />Test this model</button>
        {job && <button className="btn sm danger" onClick={() => api.cancelJob(job)}>Stop</button>}
      </div>
      {job && <div className="panel-row"><div className="grow"><Activity job={st} /></div></div>}
      {names.length === 0 && !job && <div className="panel-row small muted">No measurements yet. Press “Test this model” to measure a model on real app-building tasks (a few minutes), or just build apps — every build is counted below.</div>}
      {names.length > 0 && (
        <table className="t">
          <thead><tr>
            <th>Model</th><th title="Planning the app as structured data">Planning</th><th title="Writing a Jetpack Compose screen">Compose</th><th title="Fixing Kotlin type errors">Kotlin</th>
            <th title="Repairing four different compiler errors without removing features">Problem solving</th><th title="Static problems, needed fixes, placeholders">Code quality</th>
            <th>Speed</th><th>Memory</th><th title="Benchmark: real Gradle build of two AI-written screens">Test build</th><th title="Your own apps built with this model">Your builds</th><th>Overall</th><th />
          </tr></thead>
          <tbody>{names.map((n) => {
            const b = data?.benchmarks.find((x) => x.model === n)?.result;
            const r = data?.real_builds.find((x) => x.model === n);
            return (
              <tr key={n}>
                <td><b>{n}</b>{b && <div className="small faint">tested {when(data?.benchmarks.find((x) => x.model === n)?.created)}</div>}</td>
                <td><Score v={b?.planning} /></td><td><Score v={b?.compose} /></td><td><Score v={b?.kotlin} /></td><td><Score v={b?.problem_solving} /></td><td><Score v={b?.code_quality} /></td>
                <td className="small">{b ? `${b.tokens_per_second.toFixed(1)} tok/s${b.tokens_exact ? "" : " ≈"}` : "—"}</td>
                <td className="small">{b && b.memory_bytes ? `${bytes(b.memory_bytes)}${b.memory_gpu_bytes ? ` (${Math.round((b.memory_gpu_bytes / b.memory_bytes) * 100)}% GPU)` : ""}` : "—"}</td>
                <td className="small">{b?.android_build === undefined || b?.android_build === null ? "—" : b.android_build ? <span className="badge ok">passed</span> : <span className="badge bad">failed</span>}</td>
                <td className="small">{r ? <>{Math.round(r.success_rate * 100)}% of {r.builds}<div className="faint">{Math.round(r.ai_screen_rate * 100)}% screens kept · {duration(r.avg_duration_ms)}</div></> : "—"}</td>
                <td><Score v={b?.overall} /></td>
                <td>{b && <button className="btn sm ghost" onClick={() => setDetail(b)}>Details</button>}</td>
              </tr>
            );
          })}</tbody>
        </table>
      )}
      {detail && (
        <Modal title={`Test results: ${detail.model}`} onClose={() => setDetail(null)}>
          {detail.tasks.map((t, i) => (
            <div key={i} style={{ marginBottom: 10 }}>
              <div className="row"><b className="grow">{t.name}</b><Score v={t.score} /><span className="small faint">{t.seconds.toFixed(0)} s</span></div>
              {t.details.map((d, j) => <div key={j} className="small muted">• {d}</div>)}
            </div>
          ))}
          {detail.android_build !== null && detail.android_build !== undefined && <div className="small">Real app build: {detail.android_build ? "passed" : "failed"} after {detail.android_build_attempts} attempt(s).</div>}
        </Modal>
      )}
      {help && (
        <Modal title="How models are compared" onClose={() => setHelp(false)}>
          <div className="small col">
            <div><b>Planning</b> — the model plans a habit-tracker app as structured data; points for valid output at the first try, a usable structure and few corrections.</div>
            <div><b>Compose</b> — the model extends a real screen (open-task counter + sorting); the result must pass the code checker, keep every feature and contain the requested changes.</div>
            <div><b>Kotlin</b> — repairing two type errors, given the compiler messages.</div>
            <div><b>Problem solving</b> — repairing a screen with four different errors without removing features.</div>
            <div><b>Code quality</b> — deductions for problems, needed automatic fixes and placeholders in those answers.</div>
            <div><b>Speed</b> — output tokens per second (exact for Ollama; ≈ estimated for other servers). <b>Memory</b> — size of the loaded model reported by Ollama.</div>
            <div><b>Test build</b> — optional: two AI-written screens built into a real app with Gradle and checked.</div>
            <div><b>Your builds</b> — real results of the apps you built with this model: success rate, share of AI-written screens that were kept, average time.</div>
            <div className="muted">Scores compare models on these tasks only; your own builds are the best guide.</div>
          </div>
        </Modal>
      )}
    </div>
  );
}
