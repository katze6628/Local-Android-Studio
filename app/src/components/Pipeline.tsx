import { useEffect, useRef, useState } from "react";
import { CheckCircle2, Circle, CircleDashed, Loader2, XCircle } from "lucide-react";
import type { JobState } from "../lib/useJob";

export const STAGES: [string, string][] = [
  ["analysis", "Prompt analysis"],
  ["specification", "Application specification"],
  ["design", "Application design"],
  ["project", "Project generation"],
  ["implementation", "Implementation"],
  ["validation", "Code validation"],
  ["build", "Android compilation"],
  ["fix", "Automatic error correction"],
  ["apk", "APK validation"],
  ["delivery", "Delivery"],
];

function Icon({ status }: { status: string }) {
  if (status === "ok") return <CheckCircle2 />;
  if (status === "failed") return <XCircle />;
  if (status === "running") return <Loader2 className="spin" />;
  if (status === "skipped") return <CircleDashed />;
  return <Circle />;
}

export function StageList({ job, only }: { job: JobState; only?: string[] }) {
  const list = only ? STAGES.filter(([id]) => only.includes(id)) : STAGES;
  return (
    <div className="stages">
      {list.map(([id, label]) => {
        const st = job.stages[id];
        const status = st?.status ?? "pending";
        if (id === "validation" && !st) return null;
        if (id === "fix" && !st) return null;
        return (
          <div key={id} className={`stage ${status}`}>
            <div className="ic"><Icon status={status} /></div>
            <div className="grow">
              <div className="t">{label}</div>
              {st?.message && <div className="m">{st.message}</div>}
            </div>
          </div>
        );
      })}
    </div>
  );
}

function lineClass(l: string): string {
  if (l.startsWith("── ")) return "stg";
  if (l.startsWith("⚠")) return "warn";
  if (/^e: |error:|FAILED|FAILURE|\[failed\]/i.test(l)) return "err";
  if (/BUILD SUCCESSFUL|\[passed\]/.test(l)) return "ok";
  if (/^w: |warning:/i.test(l)) return "warn";
  return "";
}

export function Console({ lines, height = 320, follow = true }: { lines: string[]; height?: number | string; follow?: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  const [stick, setStick] = useState(true);
  useEffect(() => {
    if (follow && stick && ref.current) ref.current.scrollTop = ref.current.scrollHeight;
  }, [lines, follow, stick]);
  const shown = lines.length > 3000 ? lines.slice(-3000) : lines;
  return (
    <div className="console" ref={ref} style={{ height }}
      onScroll={(e) => { const el = e.currentTarget; setStick(el.scrollHeight - el.scrollTop - el.clientHeight < 40); }}>
      {shown.map((l, i) => <div key={i} className={lineClass(l)}>{l || " "}</div>)}
    </div>
  );
}

export function TokenStream({ text }: { text: string }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => { if (ref.current) ref.current.scrollTop = ref.current.scrollHeight; }, [text]);
  if (!text) return null;
  return <div className="console" ref={ref} style={{ height: 180, color: "#9fd8b7" }}>{text}</div>;
}
