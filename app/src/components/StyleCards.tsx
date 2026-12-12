import type { DesignStyle } from "../lib/types";

/** Visual preview cards for the design styles (drawn from the real tokens). */
export function StyleCards({ styles, value, onChange }: { styles: DesignStyle[]; value: string; onChange: (id: string) => void }) {
  return (
    <div className="grid g4" style={{ gridTemplateColumns: "repeat(5, minmax(0, 1fr))" }}>
      {styles.map((s) => {
        const t = s.tokens;
        const dark = s.id === "gaming" || s.id === "glassmorphism";
        const bg = s.id === "neumorphism" ? "#e6ebf1" : s.id === "minimalist" ? "#ffffff" : s.id === "ios" ? "#f2f2f7" : dark ? "#0d0d16" : "#f7f5fb";
        const surface = s.id === "glassmorphism" ? "rgba(255,255,255,.14)" : s.id === "neumorphism" ? "#e6ebf1" : dark ? "#191926" : "#ffffff";
        const card: React.CSSProperties = { background: surface, borderRadius: Math.min(t.corner_radius, 14) };
        if (t.card_style === "outlined") card.border = `1px solid ${dark ? t.default_primary : "#d6d6de"}`;
        if (t.card_style === "elevated") card.boxShadow = "0 1px 3px rgba(0,0,0,.15)";
        if (t.card_style === "soft") card.boxShadow = "3px 3px 6px #c3c8cf, -3px -3px 6px #ffffff";
        if (t.card_style === "glass") card.border = "1px solid rgba(255,255,255,.25)";
        const btn: React.CSSProperties = { borderRadius: Math.min(t.corner_radius, 12) };
        if (t.button_style === "filled") btn.background = t.default_primary;
        if (t.button_style === "tonal") btn.background = t.default_primary + "55";
        if (t.button_style === "outlined") btn.border = `1.5px solid ${t.default_primary}`;
        const pvBg = t.gradient_background ? `linear-gradient(160deg, ${t.default_primary}aa, ${bg} 55%, ${t.default_secondary}99)` : bg;
        return (
          <div key={s.id} className={`panel style-card card-click ${value === s.id ? "selected" : ""}`} onClick={() => onChange(s.id)}>
            <div className="pv" style={{ background: pvBg }}>
              <div className="c" style={{ ...card, width: "100%" }} />
              <div style={{ display: "flex", gap: 6 }}>
                <div className="c" style={{ ...card, flex: 1, height: 34 }} />
                <div className="c" style={{ ...card, flex: 1, height: 34 }} />
              </div>
              <div className="b" style={btn} />
            </div>
            <div className="name">{s.name}</div>
            <div className="desc">{s.description}</div>
          </div>
        );
      })}
    </div>
  );
}
