import { useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { AlertTriangle, CheckCircle2, CircleDashed, Download, FileArchive, FolderOpen, Hammer, MapPin, MessageSquare, Play, Smartphone, XCircle } from "lucide-react";
import { api, errorText } from "../lib/api";
import { bytes, duration, androidName } from "../lib/format";
import type { BuildReport, Check, Device } from "../lib/types";
import { AppIcon, Modal, Spinner, StatusBadge, useToast } from "./ui";
import { Console } from "./Pipeline";

function CheckRow({ c }: { c: Check }) {
  const icon = c.status === "passed" ? <CheckCircle2 size={16} color="var(--accent)" /> : c.status === "failed" ? <XCircle size={16} color="var(--danger)" /> : <CircleDashed size={16} color="var(--faint)" />;
  return (
    <div className="row" style={{ alignItems: "flex-start", padding: "6px 0" }}>
      <div style={{ marginTop: 2 }}>{icon}</div>
      <div className="grow"><div>{c.name}</div>{c.detail && <div className="small muted" style={{ whiteSpace: "pre-wrap" }}>{c.detail}</div>}</div>
      <span className={`badge ${c.status === "passed" ? "ok" : c.status === "failed" ? "bad" : ""}`}>{c.status}</span>
    </div>
  );
}

export function ApkResult({ report, color, onRebuild, onEdit }: { report: BuildReport; color?: string; onRebuild: () => void; onEdit: () => void }) {
  const toast = useToast();
  const d = report.delivery;
  const v = report.validation;
  const [devices, setDevices] = useState<Device[] | null>(null);
  const [busy, setBusy] = useState("");
  const [launch, setLaunch] = useState<any>(null);
  const [log, setLog] = useState<string | null>(null);

  const download = async (src: string, name: string, ext: string) => {
    try {
      const dst = await save({ defaultPath: name, filters: [{ name: ext.toUpperCase(), extensions: [ext] }] });
      if (!dst) return;
      const out = await api.exportFile(src, dst);
      toast(`Saved to ${out}`, "ok");
    } catch (e) { toast(errorText(e), "err"); }
  };
  const openDevices = async () => {
    setDevices([]);
    try { setDevices(await api.devices()); } catch (e) { toast(errorText(e), "err"); setDevices(null); }
  };
  const install = async (serial: string, test: boolean) => {
    if (!d) return;
    setBusy(serial);
    try {
      if (test) { setLaunch(await api.launchTest(serial, d.apk_path, d.package)); }
      else { toast(await api.installApk(serial, d.apk_path), "ok"); }
    } catch (e) { toast(errorText(e), "err"); }
    setBusy("");
  };
  const showLog = async () => {
    if (!report.log_path) return;
    try { setLog(await api.readText(report.log_path)); } catch (e) { toast(errorText(e), "err"); }
  };

  if (report.status !== "SUCCESS" || !d) {
    return (
      <div className="col" style={{ gap: 14 }}>
        <div className="panel" style={{ borderColor: "var(--danger)" }}>
          <h2><XCircle color="var(--danger)" size={18} /> Build failed — no APK was produced</h2>
          <div style={{ whiteSpace: "pre-wrap" }} className="muted">{report.message}</div>
          {report.errors.length > 0 && (
            <div style={{ marginTop: 12 }}>
              <div className="label" style={{ marginBottom: 6 }}>Compiler errors ({report.errors.length})</div>
              <div className="console" style={{ maxHeight: 240 }}>
                {report.errors.slice(0, 60).map((e, i) => <div key={i} className="err">{e.file ? `${e.file}:${e.line ?? "?"}  ` : ""}{e.message}</div>)}
              </div>
            </div>
          )}
          {report.notes.length > 0 && <ul className="small muted">{report.notes.map((n, i) => <li key={i}>{n}</li>)}</ul>}
          {v && <div style={{ marginTop: 12 }}><div className="label">APK validation</div>{v.checks.map((c, i) => <CheckRow key={i} c={c} />)}</div>}
          <div className="row wrap" style={{ marginTop: 12 }}>
            <button className="btn primary" onClick={onRebuild}><Hammer />Try again</button>
            <button className="btn" onClick={onEdit}><MessageSquare />Fix with AI / open editor</button>
            {report.log_path && <button className="btn" onClick={showLog}>View full build log</button>}
            {report.log_path && <button className="btn ghost" onClick={() => api.reveal(report.log_path!).catch((e) => toast(errorText(e), "err"))}><FolderOpen />Show log file</button>}
          </div>
        </div>
        {log !== null && <Modal wide title="Build log" onClose={() => setLog(null)}><Console lines={log.split("\n")} height="65vh" follow={false} /></Modal>}
      </div>
    );
  }

  const debug = v?.info.debug_signed;
  return (
    <div className="col" style={{ gap: 14 }}>
      <div className="hero" style={{ alignItems: "flex-start" }}>
        <AppIcon name={d.app_name} color={color || "#3a3d46"} large />
        <div className="grow">
          <div className="row wrap" style={{ gap: 8, marginBottom: 6 }}>
            <StatusBadge status="SUCCESS" />
            <StatusBadge status={d.validation_status} />
            <span className="badge">{d.build_type === "debug" ? "Debug APK" : d.build_type === "bundle" ? "App Bundle (AAB)" : "Release APK"}</span>
          </div>
          <h2 style={{ fontSize: 22 }}>{d.app_name}</h2>
          <p className="mono">{d.package}</p>
          <div className="row wrap small muted" style={{ marginTop: 8, gap: 16 }}>
            <span>{d.apk_file}</span><span>{bytes(d.apk_size)}</span><span>{androidName(d.min_sdk)}+</span>
            <span>Built {new Date(d.build_date).toLocaleString()}</span><span>{duration(d.duration_ms)}</span>
            <span>{report.attempts} build attempt{report.attempts === 1 ? "" : "s"}</span>
          </div>
        </div>
        <button className="btn primary lg" onClick={() => download(d.apk_path, d.apk_file, d.apk_file.endsWith(".aab") ? "aab" : "apk")}><Download />Download {d.apk_file.endsWith(".aab") ? "AAB" : "APK"}</button>
      </div>

      {debug && <div className="panel row" style={{ borderColor: "var(--warn)" }}><AlertTriangle color="var(--warn)" size={18} /><div className="grow small">This is a <b>debug build</b> signed with a debug key — ideal for testing on your own devices, <b>not</b> a production release for Google Play. Create a signed release in the project's Build tab.</div></div>}

      <div className="row wrap">
        <button className="btn" onClick={() => api.reveal(d.apk_path).catch((e) => toast(errorText(e), "err"))}><MapPin />Show APK location</button>
        <button className="btn" onClick={() => api.reveal(d.output_dir).catch((e) => toast(errorText(e), "err"))}><FolderOpen />Open build folder</button>
        <button className="btn" onClick={openDevices}><Smartphone />Install on connected device</button>
        {d.source_zip && <button className="btn" onClick={() => download(d.source_zip!, `${d.app_name.replace(/\W+/g, "")}-source.zip`, "zip")}><FileArchive />Download source project</button>}
        <button className="btn" onClick={onRebuild}><Hammer />Rebuild application</button>
        <button className="btn" onClick={onEdit}><MessageSquare />Continue editing with AI</button>
        {report.log_path && <button className="btn ghost" onClick={showLog}>Build log</button>}
      </div>
      <div className="mono small faint">{d.apk_path}</div>

      <div className="grid g2">
        <div className="panel">
          <h3>APK validation</h3>
          {v?.checks.map((c, i) => <CheckRow key={i} c={c} />)}
        </div>
        <div className="panel">
          <h3>Tests</h3>
          <CheckRow c={{ name: "Gradle compilation", status: "passed", detail: "BUILD SUCCESSFUL" }} />
          {report.tests.map((c, i) => <CheckRow key={i} c={c} />)}
          <div className="sep" />
          <h3>Install</h3>
          <ol className="small muted" style={{ paddingLeft: 18, margin: 0 }}>{d.install_instructions.map((s, i) => <li key={i} style={{ marginBottom: 4 }}>{s}</li>)}</ol>
        </div>
      </div>

      <div className="grid g2">
        <div className="panel">
          <h3>Features</h3>
          {report.features.length === 0 && <div className="muted small">No feature list in the specification.</div>}
          {report.features.map((f, i) => (
            <div key={i} className="row" style={{ alignItems: "flex-start", padding: "5px 0" }}>
              <span className={`badge ${f.status === "implemented" ? "ok" : f.status === "incomplete" ? "warn" : "bad"}`}>{f.status}</span>
              <div className="grow"><div>{f.name}</div>{f.detail.length > 0 && <div className="small muted">{f.detail.join(" · ")}</div>}</div>
            </div>
          ))}
        </div>
        <div className="panel">
          <h3>Screens</h3>
          {report.screens.map((s) => (
            <div key={s.id} className="row" style={{ padding: "5px 0", alignItems: "flex-start" }}>
              <span className={`badge ${s.source === "ai" ? "info" : s.source === "baseline-fallback" ? "warn" : ""}`}>{s.source === "ai" ? "AI" : s.source === "baseline-fallback" ? "standard (fallback)" : s.source}</span>
              <div className="grow"><div>{s.title}</div>{s.notes.length > 0 && <details className="small"><summary>{s.notes.length} note(s)</summary>{s.notes.map((n, i) => <div key={i} className="muted">{n}</div>)}</details>}</div>
              {!s.complete && <span className="badge warn">incomplete</span>}
            </div>
          ))}
          {report.notes.length > 0 && <><div className="sep" />{report.notes.map((n, i) => <div key={i} className="small muted">• {n}</div>)}</>}
        </div>
      </div>

      {devices !== null && (
        <Modal title="Connected devices" onClose={() => { setDevices(null); setLaunch(null); }}>
          {devices.length === 0 ? (
            <div className="muted">No device found. Connect a phone with USB debugging enabled, or start an emulator (Settings › Android). <button className="btn sm" onClick={openDevices}>Refresh</button></div>
          ) : devices.map((dv) => (
            <div key={dv.serial} className="row" style={{ padding: "8px 0" }}>
              <Smartphone size={18} />
              <div className="grow"><div>{dv.model || dv.serial}</div><div className="small muted">{dv.serial} · {dv.state}{dv.emulator ? " · emulator" : ""}</div></div>
              <button className="btn sm" disabled={!!busy || dv.state !== "device"} onClick={() => install(dv.serial, false)}>{busy === dv.serial ? <Spinner /> : <Download />}Install</button>
              <button className="btn sm" disabled={!!busy || dv.state !== "device"} onClick={() => install(dv.serial, true)}><Play />Install &amp; launch test</button>
            </div>
          ))}
          {launch && (
            <div className="panel" style={{ marginTop: 12 }}>
              <div style={{ fontWeight: 600 }}>{launch.summary}</div>
              <div className="small muted">Installed: {String(launch.installed)} · Launched: {String(launch.launched)} · Running after 5 s: {String(launch.running_after_5s)}</div>
              {launch.crash_log && <div className="console" style={{ maxHeight: 200, marginTop: 8 }}>{launch.crash_log}</div>}
            </div>
          )}
        </Modal>
      )}
      {log !== null && <Modal wide title="Build log" onClose={() => setLog(null)}><Console lines={log.split("\n")} height="65vh" follow={false} /></Modal>}
    </div>
  );
}
