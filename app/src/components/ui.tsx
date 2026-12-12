import { createContext, useCallback, useContext, useState, type ReactNode } from "react";
import { CheckCircle2, CircleDashed, Inbox, Loader2, X, XCircle } from "lucide-react";

type ToastKind = "ok" | "err" | "info";
const ToastCtx = createContext<(msg: string, kind?: ToastKind) => void>(() => {});

export function ToastProvider({ children }: { children: ReactNode }) {
  const [items, setItems] = useState<{ id: number; msg: string; kind: ToastKind }[]>([]);
  const push = useCallback((msg: string, kind: ToastKind = "info") => {
    const id = Date.now() + Math.random();
    setItems((x) => [...x, { id, msg, kind }]);
    setTimeout(() => setItems((x) => x.filter((t) => t.id !== id)), kind === "err" ? 9000 : 4500);
  }, []);
  return (
    <ToastCtx.Provider value={push}>
      {children}
      <div className="toasts">
        {items.map((t) => (
          <div key={t.id} className={`toast ${t.kind}`} onClick={() => setItems((x) => x.filter((y) => y.id !== t.id))}>{t.msg}</div>
        ))}
      </div>
    </ToastCtx.Provider>
  );
}

export const useToast = () => useContext(ToastCtx);

export function Modal({ title, onClose, children, footer, wide }: { title: ReactNode; onClose: () => void; children: ReactNode; footer?: ReactNode; wide?: boolean }) {
  return (
    <div className="modal-bg" onMouseDown={(e) => { if (e.target === e.currentTarget) onClose(); }}>
      <div className={`modal ${wide ? "wide" : ""}`}>
        <header>{title}<button className="icon-btn" onClick={onClose} aria-label="Close"><X /></button></header>
        <div className="body">{children}</div>
        {footer && <footer>{footer}</footer>}
      </div>
    </div>
  );
}

export function Empty({ icon, title, children }: { icon?: ReactNode; title: string; children?: ReactNode }) {
  return (
    <div className="empty">
      {icon ?? <Inbox />}
      <div style={{ fontWeight: 600, color: "var(--text)" }}>{title}</div>
      {children && <div className="small" style={{ marginTop: 6 }}>{children}</div>}
    </div>
  );
}

export function Spinner({ size = 16 }: { size?: number }) {
  return <Loader2 className="spin" style={{ width: size, height: size }} />;
}

export function StatusBadge({ status }: { status: string }) {
  const s = status.toUpperCase();
  if (s === "SUCCESS" || s === "PASSED" || s === "OK" || s === "VERIFIED") return <span className="badge ok"><CheckCircle2 size={12} />{status}</span>;
  if (s === "FAILED" || s === "ERROR" || s === "NOT VERIFIED") return <span className="badge bad"><XCircle size={12} />{status}</span>;
  if (s === "SKIPPED" || s === "NEW" || s === "MODIFIED") return <span className="badge"><CircleDashed size={12} />{status}</span>;
  if (s === "GENERATING" || s === "RUNNING") return <span className="badge info"><Loader2 size={12} className="spin" />{status}</span>;
  return <span className="badge">{status}</span>;
}

export function AppIcon({ name, color, large }: { name: string; color: string; large?: boolean }) {
  return <div className={`app-icon ${large ? "lg" : ""}`} style={{ background: color || "#6750A4" }}>{(name || "?").trim().charAt(0).toUpperCase()}</div>;
}

export function Meter({ value, max }: { value: number; max: number }) {
  const pct = max > 0 ? Math.min(100, (value / max) * 100) : 0;
  return <div className={`meter ${pct > 90 ? "bad" : pct > 75 ? "warn" : ""}`}><div style={{ width: `${pct}%` }} /></div>;
}
