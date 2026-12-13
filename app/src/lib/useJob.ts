import { useEffect, useState } from "react";
import { onPipeline } from "./api";
import type { PipelineEvent } from "./types";

// One global listener keeps every event per job, so a component that learns the job id a moment after the
// job started (invoke returns after the first events may have been emitted) still sees all of them.
const buffers = new Map<string, PipelineEvent[]>();
const subscribers = new Set<(e: PipelineEvent) => void>();
let started = false;

function ensureListener() {
  if (started) return;
  started = true;
  onPipeline((e) => {
    let b = buffers.get(e.job);
    if (!b) {
      // New job: keep only the most recent jobs' event buffers so a long session doesn't grow without bound.
      b = [];
      buffers.set(e.job, b);
      while (buffers.size > 16) buffers.delete(buffers.keys().next().value!);
    }
    if (e.kind !== "token" || b.length < 50000) b.push(e);
    if (b.length > 60000) b.splice(0, 10000);
    subscribers.forEach((s) => s(e));
  });
}
ensureListener();

export interface StageState { id: string; status: string; message: string }

export interface JobState {
  running: boolean;
  stages: Record<string, StageState>;
  log: string[];
  tokens: string;
  notices: string[];
  /** Plain-language activity for the user (explain events). */
  activity: { stage: string; status: string; message: string }[];
  progress?: { status: string; completed: number; total: number };
  result?: { status: string; message: string; data: any };
}

const empty = (): JobState => ({ running: false, stages: {}, log: [], tokens: "", notices: [], activity: [] });

function apply(s: JobState, batch: PipelineEvent[]): JobState {
  const n: JobState = { ...s, stages: { ...s.stages } };
  let log = s.log;
  let tokens = s.tokens;
  for (const e of batch) {
    switch (e.kind) {
      case "stage":
        n.stages[e.stage] = { id: e.stage, status: e.status, message: e.message };
        if (e.status === "running") tokens = "";
        log = [...log, `── ${e.stage}: ${e.message}`];
        break;
      case "log":
        log = log.length > 6000 ? [...log.slice(-5000), e.message] : [...log, e.message];
        break;
      case "token":
        tokens = (tokens + e.message).slice(-20000);
        break;
      case "notice":
        n.notices = [...n.notices, e.message];
        log = [...log, `⚠ ${e.message}`];
        break;
      case "explain": {
        const last = n.activity[n.activity.length - 1];
        if (!last || last.message !== e.message) n.activity = [...n.activity, { stage: e.stage, status: e.status, message: e.message }];
        log = [...log, `» ${e.message}`];
        break;
      }
      case "progress":
        n.progress = { status: e.message, completed: e.data?.completed ?? 0, total: e.data?.total ?? 0 };
        break;
      case "result":
        n.running = false;
        n.result = { status: e.status, message: e.message, data: e.data };
        break;
    }
  }
  n.log = log;
  n.tokens = tokens;
  return n;
}

/** Collects the events of one background job. */
export function useJob(jobId: string | null) {
  const [state, setState] = useState<JobState>(empty);

  useEffect(() => {
    if (!jobId) { setState(empty()); return; }
    const past = buffers.get(jobId) ?? [];
    setState(apply({ ...empty(), running: true }, past));
    let pending: PipelineEvent[] = [];
    let timer: number | null = null;
    const flush = () => {
      timer = null;
      const batch = pending;
      pending = [];
      setState((s) => apply(s, batch));
    };
    const sub = (e: PipelineEvent) => {
      if (e.job !== jobId) return;
      pending.push(e);
      if (timer === null) timer = window.setTimeout(flush, 80);
    };
    subscribers.add(sub);
    return () => {
      subscribers.delete(sub);
      if (timer !== null) window.clearTimeout(timer);
    };
  }, [jobId]);

  return state;
}
