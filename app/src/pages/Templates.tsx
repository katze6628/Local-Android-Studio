import { useEffect, useState } from "react";
import { Hammer, Square, Wand2 } from "lucide-react";
import { api, errorText } from "../lib/api";
import { slugPackage } from "../lib/format";
import { useJob } from "../lib/useJob";
import type { AppSpec, TechConfig, TemplateInfo } from "../lib/types";
import type { Nav } from "../App";
import { Modal, Spinner, useToast } from "../components/ui";
import { BuildProgress } from "../components/Pipeline";
import { PhoneMockup } from "../components/PhoneMockup";
import ConfigStudio from "../components/ConfigStudio";

export default function Templates({ nav }: { nav: Nav }) {
  const toast = useToast();
  const [list, setList] = useState<TemplateInfo[] | null>(null);
  const [sel, setSel] = useState<TemplateInfo | null>(null);
  const [spec, setSpec] = useState<AppSpec | null>(null);
  const [name, setName] = useState("");
  const [pkg, setPkg] = useState("");
  const [job, setJob] = useState<string | null>(null);
  const [tech, setTech] = useState<TechConfig | null>(null);
  const [techOk, setTechOk] = useState(true);
  const st = useJob(job);
  useEffect(() => { api.listTemplates().then(setList).catch((e) => toast(errorText(e), "err")); }, []);
  useEffect(() => {
    if (!sel) { setSpec(null); return; }
    api.templateSpec(sel.id, name, pkg).then(setSpec).catch(() => setSpec(null));
  }, [sel, name, pkg]);
  useEffect(() => {
    if (!sel) { setTech(null); return; }
    // some templates (e.g. Secure Notes) ship with a stronger security configuration
    api.templateTech(sel.id).then((t) => setTech(t ? { ...t, mode: "advanced", design: "custom" } : null)).catch(() => setTech(null));
  }, [sel]);
  useEffect(() => {
    if (!st.result) return;
    if (st.result.status === "ok") nav({ name: "result", report: st.result.data });
    else if (st.result.status !== "cancelled") toast(st.result.message, "err");
    setJob(null);
  }, [st.result]);

  if (job) {
    return (
      <div className="page">
        <div className="page-head"><div><h1>Building {name || sel?.name}</h1><p>Template apps are generated without AI and compiled into a real APK.</p></div><button className="btn danger" onClick={() => api.cancelJob(job)}><Square />Cancel</button></div>
        <BuildProgress job={st} />
      </div>
    );
  }
  return (
    <div className="page">
      <div className="page-head"><div><h1>Templates</h1><p>Real, working starter apps. They build without AI and can then be changed in plain language.</p></div></div>
      {!list && <Spinner />}
      <div className="grid g3">
        {list?.map((t) => (
          <div key={t.id} className="panel card-click" onClick={() => { setSel(t); setName(t.name); setPkg(slugPackage(t.name)); }}>
            <div className="row"><div className="app-icon" style={{ background: t.primary }}>{t.name[0]}</div><div className="grow"><b>{t.name}</b><div className="small faint">{t.category} · {t.style}</div></div></div>
            <p className="small muted" style={{ minHeight: 40 }}>{t.description}</p>
            <div className="row wrap">{t.screens.slice(0, 5).map((s) => <span key={s} className="badge">{s}</span>)}</div>
          </div>
        ))}
      </div>
      {sel && (
        <Modal wide title={sel.name} onClose={() => setSel(null)} footer={<>
          <button className="btn" onClick={() => spec && nav({ name: "create", templateSpec: spec })}><Wand2 />Customize the specification first</button>
          <button className="btn primary" disabled={!techOk} onClick={async () => { try { setJob(await api.createFromTemplate(sel.id, name, pkg, tech && tech.mode === "advanced" ? tech : null)); setSel(null); } catch (e) { toast(errorText(e), "err"); } }}><Hammer />Build APK now</button>
        </>}>
          <div className="grid" style={{ gridTemplateColumns: "minmax(0,1fr) 320px" }}>
            <div className="col">
              <p className="muted">{sel.description}</p>
              <div className="field"><label>App name</label><input className="input" value={name} onChange={(e) => { setName(e.target.value); setPkg(slugPackage(e.target.value)); }} /></div>
              <div className="field"><label>Package name</label><input className="input mono" value={pkg} onChange={(e) => setPkg(e.target.value)} /></div>
              {spec && <div className="small muted">{spec.screens.length} screens · {spec.entities.length} data entities ({spec.entities.map((e) => e.name).join(", ")}) · style {spec.design.style}</div>}
              <details>
                <summary style={{ cursor: "pointer" }}>App Configuration Studio{tech ? ` — ${tech.mode === "beginner" ? "recommended settings" : "custom settings"}` : ""}</summary>
                <div style={{ marginTop: 10 }}>
                  {/* the template keeps its own design style ("custom") */}
                  <ConfigStudio value={tech} onChange={(t) => setTech({ ...t, design: "custom" })} onValidity={setTechOk}
                    mainScreens={spec ? spec.screens.filter((x) => x.in_bottom_nav).length : 0} targetSdk={spec?.target_sdk ?? 35} />
                </div>
              </details>
              <p className="small faint">“Customize the specification first” opens the spec review where you can change screens, data and colors; the app is then generated with AI.</p>
            </div>
            {spec && <PhoneMockup spec={tech ? { ...spec, design: { ...spec.design, navigation: tech.navigation as any } } : spec} screenId={spec.start_screen} />}
          </div>
        </Modal>
      )}
    </div>
  );
}
