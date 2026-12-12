import { useEffect, useState } from "react";
import { AlertTriangle, CheckCircle2, Download, FlaskConical, RefreshCw, Star, Trash2, XCircle } from "lucide-react";
import { api, errorText } from "../lib/api";
import { bytes } from "../lib/format";
import { useJob } from "../lib/useJob";
import type { ModelInfo, ProviderStatus, Recommendation, Settings } from "../lib/types";
import { Empty, Modal, Spinner, useToast } from "../components/ui";
import { ModelCompare, ModelRoles } from "../components/ModelCompare";

export default function Models({ settings, onChange }: { settings: Settings | null; onChange: (s: Settings) => void }) {
  const toast = useToast();
  const [providers, setProviders] = useState<ProviderStatus[] | null>(null);
  const [recs, setRecs] = useState<Recommendation[]>([]);
  const [pullJob, setPullJob] = useState<string | null>(null);
  const [pulling, setPulling] = useState("");
  const [custom, setCustom] = useState("");
  const [test, setTest] = useState<Record<string, any>>({});
  const [details, setDetails] = useState<ModelInfo | null>(null);
  const [confirm, setConfirm] = useState<string | null>(null);
  const pull = useJob(pullJob);

  const load = () => { setProviders(null); api.aiDetect().then(setProviders).catch((e) => toast(errorText(e), "err")); api.aiRecommend().then(setRecs).catch(() => {}); };
  useEffect(load, []);
  useEffect(() => {
    if (!pull.result) return;
    if (pull.result.status === "ok") { toast(`Downloaded ${pulling}`, "ok"); load(); }
    else if (pull.result.status !== "cancelled") toast(pull.result.message, "err");
    setPullJob(null); setPulling("");
  }, [pull.result]);

  const select = async (provider: string, model: string) => {
    try { onChange(await api.setActiveModel(provider, model)); toast(`Active model: ${model}`, "ok"); } catch (e) { toast(errorText(e), "err"); }
  };
  const runTest = async (provider: string, model: string) => {
    setTest((t) => ({ ...t, [model]: "running" }));
    try { const r = await api.aiTest(provider, model); setTest((t) => ({ ...t, [model]: r })); } catch (e) { setTest((t) => ({ ...t, [model]: { ok: false, note: errorText(e) } })); }
  };
  const startPull = async (name: string) => {
    const rec = recs.find((r) => r.model.name === name);
    if (rec && !rec.fits_disk) { toast(rec.warning, "err"); return; }
    try { setPulling(name); setPullJob(await api.aiPull(name)); } catch (e) { toast(errorText(e), "err"); setPulling(""); }
  };

  const ollama = providers?.find((p) => p.id === "ollama");
  const installed = new Set(ollama?.models.map((m) => m.name) ?? []);
  return (
    <div className="page">
      <div className="page-head">
        <div><h1>AI Models</h1><p>Models run locally on this computer. Nothing is sent to a cloud service.</p></div>
        <button className="btn ghost" onClick={load}><RefreshCw />Detect again</button>
      </div>

      {!providers && <Spinner />}
      {providers && (
        <div className="grid g3" style={{ marginBottom: 18 }}>
          {providers.map((p) => (
            <div key={p.id} className="panel">
              <div className="row"><span className={`dot ${p.reachable ? "ok" : "bad"}`} /><b>{p.name}</b><span className="grow" />{p.version && <span className="badge">{p.version}</span>}</div>
              <div className="mono small faint" style={{ marginTop: 6 }}>{p.url}</div>
              <div className="small muted" style={{ marginTop: 6 }}>{p.reachable ? `${p.models.length} model(s) available` : p.error}</div>
            </div>
          ))}
        </div>
      )}

      {providers?.map((p) => p.models.length > 0 && (
        <div key={p.id} className="panel flat" style={{ marginBottom: 18 }}>
          <div className="panel-row"><b>{p.name}: installed models</b></div>
          {p.models.map((m) => {
            const active = settings?.provider === p.id && settings?.model === m.name;
            const t = test[m.name];
            return (
              <div key={m.name} className="panel-row">
                <div className="grow">
                  <div className="row"><span style={{ fontWeight: 600 }}>{m.name}</span>{active && <span className="badge ok">active</span>}</div>
                  <div className="small faint">{[m.parameters, m.quantization, m.family, m.size ? bytes(m.size) : ""].filter(Boolean).join(" · ")}</div>
                  {t && t !== "running" && <div className="small" style={{ color: t.ok ? "var(--accent)" : "var(--warn)" }}>{t.ok ? <CheckCircle2 size={12} /> : <AlertTriangle size={12} />} {t.note} {t.ms ? `(${(t.ms / 1000).toFixed(1)} s)` : ""}</div>}
                </div>
                <button className="btn sm ghost" onClick={() => runTest(p.id, m.name)} disabled={t === "running"}>{t === "running" ? <Spinner /> : <FlaskConical />}Test</button>
                {p.id === "ollama" && <button className="btn sm ghost" onClick={() => api.aiShow(m.name).then(setDetails).catch((e) => toast(errorText(e), "err"))}>Details</button>}
                <button className="btn sm" disabled={active} onClick={() => select(p.id, m.name)}>Use</button>
                {p.id === "ollama" && <button className="icon-btn" title="Remove" onClick={() => setConfirm(m.name)}><Trash2 /></button>}
              </div>
            );
          })}
        </div>
      ))}
      {providers && settings && providers.some((p) => p.models.length > 0) && <ModelRoles settings={settings} providers={providers} onChange={onChange} />}
      {providers && providers.some((p) => p.models.length > 0) && <ModelCompare providers={providers} />}
      {providers && providers.every((p) => p.models.length === 0) && <div className="panel" style={{ marginBottom: 18 }}><Empty title="No local model installed yet">Download one below (Ollama), or load a model in LM Studio / llama.cpp and press “Detect again”.</Empty></div>}

      <div className="panel flat">
        <div className="panel-row"><b>Download a model (Ollama)</b><span className="grow" /><span className="small faint">Only open-licence (Apache-2.0) coding models are suggested</span></div>
        {pullJob && (
          <div className="panel-row">
            <Spinner /><div className="grow"><div>{pulling}: {pull.progress?.status ?? "starting"}</div>
              {pull.progress && pull.progress.total > 0 && <div className="meter"><div style={{ width: `${(pull.progress.completed / pull.progress.total) * 100}%` }} /></div>}
              {pull.progress && pull.progress.total > 0 && <div className="small faint">{bytes(pull.progress.completed)} / {bytes(pull.progress.total)}</div>}
            </div>
            <button className="btn sm danger" onClick={() => api.cancelJob(pullJob)}>Cancel</button>
          </div>
        )}
        {recs.map((r) => (
          <div key={r.model.name} className="panel-row" style={{ opacity: r.fits_ram ? 1 : 0.6 }}>
            <div className="grow">
              <div className="row"><b>{r.model.title}</b><span className="mono small faint">{r.model.name}</span>{r.recommended && <span className="badge ok"><Star size={11} />recommended for this computer</span>}<span className="badge">{r.model.license}</span></div>
              <div className="small muted">{r.model.note} · ~{r.model.size_gb} GB download · needs ~{r.model.min_ram_gb} GB RAM · quality: {r.model.quality}</div>
              {r.warning && <div className="small" style={{ color: r.fits_ram ? "var(--warn)" : "var(--danger)" }}>{r.fits_ram ? <AlertTriangle size={12} /> : <XCircle size={12} />} {r.warning}</div>}
            </div>
            {installed.has(r.model.name) ? <span className="badge ok">installed</span> :
              <button className="btn sm" disabled={!!pullJob || !ollama?.reachable || !r.fits_disk} onClick={() => startPull(r.model.name)}><Download />Download</button>}
          </div>
        ))}
        <div className="panel-row">
          <input className="input mono" placeholder="Any other Ollama model, e.g. qwen2.5-coder:7b-instruct-q8_0" value={custom} onChange={(e) => setCustom(e.target.value)} />
          <button className="btn sm" disabled={!custom || !!pullJob || !ollama?.reachable} onClick={() => startPull(custom.trim())}><Download />Download</button>
        </div>
      </div>
      <p className="small faint" style={{ marginTop: 12 }}>Tip: models with 14B+ parameters produce noticeably fewer build errors. Check a model's licence before using it — not every downloadable model is free software.</p>

      {details && (
        <Modal title={details.name} onClose={() => setDetails(null)}>
          <div className="col small">
            <div>Family: {details.family || "—"}</div><div>Parameters: {details.parameters || "—"}</div><div>Quantization: {details.quantization || "—"}</div>
            <div>Context length: {details.context_length ? details.context_length.toLocaleString() : "—"} tokens</div>
            <div>Capabilities: {details.capabilities.join(", ") || "—"}</div>
            {details.context_length > 0 && settings && details.context_length < settings.context_size && <div style={{ color: "var(--warn)" }}>The configured context size ({settings.context_size}) is larger than this model supports.</div>}
          </div>
        </Modal>
      )}
      {confirm && (
        <Modal title="Remove model?" onClose={() => setConfirm(null)} footer={<><button className="btn" onClick={() => setConfirm(null)}>Cancel</button><button className="btn danger" onClick={async () => {
          try { await api.aiDelete(confirm); toast(`Removed ${confirm}`, "ok"); load(); } catch (e) { toast(errorText(e), "err"); } setConfirm(null);
        }}><Trash2 />Remove</button></>}>
          <p><span className="mono">{confirm}</span> will be deleted from Ollama's model storage. You can download it again later.</p>
        </Modal>
      )}
    </div>
  );
}
