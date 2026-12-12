import { useEffect, useMemo, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { ArrowLeft, ChevronDown, ChevronRight, HelpCircle, Image, Plus, Rocket, Sparkles, Square, Trash2, Wand2 } from "lucide-react";
import { api, errorText } from "../lib/api";
import { ANDROID_VERSIONS, slugPackage } from "../lib/format";
import { useJob } from "../lib/useJob";
import type { AppSpec, DesignStyle, DesignTokens, Entity, Screen, Settings, SpecProposal, TechConfig, UserConfig } from "../lib/types";
import type { Nav } from "../App";
import { StyleCards } from "../components/StyleCards";
import { BuildProgress } from "../components/Pipeline";
import { PhoneMockup } from "../components/PhoneMockup";
import { useToast } from "../components/ui";
import ConfigStudio from "../components/ConfigStudio";

/** Studio design choice <-> design style id. */
const studioDesign = (style: string) => style === "material3" ? "material3" : style === "minimalist" ? "minimalist" : style === "modern_saas" ? "modern" : "custom";
const styleForDesign: Record<string, string> = { material3: "material3", minimalist: "minimalist", modern: "modern_saas" };

const EXAMPLE = "Build a modern expense tracking app with a dashboard, transaction history, charts, categories, budgets and settings.";
const KINDS: [string, string][] = [["dashboard", "Overview / home"], ["list", "List of items"], ["form", "Add / edit form"], ["detail", "Item details"],
  ["stats", "Statistics & charts"], ["settings", "Settings"], ["login", "Sign in"], ["register", "Create account"], ["custom", "Something else"], ["designed", "Designed visually"]];
const ICONS = ["AccountBox", "AccountCircle", "Add", "AddCircle", "ArrowBack", "ArrowDropDown", "ArrowForward", "Build", "Call", "Check", "CheckCircle", "Clear", "Close", "Create", "DateRange", "Delete", "Done", "Edit", "Email", "ExitToApp", "Face", "Favorite", "FavoriteBorder", "Home", "Info", "KeyboardArrowDown", "KeyboardArrowLeft", "KeyboardArrowRight", "KeyboardArrowUp", "List", "LocationOn", "Lock", "MailOutline", "Menu", "MoreVert", "Notifications", "Person", "Phone", "Place", "PlayArrow", "Refresh", "Search", "Send", "Settings", "Share", "ShoppingCart", "Star", "ThumbUp", "Warning"];
const TYPES = ["String", "Int", "Long", "Double", "Boolean", "Date", "Choice", "Relation"];

type Step = "describe" | "spec" | "build";

function Section({ title, open: initial = false, children }: { title: string; open?: boolean; children: React.ReactNode }) {
  const [o, setO] = useState(initial);
  return (
    <div className="panel" style={{ padding: 0 }}>
      <button className="row" style={{ width: "100%", background: "none", border: 0, padding: "12px 16px", cursor: "pointer", fontWeight: 600 }} onClick={() => setO(!o)}>
        {o ? <ChevronDown size={16} /> : <ChevronRight size={16} />}{title}
      </button>
      {o && <div style={{ padding: "0 16px 16px" }}>{children}</div>}
    </div>
  );
}

export default function Create({ nav, settings, initialSpec }: { nav: Nav; settings: Settings | null; initialSpec?: AppSpec }) {
  const toast = useToast();
  const [step, setStep] = useState<Step>(initialSpec ? "spec" : "describe");
  const [prompt, setPrompt] = useState(initialSpec ? initialSpec.description : "");
  const [styles, setStyles] = useState<DesignStyle[]>([]);
  const [cfg, setCfg] = useState<UserConfig>({
    name: "", package: "", description: "", min_sdk: 24, target_sdk: 35, primary_color: "", secondary_color: "",
    theme_mode: "", orientation: "", design_style: "material3", design: null, custom_icon_png: null, ui_mode: "compose",
  });
  const [customize, setCustomize] = useState(false);
  const [tokens, setTokens] = useState<DesignTokens | null>(null);
  const [specJob, setSpecJob] = useState<string | null>(null);
  const [genJob, setGenJob] = useState<string | null>(null);
  const [proposal, setProposal] = useState<SpecProposal | null>(initialSpec ? { spec: initialSpec, notes: [], questions: [], analysis: null } : null);
  const [answers, setAnswers] = useState("");
  const [buildType, setBuildType] = useState("debug");
  const [tech, setTech] = useState<TechConfig | null>(settings?.default_tech ?? null);
  const [techOk, setTechOk] = useState(true);
  const specState = useJob(specJob);
  const genState = useJob(genJob);

  useEffect(() => { api.designStyles().then(setStyles).catch(() => {}); }, []);
  useEffect(() => { if (settings) { setCfg((c) => ({ ...c, min_sdk: settings.default_min_sdk, target_sdk: settings.default_target_sdk })); setBuildType(settings.default_build_type); if (settings.default_tech) setTech((t) => t ?? settings.default_tech!); } }, [settings]);
  useEffect(() => {
    const st = styles.find((s) => s.id === cfg.design_style);
    if (st) setTokens({ ...st.tokens });
    setTech((t) => t && t.design !== studioDesign(cfg.design_style) ? { ...t, design: studioDesign(cfg.design_style) } : t);
  }, [cfg.design_style, styles]);
  const changeTech = (t: TechConfig) => {
    if (styleForDesign[t.design] && styleForDesign[t.design] !== cfg.design_style) setCfg((c) => ({ ...c, design_style: styleForDesign[t.design] }));
    setTech(t.design === "custom" || styleForDesign[t.design] ? t : { ...t, design: studioDesign(cfg.design_style) });
  };

  // spec job finished
  useEffect(() => {
    const r = specState.result;
    if (!r) return;
    if (r.status === "ok") { setProposal(r.data as SpecProposal); }
    else if (r.status !== "cancelled") { toast(r.message, "err"); }
  }, [specState.result]);
  // generation finished
  useEffect(() => {
    const r = genState.result;
    if (!r) return;
    if (r.status === "ok") nav({ name: "result", report: r.data });
    else if (r.status === "cancelled") { toast("Generation cancelled", "info"); setStep("spec"); setGenJob(null); }
    else toast(r.message, "err");
  }, [genState.result]);

  const startSpec = async (extra = "") => {
    if (!settings?.model) { toast("Select an AI model first (AI Models).", "err"); return; }
    try {
      setProposal(null);
      if (!techOk) { toast("The configuration has errors — see App Configuration Studio.", "err"); return; }
      const t = tech ? { ...tech, design: studioDesign(cfg.design_style) } : null;
      const designTokens = customize && tokens ? { ...tokens, ...(t ? { navigation: t.navigation as any } : {}) } : null;
      const config: UserConfig = { ...cfg, min_sdk: t?.min_sdk ?? cfg.min_sdk, design: designTokens, tech: t, package: cfg.package || (cfg.name ? slugPackage(cfg.name) : "") };
      const p = extra ? `${prompt}\n\nAnswers to your questions:\n${extra}` : prompt;
      setSpecJob(await api.startSpec(p, config));
      setStep("spec");
    } catch (e) { toast(errorText(e), "err"); }
  };
  const startBuild = async () => {
    if (!proposal) return;
    try {
      const v = await api.revalidateSpec(proposal.spec);
      setGenJob(await api.startGeneration(v.spec, prompt || v.spec.description, null, buildType));
      setStep("build");
    } catch (e) { toast(errorText(e), "err"); }
  };
  const pickIcon = async () => {
    const f = await open({ multiple: false, filters: [{ name: "PNG image", extensions: ["png"] }] });
    if (typeof f === "string") setCfg({ ...cfg, custom_icon_png: f });
  };

  if (step === "build") {
    return (
      <div className="page">
        <div className="page-head">
          <div><h1>Making {proposal?.spec.name}</h1><p>I write the app, build it, repair mistakes on my own and check the result. You can follow along below — no action needed.</p></div>
          {genState.running && <button className="btn danger" onClick={() => genJob && api.cancelJob(genJob)}><Square />Stop</button>}
        </div>
        <BuildProgress job={genState} only={["design", "project", "implementation", "validation", "build", "fix", "apk", "delivery"]} />
        {genState.result?.status === "error" && <div className="plain-box" style={{ borderColor: "var(--danger)", marginTop: 14 }}><h2>I had to stop</h2><p>{genState.result.message}</p><div className="row"><button className="btn" onClick={() => setStep("spec")}>Back to the plan</button></div></div>}
      </div>
    );
  }

  if (step === "spec") {
    return (
      <div className="page">
        <div className="page-head">
          <div><h1>Your app plan</h1><p>This is what I'm going to build. Change anything you like, then press “Build my app”.</p></div>
          <div className="row">
            <button className="btn" onClick={() => { setStep("describe"); setSpecJob(null); }}><ArrowLeft />Back</button>
            {proposal && (
              <>
                <div className="seg">{["debug", "release", "bundle"].map((b) => <button key={b} className={buildType === b ? "on" : ""} onClick={() => setBuildType(b)}>{b === "debug" ? "For testing" : b === "release" ? "For publishing" : "For app stores (AAB)"}</button>)}</div>
                <button className="btn primary lg" onClick={startBuild}><Rocket />Build my app</button>
              </>
            )}
          </div>
        </div>
        {!proposal && (
          <>
            <BuildProgress job={specState} only={["analysis", "specification"]} onCancel={() => specJob && api.cancelJob(specJob)} />
            {specState.result && specState.result.status !== "ok" && <div className="plain-box" style={{ marginTop: 14 }}><h2>That didn't work</h2><p>{specState.result.message}</p><button className="btn" onClick={() => startSpec()}>Try again</button></div>}
          </>
        )}
        {proposal && <SpecReview proposal={proposal} setProposal={setProposal} answers={answers} setAnswers={setAnswers} onAnswer={() => startSpec(answers)} />}
      </div>
    );
  }

  return (
    <div className="page">
      <div className="page-head"><div><h1>Create Android App</h1><p>Describe the app you want in your own words. No programming knowledge needed — I take care of the rest.</p></div></div>
      <div className="col" style={{ gap: 14 }}>
        <textarea className="textarea prompt" placeholder="Describe the Android application you want to create..." value={prompt} onChange={(e) => setPrompt(e.target.value)} autoFocus />
        <div className="row wrap">
          <button className="btn ghost sm" onClick={() => setPrompt(EXAMPLE)}><Sparkles />Use an example</button>
          <span className="hint">Mention screens, data to store, login, charts, colors, dark theme… The AI asks only when something essential is missing.</span>
          <span className="grow" />
          <button className="btn primary lg" disabled={prompt.trim().length < 10 || !techOk} title={!techOk ? "Fix the configuration errors first" : ""} onClick={() => startSpec()}><Wand2 />Plan my app</button>
        </div>

        <Section title="Design style" open>
          <StyleCards styles={styles} value={cfg.design_style} onChange={(id) => setCfg({ ...cfg, design_style: id })} />
          <label className="check" style={{ marginTop: 12 }}><input type="checkbox" checked={customize} onChange={(e) => setCustomize(e.target.checked)} />Customize design tokens</label>
          {customize && tokens && (
            <div className="grid g4" style={{ marginTop: 12 }}>
              <div className="field"><label>Corner radius: {tokens.corner_radius} dp</label><input type="range" min={0} max={32} value={tokens.corner_radius} onChange={(e) => setTokens({ ...tokens, corner_radius: +e.target.value })} /></div>
              <div className="field"><label>Spacing: {tokens.spacing} dp</label><input type="range" min={4} max={32} value={tokens.spacing} onChange={(e) => setTokens({ ...tokens, spacing: +e.target.value })} /></div>
              <div className="field"><label>Card elevation: {tokens.card_elevation} dp</label><input type="range" min={0} max={12} value={tokens.card_elevation} onChange={(e) => setTokens({ ...tokens, card_elevation: +e.target.value })} /></div>
              <div className="field"><label>Text size: {Math.round(tokens.font_scale * 100)}%</label><input type="range" min={80} max={140} value={Math.round(tokens.font_scale * 100)} onChange={(e) => setTokens({ ...tokens, font_scale: +e.target.value / 100 })} /></div>
              <div className="field"><label>Buttons</label><select className="select" value={tokens.button_style} onChange={(e) => setTokens({ ...tokens, button_style: e.target.value as any })}>{["filled", "tonal", "outlined"].map((x) => <option key={x}>{x}</option>)}</select></div>
              <div className="field"><label>Cards</label><select className="select" value={tokens.card_style} onChange={(e) => setTokens({ ...tokens, card_style: e.target.value as any })}>{["elevated", "outlined", "filled", "glass", "soft"].map((x) => <option key={x}>{x}</option>)}</select></div>
              <div className="field"><label>Typography</label><select className="select" value={tokens.font_family} onChange={(e) => setTokens({ ...tokens, font_family: e.target.value as any })}>{["sans", "serif", "mono"].map((x) => <option key={x}>{x}</option>)}</select></div>
              <div className="field"><label>Heading weight</label><select className="select" value={tokens.title_weight} onChange={(e) => setTokens({ ...tokens, title_weight: +e.target.value })}>{[400, 500, 600, 700, 800].map((x) => <option key={x}>{x}</option>)}</select></div>
              <div className="field"><label>Icons</label><select className="select" value={tokens.icon_style} onChange={(e) => setTokens({ ...tokens, icon_style: e.target.value })}>{["filled", "outlined", "rounded"].map((x) => <option key={x}>{x}</option>)}</select></div>
              <label className="check"><input type="checkbox" checked={tokens.gradient_background} onChange={(e) => setTokens({ ...tokens, gradient_background: e.target.checked })} />Gradient background</label>
              <label className="check"><input type="checkbox" checked={tokens.dynamic_color} onChange={(e) => setTokens({ ...tokens, dynamic_color: e.target.checked })} />Dynamic color (Android 12+)</label>
            </div>
          )}
        </Section>

        <Section title="Application configuration (optional)">
          <div className="grid g3">
            <div className="field"><label>Application name</label><input className="input" placeholder="Chosen by the AI" value={cfg.name} onChange={(e) => setCfg({ ...cfg, name: e.target.value })} /></div>
            <div className="field"><label>Package name</label><input className="input mono" placeholder={cfg.name ? slugPackage(cfg.name) : "com.example.myapp"} value={cfg.package} onChange={(e) => setCfg({ ...cfg, package: e.target.value.trim() })} /></div>
            <div className="field"><label>Application icon</label>
              <div className="row"><button className="btn sm" onClick={pickIcon}><Image />{cfg.custom_icon_png ? "Change PNG" : "Choose PNG"}</button>
                {cfg.custom_icon_png ? <button className="btn ghost sm" onClick={() => setCfg({ ...cfg, custom_icon_png: null })}>Use generated icon</button> : <span className="hint">or a generated vector icon</span>}</div>
            </div>
            <div className="field" style={{ gridColumn: "1 / -1" }}><label>Description</label><input className="input" placeholder="Short description (optional)" value={cfg.description} onChange={(e) => setCfg({ ...cfg, description: e.target.value })} /></div>
            <div className="field"><label>Target Android version</label><select className="select" value={cfg.target_sdk} onChange={(e) => setCfg({ ...cfg, target_sdk: +e.target.value })}>{ANDROID_VERSIONS.filter(([a]) => a >= 33).map(([a, n]) => <option key={a} value={a}>Android {n} (API {a})</option>)}</select></div>
            <div className="field"><label>Orientation</label><select className="select" value={cfg.orientation} onChange={(e) => setCfg({ ...cfg, orientation: e.target.value })}><option value="">Automatic</option><option value="portrait">Portrait</option><option value="landscape">Landscape</option></select></div>
            <div className="field"><label>Primary color</label><div className="color"><input type="color" value={cfg.primary_color || "#6750a4"} onChange={(e) => setCfg({ ...cfg, primary_color: e.target.value })} /><span className="mono small">{cfg.primary_color || "from style"}</span>{cfg.primary_color && <button className="btn ghost sm" onClick={() => setCfg({ ...cfg, primary_color: "" })}>reset</button>}</div></div>
            <div className="field"><label>Secondary color</label><div className="color"><input type="color" value={cfg.secondary_color || "#625b71"} onChange={(e) => setCfg({ ...cfg, secondary_color: e.target.value })} /><span className="mono small">{cfg.secondary_color || "from style"}</span>{cfg.secondary_color && <button className="btn ghost sm" onClick={() => setCfg({ ...cfg, secondary_color: "" })}>reset</button>}</div></div>
            <div className="field"><label>Theme</label><div className="seg">{[["", "AI decides"], ["light", "Light"], ["dark", "Dark"], ["system", "Automatic"]].map(([v, l]) => <button key={v} className={cfg.theme_mode === v ? "on" : ""} onClick={() => setCfg({ ...cfg, theme_mode: v })}>{l}</button>)}</div></div>
          </div>
        </Section>

        <Section title="App Configuration Studio — how your app is built" open>
          <ConfigStudio value={tech} onChange={changeTech} targetSdk={cfg.target_sdk} onValidity={setTechOk} />
        </Section>
      </div>
    </div>
  );
}

function SpecReview({ proposal, setProposal, answers, setAnswers, onAnswer }: {
  proposal: SpecProposal; setProposal: (p: SpecProposal) => void; answers: string; setAnswers: (s: string) => void; onAnswer: () => void;
}) {
  const s = proposal.spec;
  const [preview, setPreview] = useState(s.start_screen);
  const [dark, setDark] = useState(s.theme_mode === "dark");
  const set = (patch: Partial<AppSpec>) => setProposal({ ...proposal, spec: { ...s, ...patch } });
  const setScreen = (i: number, patch: Partial<Screen>) => set({ screens: s.screens.map((x, j) => (j === i ? { ...x, ...patch } : x)) });
  const setEntity = (i: number, e: Entity) => set({ entities: s.entities.map((x, j) => (j === i ? e : x)) });
  const entityNames = useMemo(() => s.entities.map((e) => e.name), [s.entities]);

  return (
    <div className="grid" style={{ gridTemplateColumns: "minmax(0,1fr) 340px", alignItems: "start" }}>
      <div className="col" style={{ gap: 14 }}>
        {proposal.questions.length > 0 && (
          <div className="panel" style={{ borderColor: "var(--info)" }}>
            <h3><HelpCircle size={16} />The AI has a question</h3>
            {proposal.questions.map((q, i) => <div key={i} style={{ marginBottom: 6 }}>• {q}</div>)}
            <textarea className="textarea" placeholder="Your answer (or ignore this and continue with the defaults below)" value={answers} onChange={(e) => setAnswers(e.target.value)} />
            <div className="row" style={{ marginTop: 8 }}><button className="btn" disabled={!answers.trim()} onClick={onAnswer}>Answer and update the specification</button></div>
          </div>
        )}
        {proposal.notes.length > 0 && <div className="panel small muted">{proposal.notes.map((n, i) => <div key={i}>• {n}</div>)}</div>}
        <div className="panel">
          <h3>Overview</h3>
          <div className="grid g2">
            <div className="field"><label>Name</label><input className="input" value={s.name} onChange={(e) => set({ name: e.target.value })} /></div>
            <div className="field"><label>Package</label><input className="input mono" value={s.package} onChange={(e) => set({ package: e.target.value })} /></div>
            <div className="field" style={{ gridColumn: "1/-1" }}><label>Description</label><input className="input" value={s.description} onChange={(e) => set({ description: e.target.value })} /></div>
            <div className="field" style={{ gridColumn: "1/-1" }}><label>Overview</label><textarea className="textarea" value={s.overview} onChange={(e) => set({ overview: e.target.value })} /></div>
            <div className="field"><label>Colors</label><div className="color">
              <input type="color" value={s.primary_color} onChange={(e) => set({ primary_color: e.target.value.toUpperCase() })} />
              <input type="color" value={s.secondary_color} onChange={(e) => set({ secondary_color: e.target.value.toUpperCase() })} />
              <span className="mono small">{s.primary_color} · {s.secondary_color}</span></div></div>
            <div className="field"><label>Theme · style</label><div className="row"><select className="select" value={s.theme_mode} onChange={(e) => set({ theme_mode: e.target.value })}><option value="system">Automatic</option><option value="light">Light</option><option value="dark">Dark</option></select><span className="badge">{s.design.style}</span></div></div>
          </div>
        </div>

        <div className="panel">
          <h3>Features</h3>
          {s.features.map((f, i) => (
            <div key={i} className="row" style={{ marginBottom: 6 }}>
              <input className="input" style={{ maxWidth: 240 }} value={f.name} onChange={(e) => set({ features: s.features.map((x, j) => j === i ? { ...x, name: e.target.value } : x) })} />
              <input className="input grow" value={f.description} onChange={(e) => set({ features: s.features.map((x, j) => j === i ? { ...x, description: e.target.value } : x) })} />
              <button className="icon-btn" onClick={() => set({ features: s.features.filter((_, j) => j !== i) })}><Trash2 /></button>
            </div>
          ))}
          <button className="btn sm" onClick={() => set({ features: [...s.features, { name: "New feature", description: "", screens: [] }] })}><Plus />Add feature</button>
        </div>

        <div className="panel flat">
          <div className="panel-row"><b>Screens ({s.screens.length})</b><span className="grow" /><button className="btn sm" onClick={() => set({ screens: [...s.screens, { id: `Screen${s.screens.length + 1}`, title: "New screen", description: "", kind: "custom", entity: null, in_bottom_nav: false, icon: "Star", layout: "" }] })}><Plus />Add screen</button></div>
          <table className="t">
            <thead><tr><th>Title</th><th>Type of screen</th><th>Shows data</th><th>Icon</th><th title="Shown in the bottom bar">In bottom bar</th><th>What's on it</th><th /></tr></thead>
            <tbody>
              {s.screens.map((sc, i) => (
                <tr key={i} onClick={() => setPreview(sc.id)} style={{ background: preview === sc.id ? "var(--hover)" : undefined }}>
                  <td><input className="input" value={sc.title} onChange={(e) => setScreen(i, { title: e.target.value })} /><div className="small faint mono">{sc.id}Screen</div></td>
                  <td><select className="select" value={sc.kind} onChange={(e) => setScreen(i, { kind: e.target.value })}>{KINDS.map(([k, l]) => <option key={k} value={k}>{l}</option>)}</select></td>
                  <td><select className="select" value={sc.entity ?? ""} onChange={(e) => setScreen(i, { entity: e.target.value || null })}><option value="">—</option>{entityNames.map((n) => <option key={n}>{n}</option>)}</select></td>
                  <td><select className="select" value={sc.icon} onChange={(e) => setScreen(i, { icon: e.target.value })}>{ICONS.map((k) => <option key={k}>{k}</option>)}</select></td>
                  <td><input type="checkbox" checked={sc.in_bottom_nav} onChange={(e) => setScreen(i, { in_bottom_nav: e.target.checked })} /></td>
                  <td><input className="input" value={sc.description} onChange={(e) => setScreen(i, { description: e.target.value })} /></td>
                  <td><button className="icon-btn" onClick={(e) => { e.stopPropagation(); set({ screens: s.screens.filter((_, j) => j !== i) }); }}><Trash2 /></button></td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>

        <div className="panel">
          <h3>Information the app stores<span className="right"><button className="btn sm" onClick={() => set({ entities: [...s.entities, { name: `Item${s.entities.length + 1}`, fields: [{ name: "title", type: "String", required: true, label: "Title" }] }] })}><Plus />Add entity</button></span></h3>
          {s.entities.length === 0 && <div className="small muted">No stored data.</div>}
          <div className="grid g2">
            {s.entities.map((e, i) => (
              <div key={i} className="panel" style={{ background: "var(--bg2)" }}>
                <div className="row" style={{ marginBottom: 8 }}>
                  <input className="input mono" value={e.name} onChange={(ev) => setEntity(i, { ...e, name: ev.target.value })} />
                  <button className="icon-btn" onClick={() => set({ entities: s.entities.filter((_, j) => j !== i) })}><Trash2 /></button>
                </div>
                {e.fields.map((f, k) => (
                  <div key={k} style={{ marginBottom: 4 }}>
                  <div className="row">
                    <input className="input mono" value={f.name} onChange={(ev) => setEntity(i, { ...e, fields: e.fields.map((x, j) => j === k ? { ...x, name: ev.target.value } : x) })} />
                    <select className="select" style={{ width: 110 }} value={f.type} onChange={(ev) => setEntity(i, { ...e, fields: e.fields.map((x, j) => j === k ? { ...x, type: ev.target.value } : x) })}>{TYPES.map((t) => <option key={t}>{t}</option>)}</select>
                    <label className="check small" title="required"><input type="checkbox" checked={f.required} onChange={(ev) => setEntity(i, { ...e, fields: e.fields.map((x, j) => j === k ? { ...x, required: ev.target.checked } : x) })} />req.</label>
                    <button className="icon-btn" onClick={() => setEntity(i, { ...e, fields: e.fields.filter((_, j) => j !== k) })}><Trash2 /></button>
                  </div>
                  {f.type === "Choice" && (
                    <input className="input small" placeholder="Options, separated by commas (e.g. Low, Medium, High)"
                      value={(f.options ?? []).join(", ")}
                      onChange={(ev) => setEntity(i, { ...e, fields: e.fields.map((x, j) => j === k ? { ...x, options: ev.target.value.split(",").map((o) => o.trimStart()) } : x) })} />
                  )}
                  {f.type === "Relation" && (
                    <select className="select small" value={f.target ?? ""}
                      onChange={(ev) => setEntity(i, { ...e, fields: e.fields.map((x, j) => j === k ? { ...x, target: ev.target.value } : x) })}>
                      <option value="">Points to…</option>
                      {s.entities.filter((o) => o.name !== e.name).map((o) => <option key={o.name} value={o.name}>{o.name}</option>)}
                    </select>
                  )}
                  </div>
                ))}
                <button className="btn sm ghost" onClick={() => setEntity(i, { ...e, fields: [...e.fields, { name: `field${e.fields.length + 1}`, type: "String", required: false, label: "" }] })}><Plus />Field</button>
              </div>
            ))}
          </div>
        </div>

        <div className="panel">
          <h3>Technical details</h3>
          <div className="small muted">{s.architecture}</div>
          {s.tech && (
            <details style={{ marginTop: 10 }}>
              <summary className="small" style={{ cursor: "pointer" }}>Configuration (now with the real number of main screens: {s.screens.filter((x) => x.in_bottom_nav).length})</summary>
              <div style={{ marginTop: 10 }}>
                <ConfigStudio value={s.tech} targetSdk={s.target_sdk} mainScreens={s.screens.filter((x) => x.in_bottom_nav).length}
                  onChange={(t) => set({ tech: t, min_sdk: t.min_sdk, design: { ...s.design, navigation: t.navigation as any } })} />
              </div>
            </details>
          )}
          <div className="row wrap" style={{ marginTop: 8 }}>
            <span className="badge">minSdk {s.min_sdk}</span><span className="badge">targetSdk {s.target_sdk}</span><span className="badge">start: {s.start_screen}</span>
            {s.permissions.map((p) => <span key={p} className="badge">{p.replace("android.permission.", "")}</span>)}
          </div>
          {s.external_integrations.length > 0 && <div className="small" style={{ color: "var(--warn)", marginTop: 8 }}>Needs online services that will not be implemented (apps work offline): {s.external_integrations.join(", ")}</div>}
        </div>
      </div>

      <div style={{ position: "sticky", top: 20 }} className="col">
        <div className="row"><select className="select" value={preview} onChange={(e) => setPreview(e.target.value)}>{s.screens.map((x) => <option key={x.id} value={x.id}>{x.title}</option>)}</select>
          <div className="seg"><button className={!dark ? "on" : ""} onClick={() => setDark(false)}>Light</button><button className={dark ? "on" : ""} onClick={() => setDark(true)}>Dark</button></div></div>
        <div style={{ display: "flex", justifyContent: "center" }}><PhoneMockup spec={s} screenId={preview} dark={dark} /></div>
      </div>
    </div>
  );
}

