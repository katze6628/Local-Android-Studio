import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { CheckCircle2, FolderOpen, Save, XCircle } from "lucide-react";
import { api, errorText } from "../lib/api";
import ConfigStudio from "../components/ConfigStudio";
import { bytes, ANDROID_VERSIONS } from "../lib/format";
import type { Settings, SystemInfo, ToolCheck } from "../lib/types";
import { Spinner, useToast } from "../components/ui";

const SECTIONS = ["General", "AI", "Android", "Build", "Security", "Editor", "System"] as const;

export default function SettingsPage({ settings, onSaved }: { settings: Settings | null; onSaved: (s: Settings) => void }) {
  const toast = useToast();
  const [s, setS] = useState<Settings | null>(settings);
  const [sec, setSec] = useState<(typeof SECTIONS)[number]>("General");
  const [tools, setTools] = useState<ToolCheck[] | null>(null);
  const [sys, setSys] = useState<SystemInfo | null>(null);
  const [avds, setAvds] = useState<string[]>([]);
  useEffect(() => setS(settings), [settings]);
  useEffect(() => {
    if (sec === "System" || sec === "Android") { api.toolchain().then(setTools).catch(() => {}); api.systemInfo().then(setSys).catch(() => {}); }
    if (sec === "Android") api.avds().then(setAvds).catch(() => setAvds([]));
  }, [sec]);
  if (!s) return <div className="page"><Spinner /></div>;
  const set = (p: Partial<Settings>) => setS({ ...s, ...p });
  const save = async () => { try { onSaved(await api.saveSettings(s)); toast("Settings saved", "ok"); } catch (e) { toast(errorText(e), "err"); } };
  const pickDir = async (key: keyof Settings) => { const d = await open({ directory: true }); if (typeof d === "string") set({ [key]: d } as any); };
  const dir = (label: string, key: keyof Settings, hint?: string) => (
    <div className="field"><label>{label}</label><div className="row"><input className="input mono" value={String(s[key])} onChange={(e) => set({ [key]: e.target.value } as any)} /><button className="btn sm" onClick={() => pickDir(key)}><FolderOpen /></button></div>{hint && <span className="hint">{hint}</span>}</div>
  );

  return (
    <div className="page">
      <div className="page-head"><div><h1>Settings</h1><p className="mono small">~/.config/local-android-studio/settings.json</p></div><button className="btn primary" onClick={save}><Save />Save</button></div>
      <div className="grid" style={{ gridTemplateColumns: "180px minmax(0,1fr)", alignItems: "start" }}>
        <div className="col" style={{ gap: 2 }}>{SECTIONS.map((x) => <button key={x} className={`nav-item ${sec === x ? "active" : ""}`} onClick={() => setSec(x)}>{x}</button>)}</div>
        <div className="panel col" style={{ gap: 14 }}>
          {sec === "General" && <>
            <div className="field"><label>Language</label><select className="select" value={s.language} onChange={(e) => set({ language: e.target.value })}><option value="en">English</option></select><span className="hint">The interface is in English; you can describe apps in any language your model understands.</span></div>
            <div className="field"><label>Theme</label><div className="seg">{(["dark", "light", "system"] as const).map((t) => <button key={t} className={s.theme === t ? "on" : ""} onClick={() => set({ theme: t })}>{t}</button>)}</div></div>
            {dir("Projects folder", "projects_dir")}
            {dir("APK output folder", "builds_dir", "Every APK is copied here, in a folder per app, with build-info.json and build.log.")}
          </>}
          {sec === "AI" && <>
            <div className="field"><label>Provider</label><div className="seg">{([["ollama", "Ollama"], ["lmstudio", "LM Studio"], ["openai", "OpenAI-compatible"]] as const).map(([k, l]) => <button key={k} className={s.provider === k ? "on" : ""} onClick={() => set({ provider: k })}>{l}</button>)}</div></div>
            <div className="field"><label>Model</label><input className="input mono" value={s.model} onChange={(e) => set({ model: e.target.value })} /><span className="hint">Choose installed models on the AI Models page.</span></div>
            <div className="grid g3">
              <div className="field"><label>Ollama endpoint</label><input className="input mono" value={s.ollama_url} onChange={(e) => set({ ollama_url: e.target.value })} /></div>
              <div className="field"><label>LM Studio endpoint</label><input className="input mono" value={s.lmstudio_url} onChange={(e) => set({ lmstudio_url: e.target.value })} /></div>
              <div className="field"><label>OpenAI-compatible endpoint</label><input className="input mono" value={s.openai_url} onChange={(e) => set({ openai_url: e.target.value })} /><span className="hint">e.g. llama.cpp llama-server, vLLM, LocalAI</span></div>
            </div>
            <div className="field"><label>API key (only if your local server needs one)</label><input type="password" className="input mono" value={s.openai_key} onChange={(e) => set({ openai_key: e.target.value })} /></div>
            <div className="grid g3">
              <div className="field"><label>Temperature: {s.temperature.toFixed(2)}</label><input type="range" min={0} max={1} step={0.05} value={s.temperature} onChange={(e) => set({ temperature: +e.target.value })} /><span className="hint">Low values give more reliable code.</span></div>
              <div className="field"><label>Context size (tokens)</label><select className="select" value={s.context_size} onChange={(e) => set({ context_size: +e.target.value })}>{[8192, 16384, 24576, 32768, 65536].map((x) => <option key={x} value={x}>{x.toLocaleString()}</option>)}</select><span className="hint">Larger needs more (V)RAM. 16k fits most screens.</span></div>
              <div className="field"><label>Request timeout (s)</label><input type="number" className="input" value={s.request_timeout_secs} onChange={(e) => set({ request_timeout_secs: +e.target.value })} /></div>
            </div>
          </>}
          {sec === "Android" && <>
            {dir("Android SDK location", "sdk_dir")}
            <div className="field"><label>JDK (JAVA_HOME)</label><input className="input mono" placeholder="automatic (/usr/lib/jvm, OpenJDK 17 or 21)" value={s.java_home} onChange={(e) => set({ java_home: e.target.value })} /></div>
            <div className="grid g2">
              <div className="field"><label>Default minimum Android version</label><select className="select" value={s.default_min_sdk} onChange={(e) => set({ default_min_sdk: +e.target.value })}>{ANDROID_VERSIONS.map(([a, n]) => <option key={a} value={a}>Android {n} (API {a})</option>)}</select></div>
              <div className="field"><label>Default target Android version</label><select className="select" value={s.default_target_sdk} onChange={(e) => set({ default_target_sdk: +e.target.value })}>{ANDROID_VERSIONS.filter(([a]) => a >= 33).map(([a, n]) => <option key={a} value={a}>Android {n} (API {a})</option>)}</select></div>
            </div>
            <div className="field"><label>Emulator (AVD)</label><select className="select" value={s.emulator_avd} onChange={(e) => set({ emulator_avd: e.target.value })}><option value="">none</option>{avds.map((a) => <option key={a}>{a}</option>)}</select>
              <div className="row"><button className="btn sm" disabled={!s.emulator_avd} onClick={() => api.startEmulator(s.emulator_avd).then(() => toast("Emulator starting", "ok")).catch((e) => toast(errorText(e), "err"))}>Start emulator</button><span className="hint">Optional. Not needed to build APKs.</span></div></div>
            <ToolList tools={tools} />
          </>}
          {sec === "Build" && <>
            <div className="field"><label>Default build type</label><div className="seg">{(["debug", "release", "bundle"] as const).map((b) => <button key={b} className={s.default_build_type === b ? "on" : ""} onClick={() => set({ default_build_type: b })}>{b}</button>)}</div></div>
            <label className="check"><input type="checkbox" checked={s.auto_fix} onChange={(e) => set({ auto_fix: e.target.checked })} />Automatic error correction with AI</label>
            <div className="field" style={{ maxWidth: 240 }}><label>Retry limit (build attempts with fixes): {s.retry_limit}</label><input type="range" min={0} max={10} value={s.retry_limit} onChange={(e) => set({ retry_limit: +e.target.value })} /></div>
            <label className="check"><input type="checkbox" checked={s.run_unit_tests} onChange={(e) => set({ run_unit_tests: e.target.checked })} />Run unit tests after a successful build</label>
            <label className="check"><input type="checkbox" checked={s.run_lint} onChange={(e) => set({ run_lint: e.target.checked })} />Run Android lint after a successful build</label>
            <label className="check"><input type="checkbox" checked={s.sandbox_builds} onChange={(e) => set({ sandbox_builds: e.target.checked })} />Run Gradle in a bubblewrap sandbox (only the project, ~/.gradle and the builds folder are writable)</label>
            <label className="check"><input type="checkbox" checked={s.offline_gradle} onChange={(e) => set({ offline_gradle: e.target.checked })} />Offline builds (--offline; needs dependencies cached by an earlier build)</label>
            <p className="hint">Signing for release builds is configured per app (My Applications › app › Signing).</p>
          </>}
          {sec === "Security" && <>
            <p className="muted">The security &amp; privacy defaults for every new app. You can still change them per app in the App Configuration Studio. Leave on the recommended settings if unsure.</p>
            <ConfigStudio value={s.default_tech ?? null} onChange={(t) => set({ default_tech: t })} />
          </>}
          {sec === "Editor" && <>
            <div className="field"><label>Font</label><input className="input mono" value={s.editor_font} onChange={(e) => set({ editor_font: e.target.value })} /></div>
            <div className="field" style={{ maxWidth: 200 }}><label>Font size</label><input type="number" className="input" value={s.editor_font_size} onChange={(e) => set({ editor_font_size: +e.target.value })} /></div>
            <div className="field"><label>Syntax theme</label><select className="select" value={s.editor_theme} onChange={(e) => set({ editor_theme: e.target.value })}><option value="vs-dark">Dark</option><option value="hc-black">High contrast</option><option value="vs">Light</option></select></div>
            <label className="check"><input type="checkbox" checked={s.autosave} onChange={(e) => set({ autosave: e.target.checked })} />Autosave</label>
          </>}
          {sec === "System" && <>
            {sys && <div className="grid g2 small">
              <div>OS: {sys.os}</div><div>Architecture: {sys.arch}</div><div>CPU: {sys.cpu} ({sys.cpus} threads)</div><div>CPU usage: {sys.cpu_usage.toFixed(0)}%</div>
              <div>RAM: {bytes(sys.ram_available)} free of {bytes(sys.ram_total)}</div><div>Disk ({sys.disk_path}): {bytes(sys.disk_free)} free of {bytes(sys.disk_total)}</div>
            </div>}
            <ToolList tools={tools} />
            <div className="small muted">Logs: <span className="mono">~/.local/share/local-android-studio/logs</span> (installer) and <span className="mono">&lt;project&gt;/.las/logs</span> (builds). Run <span className="mono">./setup-check.sh</span> for a full diagnosis.</div>
          </>}
        </div>
      </div>
    </div>
  );
}

function ToolList({ tools }: { tools: ToolCheck[] | null }) {
  if (!tools) return <Spinner />;
  return (
    <div className="col" style={{ gap: 6 }}>
      <div className="label">Dependency status</div>
      {tools.map((t) => (
        <div key={t.name} className="row small" style={{ alignItems: "flex-start" }}>
          {t.ok ? <CheckCircle2 size={15} color="var(--accent)" /> : <XCircle size={15} color={t.name.includes("optional") ? "var(--faint)" : "var(--danger)"} />}
          <div className="grow"><div>{t.name}</div><div className="faint mono">{t.detail}</div>{!t.ok && t.fix && <div className="mono" style={{ color: "var(--warn)" }}>{t.fix}</div>}</div>
        </div>
      ))}
    </div>
  );
}
