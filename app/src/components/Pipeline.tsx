import { useEffect, useRef, useState } from "react";
import { CheckCircle2, Circle, CircleDashed, Loader2, XCircle } from "lucide-react";
import type { JobState } from "../lib/useJob";

// Plain names for the stages; the technical name is shown as a tooltip.
export const STAGES: [string, string, string][] = [
  ["analysis", "Understanding your idea", "Prompt analysis"],
  ["specification", "Planning the app", "Application specification"],
  ["design", "Designing the look", "Application design"],
  ["project", "Setting up the project", "Project generation"],
  ["implementation", "Writing the screens", "Implementation (code generation)"],
  ["validation", "Checking for mistakes", "Static code validation"],
  ["build", "Building the app", "Gradle compilation"],
  ["fix", "Repairing mistakes", "Automatic error correction"],
  ["apk", "Checking the app file", "APK validation"],
  ["delivery", "Ready to download", "Delivery"],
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
      {list.map(([id, label, technical]) => {
        const st = job.stages[id];
        const status = st?.status ?? "pending";
        if (id === "validation" && !st) return null;
        if (id === "fix" && !st) return null;
        return (
          <div key={id} className={`stage ${status}`} title={technical}>
            <div className="ic"><Icon status={status} /></div>
            <div className="grow">
              <div className="t">{label}</div>
              {st && status !== "pending" && <div className="m">{plainFor(job, id) ?? ""}</div>}
            </div>
          </div>
        );
      })}
    </div>
  );
}

/** The latest plain-language message of a stage. */
function plainFor(job: JobState, stage: string): string | undefined {
  for (let i = job.activity.length - 1; i >= 0; i--) if (job.activity[i].stage === stage) return job.activity[i].message;
  return undefined;
}

/** Friendly activity feed: what is happening, in plain language. */
export function Activity({ job }: { job: JobState }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => { if (ref.current) ref.current.scrollTop = ref.current.scrollHeight; }, [job.activity.length]);
  return (
    <div className="activity" ref={ref}>
      {job.activity.length === 0 && <div className="muted">Starting…</div>}
      {job.activity.map((a, i) => (
        <div key={i} className={`act ${a.status}`}>
          <span className="act-dot" />
          <span>{a.message}</span>
        </div>
      ))}
      {job.running && <div className="act running"><span className="act-dot" /><span className="muted">Working…</span></div>}
    </div>
  );
}

/** Progress view used everywhere a build runs: stages + plain activity; the technical output is hidden. */
export function BuildProgress({ job, only, onCancel }: { job: JobState; only?: string[]; onCancel?: () => void }) {
  return (
    <div className="grid" style={{ gridTemplateColumns: "300px minmax(0,1fr)", alignItems: "start" }}>
      <div className="panel">
        <StageList job={job} only={only} />
        {onCancel && job.running && <button className="btn danger sm" style={{ marginTop: 10 }} onClick={onCancel}>Stop</button>}
      </div>
      <div className="col" style={{ minWidth: 0 }}>
        <div className="panel"><h3>What's happening</h3><Activity job={job} /></div>
        <details className="panel">
          <summary>Technical details (for developers)</summary>
          <div className="col" style={{ marginTop: 10 }}>
            <TokenStream text={job.tokens} />
            <Console lines={job.log} height={380} />
          </div>
        </details>
      </div>
    </div>
  );
}

function lineClass(l: string): string {
  if (l.startsWith("── ") || l.startsWith("» ")) return "stg";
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
