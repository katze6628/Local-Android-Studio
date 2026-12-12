import { useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { AlertTriangle, CheckCircle2, Circle, CircleDashed, Download, FileArchive, FolderOpen, Hammer, MapPin, MessageSquare, Play, Shield, ShieldCheck, Smartphone, Wrench, XCircle } from "lucide-react";
import { api, errorText } from "../lib/api";
import { bytes, duration, androidName } from "../lib/format";
import type { BuildReport, Check, Device } from "../lib/types";
import { AppIcon, Modal, Spinner, useToast } from "./ui";
import { Console } from "./Pipeline";

const LEVELS = ["compiled", "verified", "unit-tested", "launched"];

function CheckRow({ c }: { c: { name: string; status: string; detail: string } }) {
  const icon = c.status === "passed" ? <CheckCircle2 size={16} color="var(--accent)" /> : c.status === "failed" ? <XCircle size={16} color="var(--danger)" />
    : c.status === "warning" ? <AlertTriangle size={16} color="var(--warn)" /> : <CircleDashed size={16} color="var(--faint)" />;
  const label = c.status === "passed" ? "passed" : c.status === "failed" ? "failed" : c.status === "warning" ? "check" : "not done";
  return (
    <div className="row" style={{ alignItems: "flex-start", padding: "6px 0" }}>
      <div style={{ marginTop: 2 }}>{icon}</div>
      <div className="grow"><div>{c.name}</div>{c.detail && <div className="small muted" style={{ whiteSpace: "pre-wrap" }}>{c.detail}</div>}</div>
      <span className={`badge ${c.status === "passed" ? "ok" : c.status === "failed" ? "bad" : c.status === "warning" ? "warn" : ""}`}>{label}</span>
    </div>
  );
}

function Quality({ report }: { report: BuildReport }) {
  const q = report.quality;
  const idx = LEVELS.indexOf(q.level);
  return (
    <div className="panel quality">
      <ShieldCheck size={22} color={idx >= 1 ? "var(--accent)" : "var(--warn)"} />
      <div className="grow">
        <div style={{ fontWeight: 600 }}>{q.title}</div>
        <div className="small muted">{q.explanation}</div>
        <div className="lvl" title="Compiled → valid app file → automatic tests → started on a device">
          {LEVELS.map((l, i) => <span key={l} className={i <= idx ? "on" : ""} />)}
        </div>
        <div className="small faint" style={{ marginTop: 4 }}>Compiled · Valid app file · Automatic tests · Started on a device</div>
      </div>
    </div>
  );
}

function Repairs({ report }: { report: BuildReport }) {
  if (report.repairs.length === 0) return null;
  return (
    <div className="panel">
      <h3><Wrench size={16} />What I repaired automatically</h3>
      {report.repairs.map((r, i) => <div key={i} className="small" style={{ padding: "3px 0" }}>• {r.charAt(0).toUpperCase() + r.slice(1)}</div>)}
      <details style={{ marginTop: 8 }}>
        <summary className="small">Repair log (technical)</summary>
        <table className="t small" style={{ marginTop: 8 }}>
          <thead><tr><th>Round</th><th>File</th><th>Diagnosis</th><th>Result</th><th>Detail</th></tr></thead>
          <tbody>{report.repair_log.map((e, i) => (
            <tr key={i}><td>{e.attempt || "pre-build"}</td><td className="mono">{e.file.split("/").pop()}</td><td>{e.causes.join(", ")}</td><td>{e.action}</td><td className="muted">{e.detail}</td></tr>
          ))}</tbody>
        </table>
      </details>
    </div>
  );
}

function ChecksPanel({ report }: { report: BuildReport }) {
  const v = report.validation;
  return (
    <div className="panel">
      <h3>Checks</h3>
      <CheckRow c={{ name: "The app was built", status: report.status === "SUCCESS" || v ? "passed" : "failed", detail: "" }} />
      {report.project_checks.map((c, i) => <CheckRow key={`p${i}`} c={c} />)}
      {report.risks.length > 0 && (
        <div className="small" style={{ margin: "4px 0 8px 26px" }}>
          {report.risks.slice(0, 6).map((r, i) => <div key={i} className="muted">• {r.plain}</div>)}
          <div className="faint">Found by reading the code — not by running the app.</div>
        </div>
      )}
      {v && <details><summary className="small">App file checks ({v.checks.filter((c) => c.status === "passed").length} passed)</summary>{v.checks.map((c, i) => <CheckRow key={`v${i}`} c={c} />)}</details>}
      {report.tests.map((c, i) => <CheckRow key={`t${i}`} c={c} />)}
    </div>
  );
}

function SecurityScorePanel({ report }: { report: BuildReport }) {
  const s = report.security;
  if (!s || s.items.length === 0) return null;
  const color = s.grade === "A" ? "var(--accent)" : s.grade === "B" ? "var(--accent)" : s.grade === "C" ? "var(--warn)" : "var(--danger)";
  return (
    <div className="panel">
      <h3><Shield size={16} /> Privacy &amp; security</h3>
      <div className="row" style={{ alignItems: "center", gap: 14, marginBottom: 10 }}>
        <div style={{ width: 56, height: 56, borderRadius: "50%", display: "flex", alignItems: "center", justifyContent: "center", fontSize: 24, fontWeight: 700, color: "#fff", background: color, flex: "none" }}>{s.grade}</div>
        <div className="grow">
          <div style={{ fontWeight: 650 }}>{s.score} / 100</div>
          <div className="small muted">{s.summary} Only protections that are actually in the app count.</div>
        </div>
      </div>
      <div className="col" style={{ gap: 4 }}>
        {s.items.map((it, i) => (
          <div key={i} className="row" style={{ alignItems: "flex-start", gap: 8, opacity: it.state === "off" ? 0.5 : 1 }}>
            {it.state === "on" ? <CheckCircle2 size={15} color="var(--accent)" style={{ flex: "none", marginTop: 2 }} />
              : it.state === "unverified" ? <AlertTriangle size={15} color="var(--danger)" style={{ flex: "none", marginTop: 2 }} />
              : <Circle size={15} color="var(--faint)" style={{ flex: "none", marginTop: 2 }} />}
            <div className="grow"><span style={{ fontSize: 13 }}>{it.label}</span><div className="small muted">{it.detail}</div></div>
          </div>
        ))}
      </div>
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
  const [shot, setShot] = useState<string | null>(null);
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
      if (test) {
        const r = await api.launchTest(serial, d.apk_path, d.package);
        setLaunch(r);
        if (r.launched) { try { setShot((await api.deviceScreenshot(report.project_id, serial, false)).data_url); } catch { /* screenshot is optional */ } }
      } else { toast(await api.installApk(serial, d.apk_path), "ok"); }
    } catch (e) { toast(errorText(e), "err"); }
    setBusy("");
  };
  const showLog = async () => {
    if (!report.log_path) return;
    try { setLog(await api.readText(report.log_path)); } catch (e) { toast(errorText(e), "err"); }
  };
  const logModal = log !== null && <Modal wide title="Build log (technical)" onClose={() => setLog(null)}><Console lines={log.split("\n")} height="65vh" follow={false} /></Modal>;

  if (report.status !== "SUCCESS" || !d) {
    const p = report.plain;
    return (
      <div className="col" style={{ gap: 14 }}>
        <div className="plain-box" style={{ borderColor: "var(--danger)" }}>
          <h2><XCircle color="var(--danger)" size={18} style={{ verticalAlign: -3 }} /> {p?.title ?? "The app could not be built"}</h2>
          <p className="muted">{p?.explanation ?? report.message}</p>
          {p && p.what_you_can_do.length > 0 && (
            <>
              <div style={{ fontWeight: 600, marginBottom: 4 }}>What you can do</div>
              <ul style={{ margin: "0 0 12px", paddingLeft: 20 }}>{p.what_you_can_do.map((x, i) => <li key={i}>{x}</li>)}</ul>
            </>
          )}
          <div className="row wrap">
            <button className="btn primary" onClick={onRebuild}><Hammer />Try again</button>
            <button className="btn" onClick={onEdit}><MessageSquare />Ask the assistant to change it</button>
          </div>
          <p className="small faint" style={{ marginTop: 12 }}>Your app plan and everything built so far are saved. Nothing is lost.</p>
        </div>
        <Repairs report={report} />
        <details className="panel">
          <summary>Technical details (for developers)</summary>
          <div className="col" style={{ marginTop: 10 }}>
            <div className="small muted" style={{ whiteSpace: "pre-wrap" }}>{report.message}</div>
            {report.errors.length > 0 && (
              <div className="console" style={{ maxHeight: 240 }}>
                {report.errors.slice(0, 60).map((e, i) => <div key={i} className="err">{e.file ? `${e.file}:${e.line ?? "?"}  ` : ""}{e.message}</div>)}
              </div>
            )}
            {report.notes.length > 0 && <ul className="small muted">{report.notes.map((n, i) => <li key={i}>{n}</li>)}</ul>}
            {report.project_checks.map((c, i) => <CheckRow key={i} c={c} />)}
            {v && v.checks.map((c, i) => <CheckRow key={`v${i}`} c={c} />)}
            <div className="row wrap">
              {report.log_path && <button className="btn sm" onClick={showLog}>View full build log</button>}
              {report.log_path && <button className="btn sm ghost" onClick={() => api.reveal(report.log_path!).catch((e) => toast(errorText(e), "err"))}><FolderOpen />Show log file</button>}
              {report.model && <span className="small faint">Model: {report.model}</span>}
            </div>
          </div>
        </details>
        {logModal}
      </div>
    );
  }

  const debug = v?.info.debug_signed;
  return (
    <div className="col" style={{ gap: 14 }}>
      <div className="hero" style={{ alignItems: "flex-start" }}>
        <AppIcon name={d.app_name} color={color || "#3a3d46"} large />
        <div className="grow">
          <h2 style={{ fontSize: 22 }}>{d.app_name}</h2>
          <p>Your app is built, checked and ready to install on an Android phone.</p>
          <div className="row wrap small muted" style={{ marginTop: 8, gap: 16 }}>
            <span>{bytes(d.apk_size)}</span><span>Works on {androidName(d.min_sdk)} and newer</span>
            <span>Made {new Date(d.build_date).toLocaleString()}</span><span>took {duration(d.duration_ms)}</span>
          </div>
          {d.apk_sha256 && (
            <div className="row small muted" style={{ marginTop: 6, gap: 6 }}>
              <span>SHA-256:</span>
              <code className="mono" style={{ fontSize: 11, wordBreak: "break-all" }} title="Verify your downloaded file with: sha256sum">{d.apk_sha256}</code>
            </div>
          )}
        </div>
        <button className="btn primary lg" onClick={() => download(d.apk_path, d.apk_file, d.apk_file.endsWith(".aab") ? "aab" : "apk")}><Download />Download app</button>
      </div>

      <Quality report={report} />
      <SecurityScorePanel report={report} />
      {debug && <div className="panel row" style={{ borderColor: "var(--warn)" }}><AlertTriangle color="var(--warn)" size={18} /><div className="grow small">This version is made <b>for testing</b> on your own phones. To publish it in an app store, make a version “for publishing” in the app's Signing and Build tabs.</div></div>}

      <div className="row wrap">
        <button className="btn" onClick={openDevices}><Smartphone />Install on my phone</button>
        <button className="btn" onClick={onEdit}><MessageSquare />Change something</button>
        <button className="btn" onClick={() => api.reveal(d.apk_path).catch((e) => toast(errorText(e), "err"))}><MapPin />Show where the file is</button>
        <button className="btn" onClick={() => api.reveal(d.output_dir).catch((e) => toast(errorText(e), "err"))}><FolderOpen />Open folder</button>
        <button className="btn" onClick={onRebuild}><Hammer />Build again</button>
        {d.source_zip && <button className="btn ghost" onClick={() => download(d.source_zip!, `${d.app_name.replace(/\W+/g, "")}-source.zip`, "zip")}><FileArchive />Download source code</button>}
      </div>

      <div className="grid g2">
        <div className="col" style={{ gap: 14 }}>
          <div className="panel">
            <h3>How to install it</h3>
            <ol className="small muted" style={{ paddingLeft: 18, margin: 0 }}>{d.install_instructions.map((s, i) => <li key={i} style={{ marginBottom: 4 }}>{s}</li>)}</ol>
          </div>
          <div className="panel">
            <h3>Features</h3>
            {report.features.length === 0 && <div className="muted small">No feature list in the plan.</div>}
            {report.features.map((f, i) => (
              <div key={i} className="row" style={{ alignItems: "flex-start", padding: "5px 0" }}>
                <span className={`badge ${f.status === "implemented" ? "ok" : f.status === "incomplete" ? "warn" : "bad"}`}>{f.status === "implemented" ? "done" : f.status === "incomplete" ? "partly" : "not included"}</span>
                <div className="grow"><div>{f.name}</div>{f.detail.length > 0 && <div className="small muted">{f.detail.join(" · ")}</div>}</div>
              </div>
            ))}
          </div>
          <div className="panel">
            <h3>Screens</h3>
            {report.screens.map((s) => (
              <div key={s.id} className="row" style={{ padding: "5px 0", alignItems: "flex-start" }}>
                <span className={`badge ${s.source === "ai" ? "info" : s.source === "baseline-fallback" ? "warn" : ""}`}>{s.source === "ai" ? "made by AI" : s.source === "baseline-fallback" ? "ready-made version" : s.source === "baseline" ? "from template" : s.source}</span>
                <div className="grow">{s.title}</div>
                {!s.complete && <span className="badge warn">incomplete</span>}
              </div>
            ))}
          </div>
        </div>
        <div className="col" style={{ gap: 14 }}>
          <ChecksPanel report={report} />
          <Repairs report={report} />
          <details className="panel">
            <summary>Technical details (for developers)</summary>
            <div className="small col" style={{ marginTop: 8 }}>
              <div className="mono">{d.package} · {d.apk_file}</div>
              <div className="mono faint">{d.apk_path}</div>
              <div>{report.attempts} build attempt(s){report.model ? ` · model ${report.model}` : ""}</div>
              {report.notes.map((n, i) => <div key={i} className="muted">• {n}</div>)}
              {report.log_path && <button className="btn sm" style={{ alignSelf: "flex-start" }} onClick={showLog}>Build log</button>}
            </div>
          </details>
        </div>
      </div>

      {devices !== null && (
        <Modal title="Install on a phone" onClose={() => { setDevices(null); setLaunch(null); setShot(null); }}>
          {devices.length === 0 ? (
            <div className="muted">No phone found. Connect your Android phone with a USB cable and allow “USB debugging” on the phone (Settings › Developer options), or start an emulator. <button className="btn sm" onClick={openDevices}>Look again</button></div>
          ) : devices.map((dv) => (
            <div key={dv.serial} className="row" style={{ padding: "8px 0" }}>
              <Smartphone size={18} />
              <div className="grow"><div>{dv.model || dv.serial}</div><div className="small muted">{dv.emulator ? "emulator" : "phone"} · {dv.state === "device" ? "ready" : dv.state}</div></div>
              <button className="btn sm" disabled={!!busy || dv.state !== "device"} onClick={() => install(dv.serial, false)}>{busy === dv.serial ? <Spinner /> : <Download />}Install</button>
              <button className="btn sm" disabled={!!busy || dv.state !== "device"} onClick={() => install(dv.serial, true)}><Play />Install, start &amp; check</button>
            </div>
          ))}
          {launch && (
            <div className="panel" style={{ marginTop: 12 }}>
              <div style={{ fontWeight: 600 }}>{launch.summary}</div>
              {launch.crash_log && <details><summary className="small">Crash details (technical)</summary><div className="console" style={{ maxHeight: 200, marginTop: 8 }}>{launch.crash_log}</div></details>}
              {shot && <div style={{ marginTop: 12, textAlign: "center" }}><div className="small muted" style={{ marginBottom: 6 }}>Screenshot of the real app running on the device</div><img className="shot" src={shot} alt="Screenshot of the running app" /></div>}
            </div>
          )}
        </Modal>
      )}
      {logModal}
    </div>
  );
}

export type { Check };
