// A static mockup of a generated screen, drawn from the spec and design tokens.
// It is clearly labelled as a mockup: the real app is the APK (install it, or run it in the emulator).
import type { AppSpec, DesignTokens, Screen } from "../lib/types";

function mix(hex: string, target: string, t: number): string {
  const p = (h: string) => { const v = parseInt(h.replace("#", ""), 16); return [(v >> 16) & 255, (v >> 8) & 255, v & 255]; };
  const a = p(hex), b = p(target);
  const c = a.map((x, i) => Math.round(x + (b[i] - x) * t));
  return `rgb(${c[0]},${c[1]},${c[2]})`;
}

export interface MockTheme { bg: string; surface: string; text: string; muted: string; primary: string; secondary: string; onPrimary: string; radius: number; spacing: number; tokens: DesignTokens; dark: boolean }

export function mockTheme(spec: { primary_color: string; secondary_color: string; theme_mode: string; design: DesignTokens; background_color?: string | null }, forceDark?: boolean): MockTheme {
  const dark = forceDark ?? (spec.theme_mode === "dark" || (spec.theme_mode === "system" && window.matchMedia?.("(prefers-color-scheme: dark)").matches));
  const p = spec.primary_color || "#6750A4";
  const style = spec.design.style;
  let bg = dark ? mix(p, "#000000", 0.9) : mix(p, "#ffffff", 0.95);
  let surface = dark ? mix(p, "#000000", 0.82) : "#ffffff";
  if (style === "minimalist") { bg = dark ? "#0a0a0a" : "#ffffff"; surface = bg; }
  if (style === "gaming") { bg = dark ? "#08080f" : "#f2f4f8"; surface = dark ? "#12121e" : "#ffffff"; }
  if (style === "neumorphism") { bg = dark ? "#292e36" : "#e6ebf1"; surface = bg; }
  if (style === "ios") { bg = dark ? "#000000" : "#f2f2f7"; surface = dark ? "#1c1c1e" : "#ffffff"; }
  let textOverride: string | null = null;
  if (spec.background_color && /^#[0-9a-fA-F]{6}$/.test(spec.background_color)) {
    bg = spec.background_color;
    const v = parseInt(bg.slice(1), 16);
    const l = (0.299 * ((v >> 16) & 255) + 0.587 * ((v >> 8) & 255) + 0.114 * (v & 255)) / 255;
    surface = mix(bg, l < 0.5 ? "#ffffff" : "#000000", 0.08);
    textOverride = l < 0.5 ? "#ececf1" : "#16161a";
  }
  const lum = (() => { const v = parseInt(p.replace("#", ""), 16); const r = (v >> 16) & 255, g = (v >> 8) & 255, b = v & 255; return (0.299 * r + 0.587 * g + 0.114 * b) / 255; })();
  return {
    bg, surface, text: textOverride ?? (dark ? "#ececf1" : "#16161a"), muted: textOverride ? (textOverride === "#ececf1" ? "#a9abb8" : "#646470") : (dark ? "#9b9ba6" : "#646470"),
    primary: dark ? mix(p, "#ffffff", 0.25) : p, secondary: spec.secondary_color || "#625B71",
    onPrimary: lum > 0.6 ? "#111" : "#fff", radius: spec.design.corner_radius, spacing: spec.design.spacing, tokens: spec.design, dark,
  };
}

function Card({ t, children, style }: { t: MockTheme; children: React.ReactNode; style?: React.CSSProperties }) {
  const k = t.tokens.card_style;
  const s: React.CSSProperties = { borderRadius: t.radius, padding: 10, background: t.surface, ...style };
  if (k === "outlined") s.border = `1px solid ${t.dark ? "#3a3a44" : "#dcdce3"}`;
  if (k === "elevated") s.boxShadow = t.dark ? "0 1px 3px rgba(0,0,0,.6)" : "0 1px 4px rgba(0,0,0,.12)";
  if (k === "filled") s.background = mix(t.primary.startsWith("#") ? t.primary : "#6750A4", t.dark ? "#000000" : "#ffffff", 0.85);
  if (k === "glass") { s.background = t.dark ? "rgba(255,255,255,.08)" : "rgba(255,255,255,.55)"; s.border = "1px solid rgba(255,255,255,.18)"; s.backdropFilter = "blur(8px)"; }
  if (k === "soft") s.boxShadow = t.dark ? "6px 6px 12px #1e2228, -6px -6px 12px #343a44" : "6px 6px 12px #c4c9d0, -6px -6px 12px #ffffff";
  return <div style={s}>{children}</div>;
}

const line = (t: MockTheme, w: string, h = 8, c?: string) => <div style={{ width: w, height: h, borderRadius: 4, background: c ?? (t.dark ? "#3a3a44" : "#d9d9e0") }} />;

function Btn({ t, label }: { t: MockTheme; label: string }) {
  const k = t.tokens.button_style;
  const s: React.CSSProperties = { height: 34, borderRadius: Math.min(t.radius, 17), display: "flex", alignItems: "center", justifyContent: "center", fontSize: 12, fontWeight: 600 };
  if (k === "filled") Object.assign(s, { background: t.primary, color: t.onPrimary });
  if (k === "tonal") Object.assign(s, { background: t.dark ? "#2e3340" : mix(t.primary.startsWith("#") ? t.primary : "#6750A4", "#ffffff", 0.8), color: t.text });
  if (k === "outlined") Object.assign(s, { border: `1px solid ${t.primary}`, color: t.primary });
  return <div style={s}>{label}</div>;
}

function Body({ spec, screen, t }: { spec: AppSpec; screen: Screen; t: MockTheme }) {
  const gap = Math.max(6, t.spacing * 0.6);
  const ent = spec.entities.find((e) => e.name === screen.entity) ?? spec.entities[0];
  switch (screen.kind) {
    case "dashboard":
      return (
        <div style={{ display: "flex", flexDirection: "column", gap }}>
          <div style={{ fontWeight: 650, fontSize: 15 }}>Welcome</div>
          <div style={{ display: "flex", gap }}>
            {[0, 1].map((i) => <Card key={i} t={t} style={{ flex: 1 }}><div style={{ fontSize: 10, color: t.muted }}>{i ? "Done" : "Total"}</div><div style={{ fontSize: 20, fontWeight: 700 }}>{i ? 8 : 12}</div></Card>)}
          </div>
          <Card t={t}>
            <div style={{ fontSize: 11, marginBottom: 6 }}>Last 7 days</div>
            <div style={{ display: "flex", alignItems: "flex-end", gap: 6, height: 60 }}>
              {[30, 55, 20, 70, 45, 85, 60].map((h, i) => <div key={i} style={{ flex: 1, height: `${h}%`, background: t.primary, borderRadius: 4 }} />)}
            </div>
          </Card>
          {[0, 1].map((i) => <Card key={i} t={t}>{line(t, "70%", 9, t.text)}<div style={{ height: 5 }} />{line(t, "40%")}</Card>)}
        </div>
      );
    case "list":
    case "detail":
      return (
        <div style={{ display: "flex", flexDirection: "column", gap }}>
          <div style={{ height: 34, borderRadius: t.radius, border: `1px solid ${t.dark ? "#3a3a44" : "#d0d0d8"}`, display: "flex", alignItems: "center", padding: "0 10px", fontSize: 11, color: t.muted }}>Search</div>
          {ent?.fields.some((f) => f.type === "Boolean") && (
            <div style={{ display: "flex", gap: 6 }}>{["All", "Open", "Done"].map((x, i) => <div key={x} style={{ fontSize: 10, padding: "3px 9px", borderRadius: 8, border: `1px solid ${t.dark ? "#444" : "#ccc"}`, background: i === 0 ? t.primary : "transparent", color: i === 0 ? t.onPrimary : t.text }}>{x}</div>)}</div>
          )}
          {[0, 1, 2, 3].map((i) => (
            <Card key={i} t={t}><div style={{ display: "flex", gap: 8, alignItems: "center" }}>
              <div style={{ width: 14, height: 14, borderRadius: 3, border: `2px solid ${t.primary}`, background: i === 1 ? t.primary : "none" }} />
              <div style={{ flex: 1 }}>{line(t, `${70 - i * 8}%`, 9, t.text)}<div style={{ height: 5 }} />{line(t, "35%")}</div>
            </div></Card>
          ))}
        </div>
      );
    case "form":
    case "login":
    case "register": {
      const fields = screen.kind === "form" ? (ent?.fields ?? []).slice(0, 5).map((f) => f.label || f.name) : screen.kind === "login" ? ["E-mail", "Password"] : ["Name", "E-mail", "Password", "Repeat password"];
      return (
        <div style={{ display: "flex", flexDirection: "column", gap }}>
          {screen.kind !== "form" && <div style={{ fontWeight: 700, fontSize: 18 }}>{spec.name}</div>}
          {fields.map((f) => <div key={f} style={{ height: 40, borderRadius: t.radius / 2 + 4, border: `1px solid ${t.dark ? "#4a4a55" : "#c8c8d0"}`, fontSize: 11, color: t.muted, display: "flex", alignItems: "center", padding: "0 10px" }}>{f}</div>)}
          <div style={{ height: 6 }} />
          <Btn t={t} label={screen.kind === "form" ? "Save" : screen.kind === "login" ? "Sign in" : "Create account"} />
        </div>
      );
    }
    case "stats":
      return (
        <div style={{ display: "flex", flexDirection: "column", gap }}>
          <div style={{ display: "flex", gap }}>{[0, 1].map((i) => <Card key={i} t={t} style={{ flex: 1 }}><div style={{ fontSize: 10, color: t.muted }}>{i ? "This week" : "Total"}</div><div style={{ fontSize: 18, fontWeight: 700 }}>{i ? 5 : 31}</div></Card>)}</div>
          <Card t={t}><div style={{ fontSize: 11, marginBottom: 6 }}>Completed</div><div style={{ height: 8, borderRadius: 4, background: t.dark ? "#333" : "#e2e2e8" }}><div style={{ width: "64%", height: "100%", borderRadius: 4, background: t.primary }} /></div></Card>
          <Card t={t}><div style={{ display: "flex", alignItems: "flex-end", gap: 6, height: 80 }}>{[40, 65, 30, 80, 55, 90, 35].map((h, i) => <div key={i} style={{ flex: 1, height: `${h}%`, background: i % 2 ? t.secondary : t.primary, borderRadius: 4 }} />)}</div></Card>
        </div>
      );
    case "settings":
      return (
        <div style={{ display: "flex", flexDirection: "column", gap }}>
          {["Appearance", "Notifications", "Data", "About"].map((s) => (
            <div key={s}><div style={{ fontSize: 11, color: t.primary, fontWeight: 600, marginBottom: 4 }}>{s}</div>
              <Card t={t}>{line(t, "60%", 9, t.text)}<div style={{ height: 6 }} />{line(t, "40%")}</Card></div>
          ))}
        </div>
      );
    default:
      return (
        <div style={{ display: "flex", flexDirection: "column", gap }}>
          <Card t={t}><div style={{ fontWeight: 600, fontSize: 13, marginBottom: 4 }}>{screen.title}</div><div style={{ fontSize: 11, color: t.muted }}>{screen.description || screen.layout || "Custom screen"}</div></Card>
          <Btn t={t} label="Action" />
        </div>
      );
  }
}

export function PhoneMockup({ spec, screenId, dark, landscape }: { spec: AppSpec; screenId: string; dark?: boolean; landscape?: boolean }) {
  const screen = spec.screens.find((s) => s.id === screenId) ?? spec.screens[0];
  if (!screen) return null;
  const t = mockTheme(spec, dark);
  const nav = spec.screens.filter((s) => s.in_bottom_nav);
  const isMain = nav.some((n) => n.id === screen.id);
  const showNav = isMain && spec.design.navigation === "bottom";
  const showTabs = isMain && spec.design.navigation === "tabs";
  const showMenu = isMain && spec.design.navigation === "drawer";
  const bg = spec.design.gradient_background ? `linear-gradient(180deg, ${t.primary}55, ${t.bg} 45%, ${t.secondary}44)` : t.bg;
  const fontFamily = spec.design.font_family === "mono" ? "var(--mono)" : spec.design.font_family === "serif" ? "Georgia, serif" : "Roboto, Inter, sans-serif";
  return (
    <div style={{ position: "relative", paddingTop: 26 }}>
      <div className="mock-label">Mockup preview — not the running app</div>
      <div className={`phone ${landscape ? "landscape" : ""}`}>
        <div className="notch" />
        <div className="screen" style={{ background: bg, color: t.text, fontFamily }}>
          <div style={{ height: 34 }} />
          <div style={{ padding: `6px ${t.spacing}px 10px`, display: "flex", alignItems: "center", gap: 8 }}>
            {showMenu && <span style={{ fontSize: 16 }} title="Opens the navigation drawer">☰</span>}
            {!isMain && screen.kind !== "login" && <span style={{ fontSize: 16 }}>←</span>}
            <div style={{ fontSize: spec.design.style === "ios" && showNav ? 24 : 17, fontWeight: spec.design.title_weight, flex: 1 }}>{screen.title}</div>
          </div>
          {showTabs && (
            <div style={{ display: "flex", borderBottom: `1px solid ${t.dark ? "#2a2a30" : "#e4e4ea"}`, marginBottom: 8 }}>
              {nav.map((n) => <div key={n.id} style={{ flex: 1, textAlign: "center", fontSize: 10, padding: "6px 2px", color: n.id === screen.id ? t.primary : t.muted, borderBottom: n.id === screen.id ? `2px solid ${t.primary}` : "2px solid transparent", whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>{n.title}</div>)}
            </div>
          )}
          <div style={{ flex: 1, overflow: "hidden", padding: `0 ${t.spacing}px` }}><Body spec={spec} screen={screen} t={t} /></div>
          {screen.kind === "list" && <div style={{ position: "absolute", right: 16, bottom: showNav ? 76 : 18, width: 48, height: 48, borderRadius: 14, background: t.primary, color: t.onPrimary, display: "flex", alignItems: "center", justifyContent: "center", fontSize: 24 }}>+</div>}
          {showNav && (
            <div style={{ height: 60, display: "flex", background: spec.design.surface_alpha < 1 ? "rgba(127,127,127,.12)" : t.surface, borderTop: `1px solid ${t.dark ? "#2a2a30" : "#e4e4ea"}` }}>
              {nav.map((n) => (
                <div key={n.id} style={{ flex: 1, display: "flex", flexDirection: "column", alignItems: "center", justifyContent: "center", gap: 3, fontSize: 10, color: n.id === screen.id ? t.text : t.muted }}>
                  <div style={{ width: 44, height: 22, borderRadius: 11, background: n.id === screen.id ? (t.dark ? "#33384a" : "#e3e1f5") : "none", display: "flex", alignItems: "center", justifyContent: "center" }}>
                    <div style={{ width: 12, height: 12, borderRadius: 3, background: n.id === screen.id ? t.primary : t.muted }} />
                  </div>
                  {n.title}
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
