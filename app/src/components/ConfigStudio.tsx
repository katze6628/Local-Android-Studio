// App Configuration Studio: choose how the app is built technically, before it is generated.
// Beginner Mode picks proven settings automatically; Advanced Mode gives full control. Every option shows its
// pros and cons; options that the generator does not implement yet are visible but cannot be selected.
import { useEffect, useMemo, useState } from "react";
import { AlertTriangle, Check, CheckCircle2, Info, Save, Sparkles, Trash2, XCircle, SlidersHorizontal, Lock } from "lucide-react";
import { api, errorText } from "../lib/api";
import { ANDROID_VERSIONS } from "../lib/format";
import type { TechCatalog, TechCategory, TechConfig, TechIssue, TechOption, TechProfile } from "../lib/types";
import { Modal, useToast } from "./ui";

type Props = {
  value: TechConfig | null;
  onChange: (c: TechConfig) => void;
  /** Number of main screens if known (0 = not known yet). */
  mainScreens?: number;
  targetSdk?: number;
  /** Reports whether the configuration can be used (no errors). */
  onValidity?: (ok: boolean) => void;
};

const BOOL_KEYS = ["unit_tests", "ui_tests", "offline", "api", "multilingual", "dark_mode",
  "encrypt_data", "no_backup", "no_network", "wipe_button", "privacy_report",
  "block_screenshots", "hardened", "incognito_keyboard", "wipe_after_failures", "duress_pin"] as const;

function minSdkProsCons(api: number): { pros: string[]; cons: string[] } {
  if (api <= 24) return { pros: ["Installs on almost every Android phone still in use"], cons: ["Some newer Android features need a fallback"] };
  if (api <= 28) return { pros: ["Still covers the large majority of phones", "Fewer old-version workarounds"], cons: ["Excludes phones older than Android " + (ANDROID_VERSIONS.find(([a]) => a === api)?.[1] ?? api)] };
  return { pros: ["Newest platform features available everywhere"], cons: ["Excludes many older phones that are still used"] };
}

export default function ConfigStudio({ value, onChange, mainScreens = 0, targetSdk = 35, onValidity }: Props) {
  const toast = useToast();
  const [catalog, setCatalog] = useState<TechCatalog | null>(null);
  const [profiles, setProfiles] = useState<TechProfile[]>([]);
  const [issues, setIssues] = useState<TechIssue[]>([]);
  const [summary, setSummary] = useState("");
  const [reasons, setReasons] = useState<string[]>([]);
  const [saving, setSaving] = useState(false);
  const [profileName, setProfileName] = useState("");
  const [profileDesc, setProfileDesc] = useState("");
  const [manage, setManage] = useState(false);

  const reloadProfiles = () => api.techProfiles().then(setProfiles).catch(() => {});
  useEffect(() => { api.techCatalog().then(setCatalog).catch((e) => toast(errorText(e), "err")); reloadProfiles(); }, []);

  // Beginner Mode: always the recommended configuration (with reasons).
  useEffect(() => {
    if (!catalog) return;
    if (!value) { api.techBeginner(mainScreens).then((r) => { onChange(r.config); setReasons(r.reasons); }); return; }
    if (value.mode === "beginner") {
      api.techBeginner(mainScreens).then((r) => {
        setReasons(r.reasons);
        // the design follows the style chosen above, also in Beginner Mode
        const next = { ...r.config, design: value.design };
        if (JSON.stringify(next) !== JSON.stringify(value)) onChange(next);
      });
    }
  }, [catalog, value?.mode, mainScreens]);

  // Live compatibility check
  useEffect(() => {
    if (!value) return;
    const t = setTimeout(() => {
      api.techCheck(value, mainScreens, targetSdk).then((r) => { setIssues(r.issues); setSummary(r.summary); onValidity?.(r.ok); }).catch(() => {});
    }, 120);
    return () => clearTimeout(t);
  }, [value, mainScreens, targetSdk]);

  const allProfiles = useMemo(() => [...(catalog?.builtin_profiles ?? []), ...profiles], [catalog, profiles]);
  if (!catalog || !value) return <div className="hint">Loading configuration options…</div>;

  const set = (patch: Partial<TechConfig>) => onChange({ ...value, ...patch, mode: "advanced" });
  const fieldIssues = (key: string) => issues.filter((i) => i.fields.includes(key));
  const errors = issues.filter((i) => i.level === "error");

  const applyProfile = (id: string) => {
    const p = allProfiles.find((x) => x.id === id);
    if (!p) return;
    onChange({ ...p.config, mode: p.id === "builtin:Recommended" ? "beginner" : "advanced" });
    toast(`Profile “${p.name}” loaded`, "ok");
  };
  const saveProfile = async () => {
    try {
      await api.techProfileSave(profileName, profileDesc, value);
      toast(`Saved profile “${profileName.trim()}”`, "ok");
      setSaving(false); setProfileName(""); setProfileDesc("");
      reloadProfiles();
    } catch (e) { toast(errorText(e), "err"); }
  };

  return (
    <div className="studio">
      <div className="studio-head">
        <div className="seg">
          <button className={value.mode === "beginner" ? "on" : ""} onClick={() => onChange({ ...catalog.recommended, design: value.design, mode: "beginner" })}><Sparkles size={14} /> Beginner</button>
          <button className={value.mode === "advanced" ? "on" : ""} onClick={() => onChange({ ...value, mode: "advanced" })}><SlidersHorizontal size={14} /> Advanced</button>
        </div>
        <span className="hint">{value.mode === "beginner" ? "I choose proven settings for you." : "You decide every technical detail."}</span>
        <span className="grow" />
        <select className="select" style={{ width: 230 }} value="" onChange={(e) => applyProfile(e.target.value)}>
          <option value="">Load a profile…</option>
          <optgroup label="Built-in">{catalog.builtin_profiles.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</optgroup>
          {profiles.length > 0 && <optgroup label="Your profiles">{profiles.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</optgroup>}
        </select>
        <button className="btn sm" disabled={errors.length > 0} title={errors.length ? "Fix the errors first" : ""} onClick={() => setSaving(true)}><Save />Save as profile</button>
        {profiles.length > 0 && <button className="btn sm ghost" onClick={() => setManage(true)}>Manage</button>}
      </div>

      <IssueList issues={issues} />

      {value.mode === "beginner" ? (
        <div className="plain-box" style={{ marginTop: 12 }}>
          <h2><Sparkles size={16} /> Chosen for you</h2>
          <ul className="studio-reasons">{reasons.map((r) => <li key={r}><Check size={14} />{r}</li>)}</ul>
          <p className="hint" style={{ marginTop: 8 }}>{summary}</p>
          <button className="btn sm" onClick={() => onChange({ ...value, mode: "advanced" })}><SlidersHorizontal />Change details in Advanced Mode</button>
        </div>
      ) : (
        <div className="col" style={{ gap: 18, marginTop: 12 }}>
          {catalog.categories.map((cat) => (
            <CategoryBlock key={cat.key} cat={cat} value={value} set={set} issues={fieldIssues}
              minRange={catalog.min_sdk_range} targetSdk={targetSdk} />
          ))}
          <div className="hint">Summary: {summary}</div>
        </div>
      )}

      {saving && (
        <Modal title="Save configuration profile" onClose={() => setSaving(false)}
          footer={<><button className="btn" onClick={() => setSaving(false)}>Cancel</button><button className="btn primary" disabled={!profileName.trim()} onClick={saveProfile}><Save />Save</button></>}>
          <div className="col" style={{ gap: 10 }}>
            <div className="field"><label>Name</label><input className="input" autoFocus maxLength={60} value={profileName} onChange={(e) => setProfileName(e.target.value)} placeholder="e.g. My MVVM apps" /></div>
            <div className="field"><label>Description (optional)</label><input className="input" value={profileDesc} onChange={(e) => setProfileDesc(e.target.value)} /></div>
            <div className="hint">{summary}</div>
            <div className="hint">A profile with the same name is replaced.</div>
          </div>
        </Modal>
      )}
      {manage && (
        <Modal title="Your configuration profiles" onClose={() => setManage(false)}>
          <div className="col" style={{ gap: 8 }}>
            {profiles.map((p) => (
              <div key={p.id} className="row" style={{ justifyContent: "space-between" }}>
                <div><div style={{ fontWeight: 600 }}>{p.name}</div><div className="hint">{p.description}</div></div>
                <div className="row">
                  <button className="btn sm" onClick={() => { applyProfile(p.id); setManage(false); }}>Use</button>
                  <button className="icon-btn" aria-label="Delete" onClick={async () => { await api.techProfileDelete(p.id); reloadProfiles(); }}><Trash2 /></button>
                </div>
              </div>
            ))}
          </div>
        </Modal>
      )}
    </div>
  );
}

function IssueList({ issues }: { issues: TechIssue[] }) {
  if (issues.length === 0) return <div className="studio-ok"><CheckCircle2 size={15} /> All selected technologies work together.</div>;
  return (
    <div className="col" style={{ gap: 6, marginTop: 10 }}>
      {issues.map((i, k) => (
        <div key={k} className={`studio-issue ${i.level}`}>
          {i.level === "error" ? <XCircle size={15} /> : i.level === "warning" ? <AlertTriangle size={15} /> : <Info size={15} />}
          <span>{i.message}</span>
        </div>
      ))}
    </div>
  );
}

function CategoryBlock({ cat, value, set, issues, minRange, targetSdk }: {
  cat: TechCategory; value: TechConfig; set: (p: Partial<TechConfig>) => void; issues: (k: string) => TechIssue[];
  minRange: [number, number]; targetSdk: number;
}) {
  if (cat.kind === "number") {
    const pc = minSdkProsCons(value.min_sdk);
    const bad = issues("min_sdk").some((i) => i.level === "error");
    return (
      <section>
        <h3 className="studio-cat">{cat.label}<span className="hint"> — {cat.help}</span></h3>
        <div className={`studio-card selected ${bad ? "has-error" : ""}`} style={{ maxWidth: 520 }}>
          <select className="select" value={value.min_sdk} onChange={(e) => set({ min_sdk: +e.target.value })}>
            {ANDROID_VERSIONS.filter(([a]) => a >= minRange[0] && a <= Math.min(minRange[1], targetSdk)).map(([a, n]) => <option key={a} value={a}>Android {n} (API {a})</option>)}
          </select>
          <ProsCons pros={pc.pros} cons={pc.cons} />
        </div>
      </section>
    );
  }
  const selected = (o: TechOption) => cat.kind === "many" ? Boolean((value as any)[o.id]) : (value as any)[cat.key] === o.id;
  const choose = (o: TechOption) => {
    if (o.status !== "available") return;
    if (cat.kind === "many") {
      if (!(BOOL_KEYS as readonly string[]).includes(o.id)) return;
      set({ [o.id]: !(value as any)[o.id] } as Partial<TechConfig>);
    } else set({ [cat.key]: o.id } as Partial<TechConfig>);
  };
  return (
    <section>
      <h3 className="studio-cat">{cat.label}<span className="hint"> — {cat.help}{cat.kind === "many" ? " (switch on what you want)" : ""}</span></h3>
      <div className="studio-grid">
        {cat.options.map((o) => {
          const sel = selected(o);
          const planned = o.status !== "available";
          const err = issues(cat.kind === "many" ? o.id : cat.key).some((i) => i.level === "error") && sel;
          return (
            <button key={o.id} type="button" className={`studio-card ${sel ? "selected" : ""} ${planned ? "planned" : ""} ${err ? "has-error" : ""}`}
              onClick={() => choose(o)} aria-pressed={sel} aria-disabled={planned} title={planned ? "Not implemented yet — cannot be selected" : ""}>
              <div className="row" style={{ justifyContent: "space-between", width: "100%" }}>
                <span className="studio-label">{cat.kind === "many" && <input type="checkbox" readOnly checked={sel} disabled={planned} tabIndex={-1} />} {o.label}</span>
                {planned ? <span className="badge"><Lock size={11} />Not available yet</span> : sel ? <span className="badge ok"><Check size={11} />Selected</span> : <span className="badge">Available</span>}
              </div>
              <div className="studio-summary">{o.summary}</div>
              <ProsCons pros={o.pros} cons={o.cons} />
            </button>
          );
        })}
      </div>
    </section>
  );
}

function ProsCons({ pros, cons }: { pros: string[]; cons: string[] }) {
  return (
    <div className="studio-pc">
      <ul className="pros"><li className="studio-pc-h">Pros</li>{pros.map((p) => <li key={p}><span>+</span>{p}</li>)}</ul>
      <ul className="cons"><li className="studio-pc-h">Cons</li>{cons.map((c) => <li key={c}><span>–</span>{c}</li>)}</ul>
    </div>
  );
}
