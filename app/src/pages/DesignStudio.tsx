// Visual Design Editor: edit a screen as a structured component tree (drag & drop, properties,
// hierarchy). "Apply" translates the tree into Jetpack Compose code in the real project.
import { useEffect, useMemo, useState } from "react";
import Editor from "@monaco-editor/react";
import {
  ArrowDown, ArrowUp, BarChart3, CheckSquare, Columns3, Copy, Code2, Hammer, Image, LayoutList, ListTree, Minus, MousePointerClick,
  PanelBottom, Rows3, Save, Smile, SquareStack, Text, TextCursorInput, ToggleRight, Trash2, MessageSquare, MoveVertical,
} from "lucide-react";
import "../lib/monaco";
import { api, errorText } from "../lib/api";
import type { AppSpec, DesignNode, ProjectRow } from "../lib/types";
import type { Nav } from "../App";
import { mockTheme } from "../components/PhoneMockup";
import { Empty, Modal, Spinner, useToast } from "../components/ui";

const PALETTE: [string, JSX.Element][] = [
  ["Column", <Rows3 key="i" />], ["Row", <Columns3 key="i" />], ["Card", <SquareStack key="i" />], ["Text", <Text key="i" />],
  ["Button", <MousePointerClick key="i" />], ["TextField", <TextCursorInput key="i" />], ["Image", <Image key="i" />], ["Icon", <Smile key="i" />],
  ["List", <LayoutList key="i" />], ["Chart", <BarChart3 key="i" />], ["Switch", <ToggleRight key="i" />], ["Checkbox", <CheckSquare key="i" />],
  ["Dialog", <MessageSquare key="i" />], ["BottomBar", <PanelBottom key="i" />], ["Spacer", <MoveVertical key="i" />], ["Divider", <Minus key="i" />],
];
const CONTAINERS = ["Column", "Row", "Card"];
const ICONS = ["Star", "Home", "Favorite", "Person", "Settings", "Search", "Add", "Check", "CheckCircle", "DateRange", "Email", "Info", "List", "Lock", "Notifications", "Phone", "Place", "PlayArrow", "Send", "Share", "ShoppingCart", "ThumbUp", "Warning", "Build", "Face", "Edit", "Delete"];

let counter = 0;
const newId = () => `n${Date.now().toString(36)}${(counter++).toString(36)}`;

function defaults(type: string): Record<string, any> {
  switch (type) {
    case "Text": return { text: "Text", style: "body" };
    case "Button": return { text: "Button", action: "none", width: "fill" };
    case "TextField": return { label: "Input" };
    case "Image": return { icon: "Star", size: 96, cornerRadius: 16 };
    case "Icon": return { icon: "Star", size: 24 };
    case "Switch": case "Checkbox": return { label: "Option", checked: false };
    case "Dialog": return { text: "Open dialog", title: "Title", message: "Message" };
    case "Spacer": return { height: 16 };
    case "Column": case "Row": return { spacing: 8 };
    case "List": case "Chart": return { entity: "" };
    default: return {};
  }
}

function find(n: DesignNode, id: string): DesignNode | null {
  if (n.id === id) return n;
  for (const c of n.children) { const f = find(c, id); if (f) return f; }
  return null;
}
function parentOf(n: DesignNode, id: string): DesignNode | null {
  for (const c of n.children) { if (c.id === id) return n; const f = parentOf(c, id); if (f) return f; }
  return null;
}
function clone(n: DesignNode): DesignNode { return JSON.parse(JSON.stringify(n)); }
function contains(n: DesignNode, id: string): boolean { return n.id === id || n.children.some((c) => contains(c, id)); }

export default function DesignStudio({ nav, projectId, screen }: { nav: Nav; projectId?: string; screen?: string }) {
  const toast = useToast();
  const [projects, setProjects] = useState<ProjectRow[]>([]);
  const [pid, setPid] = useState(projectId ?? "");
  const [spec, setSpec] = useState<AppSpec | null>(null);
  const [sid, setSid] = useState(screen ?? "");
  const [tree, setTree] = useState<DesignNode | null>(null);
  const [sel, setSel] = useState("root");
  const [code, setCode] = useState<string | null>(null);
  const [dirty, setDirty] = useState(false);
  const [dropTarget, setDropTarget] = useState("");
  const [dark, setDark] = useState(true);

  useEffect(() => { api.listProjects().then((p) => { setProjects(p); if (!pid && p[0]) setPid(p[0].id); }).catch(() => {}); }, []);
  useEffect(() => { if (!pid) return; api.getProject(pid).then((r) => { setSpec(r.spec); if (r.spec && (!sid || !r.spec.screens.find((s) => s.id === sid))) setSid(r.spec.start_screen); }).catch((e) => toast(errorText(e), "err")); }, [pid]);
  useEffect(() => { if (!pid || !sid) return; api.designerGet(pid, sid).then((r) => { setTree(r.tree); setSel("root"); setDirty(false); setDark(r.spec.theme_mode !== "light"); }).catch((e) => toast(errorText(e), "err")); }, [pid, sid]);

  const update = (f: (t: DesignNode) => void) => { if (!tree) return; const t = clone(tree); f(t); setTree(t); setDirty(true); };
  const selected = tree ? find(tree, sel) : null;

  const insert = (t: DesignNode, node: DesignNode, targetId: string) => {
    const target = find(t, targetId);
    if (!target) return;
    if (CONTAINERS.includes(target.type)) target.children.push(node);
    else { const p = parentOf(t, targetId); if (!p) return; p.children.splice(p.children.findIndex((c) => c.id === targetId) + 1, 0, node); }
  };
  const onDrop = (targetId: string, data: string) => {
    setDropTarget("");
    update((t) => {
      if (data.startsWith("new:")) {
        const type = data.slice(4);
        const node: DesignNode = { id: newId(), type, props: defaults(type), children: [] };
        insert(t, node, targetId);
        setSel(node.id);
      } else if (data.startsWith("move:")) {
        const id = data.slice(5);
        if (id === "root" || id === targetId) return;
        const node = find(t, id);
        if (!node || contains(node, targetId)) return;
        const p = parentOf(t, id)!;
        p.children = p.children.filter((c) => c.id !== id);
        insert(t, node, targetId);
      }
    });
  };
  const move = (dir: -1 | 1) => update((t) => {
    const p = parentOf(t, sel); if (!p) return;
    const i = p.children.findIndex((c) => c.id === sel), j = i + dir;
    if (j < 0 || j >= p.children.length) return;
    [p.children[i], p.children[j]] = [p.children[j], p.children[i]];
  });
  const remove = () => update((t) => { const p = parentOf(t, sel); if (!p) return; p.children = p.children.filter((c) => c.id !== sel); setSel(p.id); });
  const duplicate = () => update((t) => {
    const p = parentOf(t, sel); const n = find(t, sel); if (!p || !n) return;
    const c = clone(n); const re = (x: DesignNode) => { x.id = newId(); x.children.forEach(re); }; re(c);
    p.children.splice(p.children.findIndex((x) => x.id === sel) + 1, 0, c);
  });
  const setProp = (k: string, v: any) => update((t) => { const n = find(t, sel); if (n) n.props = { ...n.props, [k]: v }; });

  const apply = async () => {
    if (!tree) return;
    try { const r = await api.designerApply(pid, sid, tree); setDirty(false); toast(`Applied to ${sid}Screen.kt${r.commit ? ` (version ${r.commit})` : ""}`, "ok"); } catch (e) { toast(errorText(e), "err"); }
  };
  const showCode = async () => { if (!tree) return; try { setCode(await api.designerPreview(pid, sid, tree)); } catch (e) { toast(errorText(e), "err"); } };

  if (projects.length === 0) return <div className="page"><div className="page-head"><div><h1>Design Studio</h1></div></div><div className="panel"><Empty title="No apps yet">Create an app first; then you can design its screens visually here.</Empty></div></div>;

  return (
    <div className="page wide" style={{ display: "flex", flexDirection: "column" }}>
      <div className="row" style={{ padding: "10px 16px", borderBottom: "1px solid var(--border)", background: "var(--bg2)" }}>
        <b>Design Studio</b>
        <select className="select" style={{ width: 220 }} value={pid} onChange={(e) => setPid(e.target.value)}>{projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select>
        <select className="select" style={{ width: 220 }} value={sid} onChange={(e) => setSid(e.target.value)}>{spec?.screens.map((s) => <option key={s.id} value={s.id}>{s.title} ({s.kind})</option>)}</select>
        <span className="hint">Applying replaces the screen's code with the designed version (previous code stays in History).</span>
        <span className="grow" />
        <div className="seg"><button className={!dark ? "on" : ""} onClick={() => setDark(false)}>Light</button><button className={dark ? "on" : ""} onClick={() => setDark(true)}>Dark</button></div>
        <button className="btn" onClick={showCode}><Code2 />Kotlin</button>
        <button className="btn primary" disabled={!dirty} onClick={apply}><Save />Apply to project</button>
        <button className="btn" onClick={() => nav({ name: "app", id: pid, tab: "build" })}><Hammer />Build</button>
      </div>
      {!tree || !spec ? <div className="page"><Spinner /></div> : (
        <div className="designer" style={{ flex: 1, minHeight: 0 }}>
          <div className="ws-left" style={{ padding: 10 }}>
            <div className="label" style={{ marginBottom: 8 }}>Components — drag onto the screen</div>
            <div className="col" style={{ gap: 6 }}>
              {PALETTE.map(([t, ic]) => <div key={t} className="palette-item" draggable onDragStart={(e) => e.dataTransfer.setData("text/plain", `new:${t}`)} onDoubleClick={() => onDrop(sel, `new:${t}`)}>{ic}{t}</div>)}
            </div>
            <div className="label" style={{ margin: "16px 0 8px" }}><ListTree size={13} /> Hierarchy</div>
            <Hierarchy node={tree} sel={sel} onSel={setSel} depth={0} />
          </div>
          <div style={{ overflow: "auto", display: "flex", justifyContent: "center", padding: 30, background: "var(--bg)" }}>
            <Canvas spec={spec} tree={tree} sel={sel} onSel={setSel} onDrop={onDrop} dropTarget={dropTarget} setDropTarget={setDropTarget} dark={dark} title={spec.screens.find((s) => s.id === sid)?.title ?? ""} />
          </div>
          <div className="ws-right" style={{ padding: 12 }}>
            {selected && (
              <div className="col">
                <div className="row"><b>{selected.type}</b><span className="mono small faint">{selected.id}</span><span className="grow" />
                  {selected.id !== "root" && <><button className="icon-btn" title="Up" onClick={() => move(-1)}><ArrowUp /></button><button className="icon-btn" title="Down" onClick={() => move(1)}><ArrowDown /></button>
                    <button className="icon-btn" title="Duplicate" onClick={duplicate}><Copy /></button><button className="icon-btn" title="Delete" onClick={remove}><Trash2 /></button></>}
                </div>
                <Props node={selected} spec={spec} setProp={setProp} />
              </div>
            )}
          </div>
        </div>
      )}
      {code !== null && <Modal wide title={`${sid}Screen.kt (generated)`} onClose={() => setCode(null)}><div style={{ height: "65vh" }}><Editor value={code} language="kotlin" theme="vs-dark" options={{ readOnly: true, minimap: { enabled: false } }} /></div></Modal>}
    </div>
  );
}

function Hierarchy({ node, sel, onSel, depth }: { node: DesignNode; sel: string; onSel: (id: string) => void; depth: number }) {
  return (
    <>
      <div className={`tree-item ${sel === node.id ? "on" : ""}`} style={{ paddingLeft: 6 + depth * 12 }} onClick={() => onSel(node.id)} draggable={node.id !== "root"} onDragStart={(e) => e.dataTransfer.setData("text/plain", `move:${node.id}`)}>
        {node.type}{node.props.text ? <span className="faint truncate">“{String(node.props.text)}”</span> : node.props.label ? <span className="faint truncate">“{String(node.props.label)}”</span> : null}
        {node.props.visible === false && <span className="badge">hidden</span>}
      </div>
      {node.children.map((c) => <Hierarchy key={c.id} node={c} sel={sel} onSel={onSel} depth={depth + 1} />)}
    </>
  );
}

function Props({ node, spec, setProp }: { node: DesignNode; spec: AppSpec; setProp: (k: string, v: any) => void }) {
  const p = node.props;
  const text = (k: string, label: string) => <div className="field"><label>{label}</label><input className="input" value={p[k] ?? ""} onChange={(e) => setProp(k, e.target.value)} /></div>;
  const num = (k: string, label: string, min: number, max: number, d: number) => <div className="field"><label>{label}: {p[k] ?? d}</label><input type="range" min={min} max={max} value={p[k] ?? d} onChange={(e) => setProp(k, +e.target.value)} /></div>;
  const select = (k: string, label: string, opts: [string, string][], d = "") => <div className="field"><label>{label}</label><select className="select" value={p[k] ?? d} onChange={(e) => setProp(k, e.target.value)}>{opts.map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select></div>;
  const colors: [string, string][] = [["", "default"], ["primary", "primary"], ["secondary", "secondary"], ["tertiary", "tertiary"], ["error", "error"], ["onSurfaceVariant", "muted"], ["#FFFFFF", "white"], ["#000000", "black"]];
  const actions: [string, string][] = [["none", "nothing"], ["back", "go back"], ...spec.screens.map((s) => [`navigate:${s.id}`, `open ${s.title}`] as [string, string]), ["toast:Hello!", "show a message"]];
  const t = node.type;
  return (
    <div className="col">
      {["Text", "Button", "Dialog"].includes(t) && text("text", "Text")}
      {["TextField", "Switch", "Checkbox"].includes(t) && text("label", "Label")}
      {t === "TextField" && <label className="check"><input type="checkbox" checked={!!p.password} onChange={(e) => setProp("password", e.target.checked)} />Password field</label>}
      {["Switch", "Checkbox"].includes(t) && <label className="check"><input type="checkbox" checked={!!p.checked} onChange={(e) => setProp("checked", e.target.checked)} />Checked at start</label>}
      {t === "Dialog" && <>{text("title", "Dialog title")}{text("message", "Dialog message")}</>}
      {t === "Text" && <>
        {select("style", "Typography", [["headline", "Headline"], ["title", "Title"], ["subtitle", "Subtitle"], ["body", "Body"], ["label", "Label"], ["small", "Small"]], "body")}
        {num("fontSize", "Font size (0 = style)", 0, 48, 0)}
        <label className="check"><input type="checkbox" checked={!!p.bold} onChange={(e) => setProp("bold", e.target.checked)} />Bold</label>
        {select("textAlign", "Text alignment", [["", "start"], ["center", "center"], ["end", "end"]])}
      </>}
      {["Text", "Icon", "Image"].includes(t) && select("color", "Color", colors)}
      {["Button", "Card"].includes(t) && select("action", "On click", actions, "none")}
      {["Button", "Image", "Icon"].includes(t) && select("icon", "Icon", [["", "—"], ...ICONS.map((i) => [i, i] as [string, string])], t === "Button" ? "" : "Star")}
      {["Image", "Icon"].includes(t) && num("size", "Size (dp)", 12, 240, t === "Image" ? 96 : 24)}
      {t === "Image" && num("cornerRadius", "Corner radius", 0, 120, 16)}
      {["List", "Chart"].includes(t) && select("entity", "Data", [["", "first entity"], ...spec.entities.map((e) => [e.name, e.name] as [string, string])])}
      {t === "List" && num("max", "Max items", 1, 50, 10)}
      {["Column", "Row"].includes(t) && num("spacing", "Spacing (dp)", 0, 48, 8)}
      {t === "Column" && select("align", "Alignment", [["start", "start"], ["center", "center"], ["end", "end"]], "start")}
      {t === "Spacer" && num("height", "Height (dp)", 0, 120, 16)}
      {!["Spacer", "Divider", "BottomBar"].includes(t) && <>
        {select("width", "Width", [["", "wrap content"], ["fill", "fill width"], ["weight", "share row (weight)"]])}
        {num("padding", "Padding (dp)", 0, 48, 0)}
      </>}
      {node.id !== "root" && <label className="check"><input type="checkbox" checked={p.visible !== false} onChange={(e) => setProp("visible", e.target.checked)} />Visible</label>}
      {t === "BottomBar" && <p className="hint">Shows the app's bottom-navigation destinations. The app already has its own navigation bar on top-level screens.</p>}
    </div>
  );
}

function Canvas({ spec, tree, sel, onSel, onDrop, dropTarget, setDropTarget, dark, title }: {
  spec: AppSpec; tree: DesignNode; sel: string; onSel: (id: string) => void; onDrop: (id: string, data: string) => void;
  dropTarget: string; setDropTarget: (s: string) => void; dark: boolean; title: string;
}) {
  const t = useMemo(() => mockTheme(spec, dark), [spec, dark]);
  const color = (c?: string) => (!c ? undefined : c.startsWith("#") ? c : c === "primary" ? t.primary : c === "secondary" ? t.secondary : c === "error" ? "#e5484d" : c === "onSurfaceVariant" ? t.muted : c === "tertiary" ? t.secondary : t.text);
  const render = (n: DesignNode, inRow: boolean): JSX.Element | null => {
    const p = n.props;
    const common = {
      className: `dnode ${sel === n.id ? "sel" : ""} ${dropTarget === n.id ? "drop" : ""}`,
      onClick: (e: React.MouseEvent) => { e.stopPropagation(); onSel(n.id); },
      draggable: n.id !== "root",
      onDragStart: (e: React.DragEvent) => { e.stopPropagation(); e.dataTransfer.setData("text/plain", `move:${n.id}`); },
      onDragOver: (e: React.DragEvent) => { e.preventDefault(); e.stopPropagation(); setDropTarget(n.id); },
      onDrop: (e: React.DragEvent) => { e.preventDefault(); e.stopPropagation(); onDrop(n.id, e.dataTransfer.getData("text/plain")); },
      style: { opacity: p.visible === false ? 0.3 : 1, padding: p.padding ? p.padding : undefined, width: p.width === "fill" ? "100%" : undefined, flex: p.width === "weight" && inRow ? 1 : undefined } as React.CSSProperties,
    };
    const gap = p.spacing ?? 8;
    switch (n.type) {
      case "Column": return <div {...common} style={{ ...common.style, display: "flex", flexDirection: "column", gap, alignItems: p.align === "center" ? "center" : p.align === "end" ? "flex-end" : "stretch", minHeight: 30 }}>{n.children.map((c) => render(c, false))}</div>;
      case "Row": return <div {...common} style={{ ...common.style, display: "flex", gap, alignItems: "center", minHeight: 30 }}>{n.children.map((c) => render(c, true))}</div>;
      case "Card": return <div {...common} style={{ ...common.style, background: t.surface, borderRadius: t.radius, padding: t.spacing, minHeight: 30, boxShadow: "0 1px 3px rgba(0,0,0,.2)", display: "flex", flexDirection: "column", gap: 6 }}>{n.children.map((c) => render(c, false))}</div>;
      case "Text": {
        const size = p.fontSize || ({ headline: 22, title: 19, subtitle: 15, body: 14, label: 13, small: 11 } as any)[p.style ?? "body"];
        return <div {...common} style={{ ...common.style, fontSize: size, fontWeight: p.bold || ["headline", "title"].includes(p.style) ? 650 : 400, color: color(p.color) ?? t.text, textAlign: p.textAlign || "start" }}>{p.text}</div>;
      }
      case "Button": return <div {...common} style={{ ...common.style, height: 40, borderRadius: Math.min(t.radius, 20), background: t.primary, color: t.onPrimary, display: "flex", alignItems: "center", justifyContent: "center", fontWeight: 600, fontSize: 13 }}>{p.text}</div>;
      case "TextField": return <div {...common} style={{ ...common.style, height: 44, border: `1px solid ${t.muted}`, borderRadius: 6, display: "flex", alignItems: "center", padding: "0 10px", color: t.muted, fontSize: 12 }}>{p.label}</div>;
      case "Image": return <div {...common} style={{ ...common.style, width: p.size ?? 96, height: p.size ?? 96, borderRadius: p.cornerRadius ?? 16, background: t.dark ? "#2d2a40" : "#e8e2f7", display: "flex", alignItems: "center", justifyContent: "center", color: color(p.color) ?? t.primary, fontSize: (p.size ?? 96) / 3 }}>★</div>;
      case "Icon": return <div {...common} style={{ ...common.style, width: p.size ?? 24, height: p.size ?? 24, borderRadius: 6, background: color(p.color) ?? t.primary, opacity: .85 }} title={p.icon} />;
      case "Switch": return <div {...common} style={{ ...common.style, display: "flex", alignItems: "center", fontSize: 13 }}><span style={{ flex: 1 }}>{p.label}</span><span style={{ width: 36, height: 20, borderRadius: 10, background: p.checked ? t.primary : t.muted, display: "inline-block" }} /></div>;
      case "Checkbox": return <div {...common} style={{ ...common.style, display: "flex", alignItems: "center", gap: 8, fontSize: 13 }}><span style={{ width: 16, height: 16, borderRadius: 3, border: `2px solid ${t.primary}`, background: p.checked ? t.primary : "none" }} />{p.label}</div>;
      case "List": return <div {...common} style={{ ...common.style, display: "flex", flexDirection: "column", gap: 6 }}>{[0, 1, 2].map((i) => <div key={i} style={{ background: t.surface, borderRadius: t.radius, padding: 10, fontSize: 12 }}>{p.entity || spec.entities[0]?.name || "Item"} {i + 1}</div>)}</div>;
      case "Chart": return <div {...common} style={{ ...common.style, display: "flex", alignItems: "flex-end", gap: 6, height: 90 }}>{[30, 60, 45, 80, 50, 70, 40].map((h, i) => <div key={i} style={{ flex: 1, height: `${h}%`, background: t.primary, borderRadius: 4 }} />)}</div>;
      case "Dialog": return <div {...common} style={{ ...common.style, height: 40, borderRadius: Math.min(t.radius, 20), border: `1px dashed ${t.primary}`, color: t.primary, display: "flex", alignItems: "center", justifyContent: "center", fontSize: 13 }}>{p.text} (dialog)</div>;
      case "BottomBar": return <div {...common} style={{ ...common.style, height: 52, display: "flex", background: t.surface, borderRadius: 8 }}>{spec.screens.filter((s) => s.in_bottom_nav).slice(0, 5).map((s) => <div key={s.id} style={{ flex: 1, fontSize: 10, display: "flex", alignItems: "center", justifyContent: "center", color: t.muted }}>{s.title}</div>)}</div>;
      case "Spacer": return <div {...common} style={{ ...common.style, height: p.height ?? 16, background: sel === n.id ? "rgba(106,168,255,.15)" : undefined }} />;
      case "Divider": return <div {...common} style={{ ...common.style, height: 1, background: t.muted, opacity: .4, margin: "4px 0" }} />;
      default: return null;
    }
  };
  return (
    <div style={{ position: "relative", paddingTop: 26 }}>
      <div className="mock-label">Design canvas (mockup) — “Apply” generates the real Compose code</div>
      <div className="phone">
        <div className="notch" />
        <div className="screen" style={{ background: spec.design.gradient_background ? `linear-gradient(180deg, ${t.primary}55, ${t.bg} 45%, ${t.secondary}44)` : t.bg, color: t.text }}>
          <div style={{ height: 34 }} />
          <div style={{ padding: "6px 16px 10px", fontSize: 17, fontWeight: 600 }}>{title}</div>
          <div style={{ flex: 1, overflow: "auto", padding: `0 ${t.spacing}px 16px` }}>{render(tree, false)}</div>
        </div>
      </div>
    </div>
  );
}
