import { useEffect, useState } from "react";
import { Square } from "lucide-react";
import { api, errorText } from "../lib/api";
import { useJob } from "../lib/useJob";
import type { BuildReport } from "../lib/types";
import type { Nav } from "../App";
import { ApkResult } from "../components/ApkResult";
import { Console, StageList } from "../components/Pipeline";
import { useToast } from "../components/ui";

/** The dedicated APK delivery screen (also used after a rebuild). */
export default function Result({ nav, report: initial }: { nav: Nav; report: BuildReport }) {
  const toast = useToast();
  const [report, setReport] = useState(initial);
  const [job, setJob] = useState<string | null>(null);
  const st = useJob(job);
  const [color, setColor] = useState("");

  useEffect(() => { api.getProject(report.project_id).then((p) => setColor(p.project.icon_color)).catch(() => {}); }, [report.project_id]);
  useEffect(() => {
    if (!st.result) return;
    if (st.result.status === "ok") { setReport(st.result.data); setJob(null); }
    else { toast(st.result.message, "err"); setJob(null); }
  }, [st.result]);

  const rebuild = async () => {
    try { setJob(await api.startBuild(report.project_id, report.delivery?.build_type ?? "debug")); } catch (e) { toast(errorText(e), "err"); }
  };

  if (job) {
    return (
      <div className="page">
        <div className="page-head"><div><h1>Rebuilding</h1></div><button className="btn danger" onClick={() => api.cancelJob(job)}><Square />Cancel</button></div>
        <div className="grid" style={{ gridTemplateColumns: "300px minmax(0,1fr)" }}>
          <div className="panel"><StageList job={st} only={["build", "fix", "apk", "delivery"]} /></div>
          <Console lines={st.log} height={560} />
        </div>
      </div>
    );
  }
  return (
    <div className="page">
      <div className="page-head"><div><h1>{report.status === "SUCCESS" ? "Your APK is ready" : "Generation finished without an APK"}</h1><p className="mono small">{report.project_dir}</p></div></div>
      <ApkResult report={report} color={color} onRebuild={rebuild} onEdit={() => nav({ name: "app", id: report.project_id })} />
    </div>
  );
}
