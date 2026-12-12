// Project workspace: file explorer · Monaco editor · contextual AI assistant, plus tabs for preview,
// builds, history (version recovery) and signing.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import Editor from "@monaco-editor/react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  ArrowLeft, Bot, ChevronDown, ChevronRight, Code2, FileCode2, FileText, Folder, FolderOpen, Hammer, History as HistoryIcon,
  Key, Palette, RotateCcw, Save, Send, Smartphone, X,
} from "lucide-react";
import "../lib/monaco";
import { languageFor } from "../lib/monaco";
import { api, errorText } from "../lib/api";
import { bytes, duration, when } from "../lib/format";
import { useJob } from "../lib/useJob";
import type { AppSpec, BuildReport, BuildRow, ProjectRow, Settings, SigningPublic, Version } from "../lib/types";
import type { Nav } from "../App";
import { AppIcon, Empty, Modal, Spinner, StatusBadge, useToast } from "../components/ui";
import { Activity, BuildProgress, Console } from "../components/Pipeline";
import { PhoneMockup } from "../components/PhoneMockup";
import { ApkResult } from "../components/ApkResult";

interface Info { project: ProjectRow; spec: AppSpec | null; exists: boolean; signing: SigningPublic; builds: BuildRow[] }
interface ChatMsg { role: "user" | "ai"; text: string }

const QUICK = ["Add a screen", "Make the home screen more modern", "Add a bottom navigation bar", "Change the primary color to blue", "Add a statistics screen", "Fix the build errors"];

export default function Workspace({ nav, id, initialTab, settings }: { nav: Nav; id: string; initialTab?: string; settings: Settings | null }) {
  const toast = useToast();
  const [info, setInfo] = useState<Info | null>(null);
  const [tab, setTab] = useState(initialTab ?? "preview");
  const [job, setJob] = useState<string | null>(null);
  const [jobKind, setJobKind] = useState<"build" | "modify" | null>(null);
  const [report, setReport] = useState<BuildReport | null>(null);
  const st = useJob(job);
  const [chat, setChat] = useState<ChatMsg[]>([]);
  const [reloadFiles, setReloadFiles] = useState(0);

  const load = useCallback(() => api.getProject(id).then(setInfo).catch((e) => toast(errorText(e), "err")), [id]);
  useEffect(() => { load(); }, [load]);

  useEffect(() => {
    const r = st.result;
    if (!r) return;
    if (r.status === "ok") {
      if (jobKind === "build") { setReport(r.data); setTab("build"); }
      if (jobKind === "modify") {
        const e = r.data.edit;
        const lines = [e.summary || e.answer || "Done."];
        if (e.changed_files?.length) lines.push(`Changed ${e.changed_files.length} file(s)${e.commit ? ` · version ${e.commit}` : ""}.`);
        (e.notes ?? []).forEach((n: string) => lines.push(`⚠ ${n}`));
        if (r.data.build) { setReport(r.data.build); lines.push(r.data.build.status === "SUCCESS" ? `New APK: ${r.data.build.delivery?.apk_file}` : "The rebuild did not produce an APK — see the Build tab."); }
        setChat((c) => [...c, { role: "ai", text: lines.join("\n") }]);
      }
    } else if (r.status !== "cancelled") {
      if (jobKind === "modify") setChat((c) => [...c, { role: "ai", text: `Error: ${r.message}` }]);
      else toast(r.message, "err");
    }
    setReloadFiles((x) => x + 1);
    load();
    setJob(null);
  }, [st.result]);

  const build = async (type: string) => {
    try { setReport(null); setJobKind("build"); setJob(await api.startBuild(id, type)); setTab("build"); } catch (e) { toast(errorText(e), "err"); }
  };
  const ask = async (text: string, rebuild: boolean) => {
    if (!settings?.model) { toast("Select an AI model first.", "err"); return; }
    setChat((c) => [...c, { role: "user", text }]);
    try { setJobKind("modify"); setJob(await api.startModify(id, text, rebuild)); } catch (e) { toast(errorText(e), "err"); }
  };

  if (!info) return <div className="page"><Spinner /></div>;
  const p = info.project;
  const busy = !!job;

  return (
    <div className="page wide" style={{ display: "flex", flexDirection: "column" }}>
      <div className="row" style={{ padding: "10px 16px", borderBottom: "1px solid var(--border)", background: "var(--bg2)" }}>
        <button className="icon-btn" onClick={() => nav({ name: "apps" })}><ArrowLeft /></button>
        <AppIcon name={p.name} color={p.icon_color} />
        <div className="grow"><div style={{ fontWeight: 600 }}>{p.name}</div><div className="mono small faint">{p.package} · {p.path}</div></div>
        <StatusBadge status={busy ? "RUNNING" : p.status} />
        <button className="btn" onClick={() => api.reveal(p.path).catch((e) => toast(errorText(e), "err"))}><FolderOpen />Folder</button>
        <button className="btn" onClick={() => nav({ name: "design", projectId: id })}><Palette />Design</button>
        <button className="btn primary" disabled={busy} onClick={() => build("debug")}><Hammer />Build APK</button>
      </div>
      <div className="tabs">
        {[["preview", <Smartphone key="i" />, "Preview & changes"], ["build", <Hammer key="i" />, "Build"], ["code", <Code2 key="i" />, "Code & assistant (advanced)"], ["builds", <FileText key="i" />, "Builds"], ["history", <HistoryIcon key="i" />, "History"], ["signing", <Key key="i" />, "Signing"]].map(([k, ic, l]) => (
          <button key={k as string} className={`tab ${tab === k ? "on" : ""}`} onClick={() => setTab(k as string)}>{ic}{l}</button>
        ))}
      </div>
      <div style={{ flex: 1, minHeight: 0, overflow: tab === "code" ? "hidden" : "auto" }}>
        {!info.exists && <div className="page"><div className="panel">The project folder <span className="mono">{p.path}</span> no longer exists.</div></div>}
        {info.exists && tab === "code" && <CodeTab id={id} settings={settings} chat={chat} busy={busy} st={st} onAsk={ask} onCancel={() => job && api.cancelJob(job)} reload={reloadFiles} />}
        {info.exists && tab === "preview" && info.spec && <PreviewTab id={id} spec={info.spec} report={report} settings={settings} onChanged={() => { load(); setReloadFiles((x) => x + 1); }} />}
        {tab === "build" && (
          <div className="page">
            {busy && jobKind === "build" ? (
              <BuildProgress job={st} only={["validation", "build", "fix", "apk", "delivery"]} onCancel={() => job && api.cancelJob(job)} />
            ) : report ? (
              <ApkResult report={report} color={p.icon_color} onRebuild={() => build(report.delivery?.build_type ?? "debug")} onEdit={() => setTab("code")} />
            ) : (
              <BuildOptions signing={info.signing} onBuild={build} />
            )}
          </div>
        )}
        {tab === "builds" && <BuildsTab builds={info.builds} />}
        {tab === "history" && <HistoryTab id={id} onRestored={() => { load(); setReloadFiles((x) => x + 1); }} />}
        {tab === "signing" && <SigningTab id={id} signing={info.signing} onChange={load} />}
      </div>
    </div>
  );
}

function BuildOptions({ signing, onBuild }: { signing: SigningPublic; onBuild: (t: string) => void }) {
  return (
    <div className="grid g3">
      <div className="panel"><h3>Debug APK</h3><p className="small muted">Fast, signed automatically with the debug key. For testing on your own devices.</p><button className="btn primary" onClick={() => onBuild("debug")}><Hammer />Build debug APK</button></div>
      <div className="panel"><h3>Release APK</h3><p className="small muted">Optimised build signed with your release key. {signing.configured ? "Keystore configured." : "Configure a keystore in the Signing tab first, otherwise the APK is unsigned."}</p><button className="btn" onClick={() => onBuild("release")}><Hammer />Build release APK</button></div>
      <div className="panel"><h3>Android App Bundle</h3><p className="small muted">.aab for uploading to an app store (cannot be installed directly).</p><button className="btn" onClick={() => onBuild("bundle")}><Hammer />Build AAB</button></div>
    </div>
  );
}

// ------------------------------------------------------------------ code + AI

interface Node { name: string; path: string; dir: boolean; children: Node[] }

function buildTree(files: { path: string; dir: boolean }[]): Node[] {
  const root: Node = { name: "", path: "", dir: true, children: [] };
  for (const f of files) {
    const parts = f.path.split("/");
    let cur = root;
    parts.forEach((part, i) => {
      let n = cur.children.find((c) => c.name === part);
      if (!n) { n = { name: part, path: parts.slice(0, i + 1).join("/"), dir: i < parts.length - 1 || f.dir, children: [] }; cur.children.push(n); }
      cur = n;
    });
  }
  const sort = (n: Node) => { n.children.sort((a, b) => (a.dir === b.dir ? a.name.localeCompare(b.name) : a.dir ? -1 : 1)); n.children.forEach(sort); };
  sort(root);
  // collapse single-child directory chains (app/src/main/java/com/x/y)
  const collapse = (n: Node): Node => {
    n.children = n.children.map(collapse);
    if (n.dir && n.children.length === 1 && n.children[0].dir && n.name) {
      const c = n.children[0];
      return { ...c, name: `${n.name}/${c.name}` };
    }
    return n;
  };
  return root.children.map(collapse);
}

function TreeView({ nodes, openFile, active, depth = 0 }: { nodes: Node[]; openFile: (p: string) => void; active: string; depth?: number }) {
  const [closed, setClosed] = useState<Record<string, boolean>>({});
  return (
    <>
      {nodes.map((n) => (
        <div key={n.path}>
          <div className={`tree-item ${active === n.path ? "on" : ""}`} style={{ paddingLeft: 6 + depth * 12 }} onClick={() => (n.dir ? setClosed({ ...closed, [n.path]: !closed[n.path] }) : openFile(n.path))} title={n.path}>
            {n.dir ? (closed[n.path] ? <ChevronRight /> : <ChevronDown />) : null}
            {n.dir ? <Folder /> : n.name.endsWith(".kt") || n.name.endsWith(".kts") ? <FileCode2 /> : <FileText />}
            <span className="truncate">{n.name}</span>
          </div>
          {n.dir && !closed[n.path] && <TreeView nodes={n.children} openFile={openFile} active={active} depth={depth + 1} />}
        </div>
      ))}
    </>
  );
}

function CodeTab({ id, settings, chat, busy, st, onAsk, onCancel, reload }: { id: string; settings: Settings | null; chat: ChatMsg[]; busy: boolean; st: ReturnType<typeof useJob>; onAsk: (t: string, rebuild: boolean) => void; onCancel: () => void; reload: number }) {
  const toast = useToast();
  const [files, setFiles] = useState<{ path: string; dir: boolean; size: number }[]>([]);
  const [tabs, setTabs] = useState<{ path: string; content: string; saved: string }[]>([]);
  const [active, setActive] = useState("");
  const [input, setInput] = useState("");
  const [rebuild, setRebuild] = useState(true);
  const [filter, setFilter] = useState("");
  const chatRef = useRef<HTMLDivElement>(null);
  const saveTimer = useRef<number | null>(null);

  useEffect(() => { api.projectFiles(id).then(setFiles).catch((e) => toast(errorText(e), "err")); }, [id, reload]);
  // reload open tabs after AI changes (only unmodified ones)
  useEffect(() => {
    if (!reload) return;
    tabs.forEach((t) => {
      if (t.content !== t.saved) return;
      api.readFile(id, t.path).then((c) => setTabs((ts) => ts.map((x) => (x.path === t.path ? { ...x, content: c, saved: c } : x)))).catch(() => {});
    });
  }, [reload]);
  useEffect(() => { chatRef.current?.scrollTo(0, chatRef.current.scrollHeight); }, [chat, st.log.length]);

  const tree = useMemo(() => buildTree(files.filter((f) => !f.dir && (!filter || f.path.toLowerCase().includes(filter.toLowerCase())))), [files, filter]);
  const openFile = async (path: string) => {
    if (!tabs.find((t) => t.path === path)) {
      try { const c = await api.readFile(id, path); setTabs((t) => [...t, { path, content: c, saved: c }]); } catch (e) { toast(errorText(e), "err"); return; }
    }
    setActive(path);
  };
  const cur = tabs.find((t) => t.path === active);
  const save = async (path: string) => {
    const t = tabs.find((x) => x.path === path);
    if (!t) return;
    try { await api.writeFile(id, path, t.content); setTabs((ts) => ts.map((x) => (x.path === path ? { ...x, saved: x.content } : x))); } catch (e) { toast(errorText(e), "err"); }
  };
  const onChange = (v: string | undefined) => {
    setTabs((ts) => ts.map((x) => (x.path === active ? { ...x, content: v ?? "" } : x)));
    if (settings?.autosave) {
      if (saveTimer.current) window.clearTimeout(saveTimer.current);
      const path = active;
      saveTimer.current = window.setTimeout(() => save(path), 1200);
    }
  };
  const send = () => { if (!input.trim() || busy) return; onAsk(input.trim(), rebuild); setInput(""); };

  return (
    <div className="workspace">
      <div className="ws-left">
        <div style={{ padding: 8 }}><input className="input" placeholder="Filter files" value={filter} onChange={(e) => setFilter(e.target.value)} /></div>
        <div className="tree"><TreeView nodes={tree} openFile={openFile} active={active} /></div>
      </div>
      <div className="ws-center">
        <div className="file-tabs">
          {tabs.map((t) => (
            <div key={t.path} className={`file-tab ${t.path === active ? "on" : ""}`} onClick={() => setActive(t.path)} title={t.path}>
              {t.path.split("/").pop()}{t.content !== t.saved ? " •" : ""}
              <button className="x" onClick={(e) => { e.stopPropagation(); setTabs((ts) => ts.filter((x) => x.path !== t.path)); if (active === t.path) setActive(""); }}><X size={13} /></button>
            </div>
          ))}
          <span className="grow" />
          {cur && <button className="btn ghost sm" style={{ margin: 4 }} disabled={cur.content === cur.saved} onClick={() => save(cur.path)}><Save />Save</button>}
        </div>
        <div style={{ flex: 1, minHeight: 0 }}>
          {cur ? (
            <Editor
              path={cur.path}
              value={cur.content}
              language={languageFor(cur.path)}
              theme={document.documentElement.classList.contains("light") ? "vs" : settings?.editor_theme || "vs-dark"}
              onChange={onChange}
              onMount={(editor, monaco) => { editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyS, () => save(cur.path)); }}
              options={{ fontFamily: settings?.editor_font, fontSize: settings?.editor_font_size ?? 14, minimap: { enabled: true }, scrollBeyondLastLine: false, automaticLayout: true, tabSize: 4 }}
            />
          ) : <Empty icon={<Code2 />} title="Open a file from the project">Or ask the AI assistant on the right to change the app.</Empty>}
        </div>
      </div>
      <div className="ws-right">
        <div className="row" style={{ padding: "10px 12px", borderBottom: "1px solid var(--border)" }}><Bot size={16} /><b>AI assistant</b><span className="grow" /><span className="small faint truncate" style={{ maxWidth: 150 }}>{settings?.model}</span></div>
        <div className="chat" ref={chatRef}>
          {chat.length === 0 && (
            <div className="small muted">
              Ask for changes in plain language. The assistant understands the project and only changes what is needed; every change is saved as a version you can restore.
              <div className="col" style={{ marginTop: 10, gap: 6 }}>{QUICK.map((q) => <button key={q} className="btn sm" style={{ justifyContent: "flex-start" }} onClick={() => setInput(q)}>{q}</button>)}</div>
            </div>
          )}
          {chat.map((m, i) => <div key={i} className={`msg ${m.role}`}>{m.text}</div>)}
          {busy && (
            <div className="msg ai">
              <div className="row small"><Spinner size={14} />Working…<span className="grow" /><button className="btn ghost sm" onClick={onCancel}>Stop</button></div>
              <Activity job={st} />
            </div>
          )}
        </div>
        <div className="chat-input">
          <textarea className="textarea" style={{ minHeight: 70 }} placeholder="e.g. Add a registration screen" value={input} onChange={(e) => setInput(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) send(); }} />
          <div className="row"><label className="check small"><input type="checkbox" checked={rebuild} onChange={(e) => setRebuild(e.target.checked)} />Rebuild APK afterwards</label><span className="grow" /><button className="btn primary sm" disabled={busy || !input.trim()} onClick={send}><Send />Send</button></div>
        </div>
      </div>
    </div>
  );
}

// ------------------------------------------------------------------ preview

function PreviewTab({ id, spec, report, settings, onChanged }: { id: string; spec: AppSpec; report: BuildReport | null; settings: Settings | null; onChanged: () => void }) {
  const toast = useToast();
  const [dark, setDark] = useState(spec.theme_mode === "dark");
  const [landscape, setLandscape] = useState(false);
  const [avds, setAvds] = useState<string[] | null>(null);
  const [change, setChange] = useState("");
  const [rebuild, setRebuild] = useState(false);
  const [job, setJob] = useState<string | null>(null);
  const [answer, setAnswer] = useState("");
  const [devices, setDevices] = useState<{ serial: string; model: string; state: string }[] | null>(null);
  const [shots, setShots] = useState<{ url: string; device: string; time: string }[]>([]);
  const [busy, setBusy] = useState(false);
  const st = useJob(job);
  useEffect(() => {
    const r = st.result;
    if (!r) return;
    if (r.status === "ok") {
      const e = r.data.edit;
      setAnswer([e.summary || e.answer || "Done.", ...(r.data.build ? [r.data.build.status === "SUCCESS" ? "A new app file was built." : "The new app file could not be built — see the Build tab."] : [])].join(" "));
      onChanged();
    } else if (r.status !== "cancelled") setAnswer(r.message);
    setJob(null);
  }, [st.result]);
  const apply = async () => {
    if (!settings?.model) { toast("Select an AI model first (AI Models).", "err"); return; }
    try { setAnswer(""); setJob(await api.startModify(id, change.trim(), rebuild)); setChange(""); } catch (e) { toast(errorText(e), "err"); }
  };
  const realShot = async (serial: string, name: string) => {
    setBusy(true);
    try {
      if (report?.delivery) await api.installApk(serial, report.delivery.apk_path);
      const r = await api.deviceScreenshot(id, serial, true);
      setShots((x) => [{ url: r.data_url, device: name, time: new Date().toLocaleTimeString() }, ...x]);
      setDevices(null);
    } catch (e) { toast(errorText(e), "err"); }
    setBusy(false);
  };
  return (
    <div className="page">
      <div className="panel" style={{ marginBottom: 16 }}>
        <h3>Describe a change</h3>
        <div className="row">
          <input className="input grow" placeholder="e.g. Make the background dark blue and put the settings button at the top right" value={change}
            onChange={(e) => setChange(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && change.trim() && !job) apply(); }} disabled={!!job} />
          <button className="btn primary" disabled={!change.trim() || !!job} onClick={apply}><Send />Apply</button>
        </div>
        <div className="row" style={{ marginTop: 8 }}>
          <label className="check small"><input type="checkbox" checked={rebuild} onChange={(e) => setRebuild(e.target.checked)} />Also build a new app file afterwards</label>
          <span className="hint">The preview below updates when the change is done. Every change can be undone in History.</span>
        </div>
        {job && <div style={{ marginTop: 10 }}><Activity job={st} /></div>}
        {answer && !job && <div className="msg ai" style={{ marginTop: 10 }}>{answer}</div>}
      </div>
      <div className="row wrap" style={{ marginBottom: 16 }}>
        <div className="seg"><button className={!dark ? "on" : ""} onClick={() => setDark(false)}>Light</button><button className={dark ? "on" : ""} onClick={() => setDark(true)}>Dark</button></div>
        <div className="seg"><button className={!landscape ? "on" : ""} onClick={() => setLandscape(false)}>Portrait</button><button className={landscape ? "on" : ""} onClick={() => setLandscape(true)}>Landscape</button></div>
        <span className="hint">These pictures are drawn from your app plan (a preview). To see the real app, use a phone or emulator →</span>
        <span className="grow" />
        <button className="btn" onClick={() => api.devices().then(setDevices).catch((e) => toast(errorText(e), "err"))}><Smartphone />See the real app</button>
        <button className="btn ghost" onClick={() => api.avds().then(setAvds).catch((e) => toast(errorText(e), "err"))}>Start emulator</button>
      </div>
      {shots.length > 0 && (
        <div className="panel" style={{ marginBottom: 16 }}>
          <h3>Real app screenshots</h3>
          <div className="row wrap" style={{ gap: 20, alignItems: "flex-start" }}>
            {shots.map((x, i) => <div key={i} className="col" style={{ alignItems: "center" }}><img className="shot" src={x.url} alt="Screenshot of the running app" /><div className="small muted">{x.device} · {x.time}</div></div>)}
          </div>
        </div>
      )}
      <div className="row wrap" style={{ gap: 28, alignItems: "flex-start" }}>
        {spec.screens.map((s) => (
          <div key={s.id} className="col" style={{ alignItems: "center" }}>
            <PhoneMockup spec={spec} screenId={s.id} dark={dark} landscape={landscape} />
            <div className="small muted">{s.title}</div>
          </div>
        ))}
      </div>
      {devices && (
        <Modal title="See the real app" onClose={() => setDevices(null)}>
          {!report?.delivery && <p className="small muted">Tip: build the app first (Build APK). Without a new build, the version that is already installed on the device is shown.</p>}
          {devices.length === 0 ? <p className="muted">No phone or emulator found. Connect a phone with USB debugging, or start an emulator.</p> :
            devices.map((d) => (
              <div key={d.serial} className="row" style={{ padding: "6px 0" }}>
                <Smartphone size={18} /><span className="grow">{d.model || d.serial}</span>
                <button className="btn sm" disabled={busy || d.state !== "device"} onClick={() => realShot(d.serial, d.model || d.serial)}>{busy ? <Spinner /> : null}{report?.delivery ? "Install, start & take a picture" : "Start & take a picture"}</button>
              </div>
            ))}
        </Modal>
      )}
      {avds && (
        <Modal title="Android emulator" onClose={() => setAvds(null)}>
          {avds.length === 0 ? <p className="muted">No virtual device found. The emulator is optional; see the README for how to add one. A real phone works too.</p> :
            avds.map((a) => <div key={a} className="row" style={{ padding: "6px 0" }}><span className="grow">{a}</span><button className="btn sm" onClick={() => api.startEmulator(a).then(() => toast("The emulator is starting. When it shows the home screen, press “See the real app”.", "ok")).catch((e) => toast(errorText(e), "err"))}>Start</button></div>)}
        </Modal>
      )}
    </div>
  );
}

// ------------------------------------------------------------------ builds / history / signing

function BuildsTab({ builds }: { builds: BuildRow[] }) {
  const toast = useToast();
  const [log, setLog] = useState<string | null>(null);
  if (builds.length === 0) return <div className="page"><div className="panel"><Empty title="No builds yet" /></div></div>;
  return (
    <div className="page">
      <div className="panel flat">
        <table className="t">
          <thead><tr><th>Started</th><th>Type</th><th>Status</th><th>Duration</th><th>Attempts</th><th>APK</th><th /></tr></thead>
          <tbody>{builds.map((b) => (
            <tr key={b.id}>
              <td>{when(b.started)}</td><td>{b.build_type}</td><td><StatusBadge status={b.status} /></td><td>{duration(b.duration_ms)}</td><td>{b.attempts}</td>
              <td className="mono small">{b.apk_path ? `${b.apk_path.split("/").pop()} · ${bytes(b.apk_size)}` : "—"}</td>
              <td className="row">
                {b.apk_path && <button className="btn sm" onClick={() => api.reveal(b.apk_path!).catch((e) => toast(errorText(e), "err"))}>Show</button>}
                {b.log_path && <button className="btn sm ghost" onClick={() => api.readText(b.log_path!).then(setLog).catch((e) => toast(errorText(e), "err"))}>Log</button>}
              </td>
            </tr>
          ))}</tbody>
        </table>
      </div>
      {log !== null && <Modal wide title="Build log" onClose={() => setLog(null)}><Console lines={log.split("\n")} height="65vh" follow={false} /></Modal>}
    </div>
  );
}

function HistoryTab({ id, onRestored }: { id: string; onRestored: () => void }) {
  const toast = useToast();
  const [list, setList] = useState<Version[] | null>(null);
  const [diff, setDiff] = useState<{ v: string; text: string } | null>(null);
  const load = () => api.history(id).then(setList).catch((e) => toast(errorText(e), "err"));
  useEffect(() => { load(); }, [id]);
  if (!list) return <div className="page"><Spinner /></div>;
  return (
    <div className="page">
      <p className="muted small">Every generation, AI change, build fix and visual-editor change is a version (git). Restoring creates a new version, so nothing is ever lost.</p>
      <div className="panel flat">
        {list.length === 0 && <Empty title="No history (git is not available?)" />}
        {list.map((v, i) => (
          <div key={v.id} className="panel-row">
            <span className="mono small faint">{v.id}</span>
            <div className="grow truncate">{v.message}</div>
            <span className="small faint">{when(v.date)}</span>
            <button className="btn sm ghost" onClick={() => api.historyDiff(id, v.id).then((t) => setDiff({ v: v.id, text: t })).catch((e) => toast(errorText(e), "err"))}>Changes</button>
            {i > 0 && <button className="btn sm" onClick={async () => {
              try { await api.historyRestore(id, v.id); toast(`Restored version ${v.id}`, "ok"); load(); onRestored(); } catch (e) { toast(errorText(e), "err"); }
            }}><RotateCcw />Restore</button>}
          </div>
        ))}
      </div>
      {diff && <Modal wide title={`Version ${diff.v}`} onClose={() => setDiff(null)}><Console lines={diff.text.split("\n")} height="65vh" follow={false} /></Modal>}
    </div>
  );
}

function SigningTab({ id, signing, onChange }: { id: string; signing: SigningPublic; onChange: () => void }) {
  const toast = useToast();
  const [form, setForm] = useState({ name: "", organization: "", password: "", repeat: "" });
  const [existing, setExisting] = useState({ keystore: "", alias: "", store_password: "", key_password: "" });
  const [busy, setBusy] = useState(false);
  return (
    <div className="page">
      <div className="grid g2">
        <div className="panel">
          <h3><Key size={16} />Release signing</h3>
          {signing.configured ? (
            <>
              <p className="small">Configured: <span className="mono">{signing.keystore}</span> (alias <span className="mono">{signing.alias}</span>)</p>
              <p className="small muted">Keep a backup of this keystore and its password. Without it you cannot publish updates of the app.</p>
              <button className="btn danger" onClick={() => api.signingRemove(id).then(onChange).catch((e) => toast(errorText(e), "err"))}>Forget configuration</button>
            </>
          ) : <p className="small muted">Debug APKs are signed automatically. For release APKs and app bundles, create a new keystore or use an existing one. Passwords are stored only in your config folder (mode 0600), passed to Gradle through environment variables and never written to logs.</p>}
        </div>
        {!signing.configured && (
          <div className="panel">
            <h3>Create a new keystore</h3>
            <div className="col">
              <div className="field"><label>Your name</label><input className="input" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} /></div>
              <div className="field"><label>Organization (optional)</label><input className="input" value={form.organization} onChange={(e) => setForm({ ...form, organization: e.target.value })} /></div>
              <div className="field"><label>Password (min. 6 characters)</label><input type="password" className="input" value={form.password} onChange={(e) => setForm({ ...form, password: e.target.value })} /></div>
              <div className="field"><label>Repeat password</label><input type="password" className="input" value={form.repeat} onChange={(e) => setForm({ ...form, repeat: e.target.value })} /></div>
              <button className="btn primary" disabled={busy || !form.name || form.password.length < 6 || form.password !== form.repeat} onClick={async () => {
                setBusy(true);
                try { await api.signingCreate(id, form.name, form.organization, form.password); toast("Keystore created", "ok"); onChange(); } catch (e) { toast(errorText(e), "err"); }
                setBusy(false);
              }}>{busy ? <Spinner /> : <Key />}Create keystore (keytool)</button>
            </div>
            <div className="sep" />
            <h3>Or use an existing keystore</h3>
            <div className="col">
              <div className="row"><input className="input mono" placeholder="/path/to/release.jks" value={existing.keystore} onChange={(e) => setExisting({ ...existing, keystore: e.target.value })} />
                <button className="btn sm" onClick={async () => { const f = await openDialog({ multiple: false }); if (typeof f === "string") setExisting({ ...existing, keystore: f }); }}>Browse</button></div>
              <input className="input" placeholder="Key alias" value={existing.alias} onChange={(e) => setExisting({ ...existing, alias: e.target.value })} />
              <input type="password" className="input" placeholder="Keystore password" value={existing.store_password} onChange={(e) => setExisting({ ...existing, store_password: e.target.value })} />
              <input type="password" className="input" placeholder="Key password (if different)" value={existing.key_password} onChange={(e) => setExisting({ ...existing, key_password: e.target.value })} />
              <button className="btn" onClick={() => api.signingSave(id, existing).then(() => { toast("Saved", "ok"); onChange(); }).catch((e) => toast(errorText(e), "err"))}>Use this keystore</button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
