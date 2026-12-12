import { useEffect, useState } from "react";
import { AlertTriangle, CheckCircle2, Cpu, HardDrive, MemoryStick, PlusCircle, RefreshCw, Smartphone, XCircle } from "lucide-react";
import { api, errorText } from "../lib/api";
import { bytes, duration, when } from "../lib/format";
import type { Nav } from "../App";
import { AppIcon, Empty, Meter, Spinner, StatusBadge } from "../components/ui";

export default function Dashboard({ nav }: { nav: Nav }) {
  const [d, setD] = useState<any>(null);
  const [err, setErr] = useState("");
  const load = () => { setErr(""); api.dashboard().then(setD).catch((e) => setErr(errorText(e))); };
  useEffect(load, []);

  if (err) return <div className="page"><div className="panel">Could not load the dashboard: {err}</div></div>;
  if (!d) return <div className="page"><Spinner /></div>;
  const sys = d.system;
  const ollama = d.providers.find((p: any) => p.id === "ollama");
  const allModels = d.providers.flatMap((p: any) => p.models.map((m: any) => ({ ...m, provider: p.name })));
  const sdkOk = d.toolchain.filter((t: any) => !t.name.includes("optional")).every((t: any) => t.ok);
  const apks = d.builds.filter((b: any) => b.status === "SUCCESS" && b.apk_path);

  return (
    <div className="page">
      <div className="page-head">
        <div><h1>Dashboard</h1><p>Describe an Android app — get a real, installable APK, built with AI on this computer.</p></div>
        <button className="btn ghost" onClick={load}><RefreshCw />Refresh</button>
      </div>

      <div className="hero">
        <div className="grow">
          <h2>New Android app</h2>
          <p>Kotlin · Jetpack Compose · Material 3 — from your description to a verified APK.</p>
        </div>
        <button className="btn primary lg" onClick={() => nav({ name: "create" })}><PlusCircle />New Android App</button>
      </div>

      {(!d.active.model || !sdkOk) && (
        <div className="panel" style={{ borderColor: "var(--warn)", marginBottom: 14 }}>
          <div className="row"><AlertTriangle color="var(--warn)" size={18} /><b>Setup is not complete</b></div>
          <ul className="small muted" style={{ marginBottom: 0 }}>
            {!d.active.model && <li>No AI model selected. <a href="#" onClick={(e) => { e.preventDefault(); nav({ name: "models" }); }}>Choose or download a local model</a>.</li>}
            {d.toolchain.filter((t: any) => !t.ok && !t.name.includes("optional")).map((t: any) => <li key={t.name}>{t.name}: {t.detail} — <span className="mono">{t.fix}</span></li>)}
          </ul>
        </div>
      )}

      <div className="grid g4" style={{ marginBottom: 14 }}>
        <div className="panel stat"><div className="l">Generated apps</div><div className="v">{d.stats.projects}</div></div>
        <div className="panel stat"><div className="l">Successful builds</div><div className="v">{d.stats.successful_builds}<span className="faint small"> / {d.stats.builds}</span></div></div>
        <div className="panel stat"><div className="l">APKs produced</div><div className="v">{d.stats.apks}</div></div>
        <div className="panel stat"><div className="l">Average build time</div><div className="v">{duration(d.stats.avg_build_ms)}</div></div>
      </div>

      <div className="grid g3" style={{ marginBottom: 14 }}>
        <div className="panel">
          <h3><Cpu size={16} />AI</h3>
          <div className="row small" style={{ marginBottom: 6 }}><span className={`dot ${ollama?.reachable ? "ok" : "bad"}`} />Ollama {ollama?.reachable ? `${ollama.version} running` : "not reachable"}</div>
          {d.providers.filter((p: any) => p.id !== "ollama").map((p: any) => <div key={p.id} className="row small" style={{ marginBottom: 6 }}><span className={`dot ${p.reachable ? "ok" : ""}`} />{p.name} {p.reachable ? "running" : "not running"}</div>)}
          <div className="sep" />
          <div className="small muted">Active model</div>
          <div style={{ fontWeight: 600 }}>{d.active.model || "—"} <span className="faint small">{d.active.provider}</span></div>
          <div className="small muted" style={{ marginTop: 8 }}>{allModels.length} installed model{allModels.length === 1 ? "" : "s"}</div>
        </div>
        <div className="panel">
          <h3><Smartphone size={16} />Android toolchain</h3>
          {d.toolchain.map((t: any) => (
            <div key={t.name} className="row small" style={{ marginBottom: 5 }}>
              {t.ok ? <CheckCircle2 size={14} color="var(--accent)" /> : t.name.includes("optional") ? <XCircle size={14} color="var(--faint)" /> : <XCircle size={14} color="var(--danger)" />}
              <span className="truncate" title={t.detail}>{t.name}</span>
            </div>
          ))}
          {!d.sdk_licenses && <div className="small" style={{ color: "var(--warn)", marginTop: 6 }}>Android SDK licences not accepted yet</div>}
        </div>
        <div className="panel">
          <h3><MemoryStick size={16} />System</h3>
          <div className="small muted">{sys.os} · {sys.arch}</div>
          <div className="small muted truncate">{sys.cpu} · {sys.cpus} threads · {sys.cpu_usage.toFixed(0)}% busy</div>
          <div className="sep" />
          <div className="row small"><MemoryStick size={14} />RAM <span className="grow" />{bytes(sys.ram_total - sys.ram_available)} / {bytes(sys.ram_total)}</div>
          <Meter value={sys.ram_total - sys.ram_available} max={sys.ram_total} />
          <div className="row small" style={{ marginTop: 10 }}><HardDrive size={14} />Disk ({sys.disk_path}) <span className="grow" />{bytes(sys.disk_free)} free</div>
          <Meter value={sys.disk_total - sys.disk_free} max={sys.disk_total} />
        </div>
      </div>

      <div className="grid g2">
        <div className="panel flat">
          <div className="panel-row"><b>Recent applications</b><span className="grow" /><button className="btn sm ghost" onClick={() => nav({ name: "apps" })}>All</button></div>
          {d.projects.length === 0 && <Empty title="No apps yet">Create your first Android app from a description or a template.</Empty>}
          {d.projects.map((p: any) => (
            <div key={p.id} className="panel-row click" onClick={() => nav({ name: "app", id: p.id })}>
              <AppIcon name={p.name} color={p.icon_color} />
              <div className="grow"><div className="truncate" style={{ fontWeight: 550 }}>{p.name}</div><div className="small faint mono truncate">{p.package}</div></div>
              <StatusBadge status={p.status} /><span className="small faint">{when(p.updated)}</span>
            </div>
          ))}
        </div>
        <div className="panel flat">
          <div className="panel-row"><b>Recent builds</b><span className="grow" /><button className="btn sm ghost" onClick={() => nav({ name: "history" })}>All</button></div>
          {d.builds.length === 0 && <Empty title="No builds yet" />}
          {d.builds.map((b: any) => (
            <div key={b.id} className="panel-row click" onClick={() => nav({ name: "app", id: b.project_id, tab: "builds" })}>
              <div className="grow"><div className="truncate">{b.project_name}</div><div className="small faint">{b.build_type} · {duration(b.duration_ms)} · {b.attempts} attempt(s)</div></div>
              {b.apk_size > 0 && <span className="small muted">{bytes(b.apk_size)}</span>}
              <StatusBadge status={b.status} /><span className="small faint">{when(b.started)}</span>
            </div>
          ))}
          {apks.length > 0 && <div className="panel-row small muted">{apks.length} of the last {d.builds.length} builds produced an APK.</div>}
        </div>
      </div>
      <div className="small faint" style={{ marginTop: 18 }}>Local Android Studio {d.version} · free software (GPL-3.0-or-later)</div>
    </div>
  );
}
