import { useEffect, useState } from "react";
import { FolderOpen } from "lucide-react";
import { api, errorText } from "../lib/api";
import { bytes, duration, when } from "../lib/format";
import type { BuildRow } from "../lib/types";
import type { Nav } from "../App";
import { Empty, Modal, Spinner, StatusBadge, useToast } from "../components/ui";
import { Console } from "../components/Pipeline";

export default function BuildHistory({ nav }: { nav: Nav }) {
  const toast = useToast();
  const [rows, setRows] = useState<BuildRow[] | null>(null);
  const [filter, setFilter] = useState("all");
  const [log, setLog] = useState<string | null>(null);
  const [detail, setDetail] = useState<BuildRow | null>(null);
  useEffect(() => { api.listBuilds().then(setRows).catch((e) => toast(errorText(e), "err")); }, []);
  const shown = (rows ?? []).filter((r) => filter === "all" || r.status === filter);
  return (
    <div className="page">
      <div className="page-head">
        <div><h1>Build History</h1><p>Every Gradle build, its validation result and its APK.</p></div>
        <div className="seg">{[["all", "All"], ["SUCCESS", "Successful"], ["FAILED", "Failed"]].map(([k, l]) => <button key={k} className={filter === k ? "on" : ""} onClick={() => setFilter(k)}>{l}</button>)}</div>
      </div>
      {!rows && <Spinner />}
      {rows && shown.length === 0 && <div className="panel"><Empty title="No builds" /></div>}
      {shown.length > 0 && (
        <div className="panel flat">
          <table className="t">
            <thead><tr><th>App</th><th>Started</th><th>Type</th><th>Status</th><th>Duration</th><th>Attempts</th><th>Output</th><th /></tr></thead>
            <tbody>{shown.map((b) => (
              <tr key={b.id} className="click" onClick={() => setDetail(b)}>
                <td><a href="#" onClick={(e) => { e.preventDefault(); e.stopPropagation(); nav({ name: "app", id: b.project_id }); }}>{b.project_name}</a></td>
                <td>{when(b.started)}</td><td>{b.build_type}</td><td><StatusBadge status={b.status} /></td><td>{duration(b.duration_ms)}</td><td>{b.attempts}</td>
                <td className="mono small">{b.apk_path ? `${b.apk_path.split("/").pop()} (${bytes(b.apk_size)})` : "—"}</td>
                <td>{b.apk_path && <button className="icon-btn" onClick={(e) => { e.stopPropagation(); api.reveal(b.apk_path!).catch((er) => toast(errorText(er), "err")); }}><FolderOpen /></button>}</td>
              </tr>
            ))}</tbody>
          </table>
        </div>
      )}
      {detail && (
        <Modal wide title={`${detail.project_name} · ${detail.build_type} · ${new Date(detail.started).toLocaleString()}`} onClose={() => setDetail(null)}>
          <div className="row" style={{ marginBottom: 10 }}><StatusBadge status={detail.status} /><span className="muted small" style={{ whiteSpace: "pre-wrap" }}>{detail.message}</span></div>
          {detail.validation?.checks && (
            <div className="panel" style={{ marginBottom: 10 }}>
              {detail.validation.checks.map((c: any, i: number) => <div key={i} className="row small" style={{ padding: "3px 0" }}><span className={`badge ${c.status === "passed" ? "ok" : c.status === "failed" ? "bad" : ""}`}>{c.status}</span><span>{c.name}</span><span className="faint truncate">{c.detail}</span></div>)}
            </div>
          )}
          {detail.log_path && <button className="btn sm" onClick={() => api.readText(detail.log_path!).then(setLog).catch((e) => toast(errorText(e), "err"))}>Show build log</button>}
        </Modal>
      )}
      {log !== null && <Modal wide title="Build log" onClose={() => setLog(null)}><Console lines={log.split("\n")} height="65vh" follow={false} /></Modal>}
    </div>
  );
}
