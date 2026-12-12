import { lazy, Suspense, useCallback, useEffect, useState } from "react";
import { Boxes, Cpu, History, LayoutDashboard, LayoutTemplate, Palette, PlusCircle, Settings as SettingsIcon, Smartphone } from "lucide-react";
import { api } from "./lib/api";
import type { Page, Settings } from "./lib/types";
import { Spinner } from "./components/ui";
import Dashboard from "./pages/Dashboard";
import Create from "./pages/Create";
import Apps from "./pages/Apps";
import Models from "./pages/Models";
import BuildHistory from "./pages/BuildHistory";
import Templates from "./pages/Templates";
import SettingsPage from "./pages/Settings";
import Result from "./pages/Result";

// The editor and designer pull in Monaco; load them on demand.
const Workspace = lazy(() => import("./pages/Workspace"));
const DesignStudio = lazy(() => import("./pages/DesignStudio"));

export type Nav = (p: Page) => void;

const NAV: { id: Page["name"]; label: string; icon: JSX.Element }[] = [
  { id: "dashboard", label: "Dashboard", icon: <LayoutDashboard /> },
  { id: "create", label: "Create Android App", icon: <PlusCircle /> },
  { id: "apps", label: "My Applications", icon: <Smartphone /> },
  { id: "models", label: "AI Models", icon: <Cpu /> },
  { id: "design", label: "Design Studio", icon: <Palette /> },
  { id: "history", label: "Build History", icon: <History /> },
  { id: "templates", label: "Templates", icon: <LayoutTemplate /> },
  { id: "settings", label: "Settings", icon: <SettingsIcon /> },
];

export default function App() {
  const [page, setPage] = useState<Page>({ name: "dashboard" });
  const [settings, setSettings] = useState<Settings | null>(null);

  const reloadSettings = useCallback(() => { api.getSettings().then(setSettings).catch(() => {}); }, []);
  useEffect(reloadSettings, [reloadSettings]);
  useEffect(() => {
    const root = document.documentElement;
    const light = settings?.theme === "light" || (settings?.theme === "system" && window.matchMedia("(prefers-color-scheme: light)").matches);
    root.classList.toggle("light", !!light);
  }, [settings?.theme]);

  const nav: Nav = (p) => { setPage(p); document.querySelector(".main")?.scrollTo(0, 0); };
  const active = page.name === "app" ? "apps" : page.name === "result" ? "create" : page.name;

  return (
    <div className="app">
      <aside className="sidebar">
        <div className="brand"><img src="/icon.svg" alt="" /><div>Local Android Studio<small>APK factory · local AI</small></div></div>
        {NAV.map((n) => (
          <button key={n.id} className={`nav-item ${active === n.id ? "active" : ""} ${n.id === "create" ? "primary" : ""}`} onClick={() => nav({ name: n.id } as Page)}>
            {n.icon}{n.label}
          </button>
        ))}
        <div className="spacer" />
        <div className="model-pill" onClick={() => nav({ name: "models" })} title="Active AI model">
          <span className="row"><Boxes size={14} /> Active model</span>
          <b>{settings?.model || "none selected"}</b>
          <span className="faint">{settings?.provider}</span>
        </div>
      </aside>
      <main className="main">
        <Suspense fallback={<div className="page"><Spinner /></div>}>
          {page.name === "dashboard" && <Dashboard nav={nav} />}
          {page.name === "create" && <Create nav={nav} settings={settings} initialSpec={page.templateSpec} />}
          {page.name === "apps" && <Apps nav={nav} />}
          {page.name === "app" && <Workspace nav={nav} id={page.id} initialTab={page.tab} settings={settings} />}
          {page.name === "models" && <Models settings={settings} onChange={setSettings} />}
          {page.name === "design" && <DesignStudio nav={nav} projectId={page.projectId} screen={page.screen} />}
          {page.name === "history" && <BuildHistory nav={nav} />}
          {page.name === "templates" && <Templates nav={nav} />}
          {page.name === "settings" && <SettingsPage settings={settings} onSaved={setSettings} />}
          {page.name === "result" && <Result nav={nav} report={page.report} />}
        </Suspense>
      </main>
    </div>
  );
}
