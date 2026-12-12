import { useEffect, useState } from "react";
import { FolderOpen, PlusCircle, Search, Trash2 } from "lucide-react";
import { api, errorText } from "../lib/api";
import { when } from "../lib/format";
import type { ProjectRow } from "../lib/types";
import type { Nav } from "../App";
import { AppIcon, Empty, Modal, Spinner, StatusBadge, useToast } from "../components/ui";

export default function Apps({ nav }: { nav: Nav }) {
  const toast = useToast();
  const [list, setList] = useState<ProjectRow[] | null>(null);
  const [q, setQ] = useState("");
  const [del, setDel] = useState<ProjectRow | null>(null);
  const [delFiles, setDelFiles] = useState(false);
  const load = () => api.listProjects().then(setList).catch((e) => toast(errorText(e), "err"));
  useEffect(() => { load(); }, []);

  const shown = (list ?? []).filter((p) => !q || `${p.name} ${p.package} ${p.description}`.toLowerCase().includes(q.toLowerCase()));
  return (
    <div className="page">
      <div className="page-head">
        <div><h1>My Applications</h1><p>Every generated app, with its source project, history and APKs.</p></div>
        <button className="btn primary" onClick={() => nav({ name: "create" })}><PlusCircle />New Android App</button>
      </div>
      <div className="row" style={{ marginBottom: 14 }}>
        <div className="row grow" style={{ position: "relative" }}><Search size={16} style={{ position: "absolute", left: 10, color: "var(--faint)" }} /><input className="input" style={{ paddingLeft: 32 }} placeholder="Search apps" value={q} onChange={(e) => setQ(e.target.value)} /></div>
      </div>
      {!list && <Spinner />}
      {list && shown.length === 0 && <div className="panel"><Empty title={list.length ? "No matches" : "No applications yet"}>Create one from a description or start from a template.</Empty></div>}
      <div className="grid g3">
        {shown.map((p) => (
          <div key={p.id} className="panel card-click" onClick={() => nav({ name: "app", id: p.id })}>
            <div className="row" style={{ alignItems: "flex-start" }}>
              <AppIcon name={p.name} color={p.icon_color} />
              <div className="grow"><div style={{ fontWeight: 600 }} className="truncate">{p.name}</div><div className="mono small faint truncate">{p.package}</div></div>
              <StatusBadge status={p.status} />
            </div>
            <div className="small muted" style={{ margin: "10px 0", minHeight: 38, display: "-webkit-box", WebkitLineClamp: 2, WebkitBoxOrient: "vertical", overflow: "hidden" }}>{p.description || p.prompt}</div>
            <div className="row small faint">
              <span>Updated {when(p.updated)}</span><span className="grow" />
              {p.last_apk && <button className="icon-btn" title="Show APK" onClick={(e) => { e.stopPropagation(); api.reveal(p.last_apk!).catch((er) => toast(errorText(er), "err")); }}><FolderOpen /></button>}
              <button className="icon-btn" title="Remove" onClick={(e) => { e.stopPropagation(); setDel(p); setDelFiles(false); }}><Trash2 /></button>
            </div>
          </div>
        ))}
      </div>
      {del && (
        <Modal title={`Remove ${del.name}?`} onClose={() => setDel(null)} footer={<>
          <button className="btn" onClick={() => setDel(null)}>Cancel</button>
          <button className="btn danger" onClick={async () => {
            try { await api.deleteProject(del.id, delFiles); toast("Removed", "ok"); setDel(null); load(); } catch (e) { toast(errorText(e), "err"); }
          }}><Trash2 />Remove</button></>}>
          <p>The app is removed from the list. Its APKs in the builds folder are always kept.</p>
          <label className="check"><input type="checkbox" checked={delFiles} onChange={(e) => setDelFiles(e.target.checked)} />Also delete the source project folder <span className="mono small">{del.path}</span> (cannot be undone)</label>
        </Modal>
      )}
    </div>
  );
}
