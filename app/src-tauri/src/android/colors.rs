//! Small color helpers to derive a complete Material 3 color scheme from two brand colors.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb(pub f32, pub f32, pub f32);

impl Rgb {
    pub fn parse(hex: &str) -> Rgb {
        let h = hex.trim().trim_start_matches('#');
        let v = u32::from_str_radix(h, 16).unwrap_or(0x6750A4);
        Rgb(((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0)
    }
    pub fn mix(self, o: Rgb, t: f32) -> Rgb {
        Rgb(self.0 + (o.0 - self.0) * t, self.1 + (o.1 - self.1) * t, self.2 + (o.2 - self.2) * t)
    }
    pub fn lum(self) -> f32 {
        let f = |c: f32| if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        0.2126 * f(self.0) + 0.7152 * f(self.1) + 0.0722 * f(self.2)
    }
    pub fn on(self) -> Rgb {
        if self.lum() > 0.40 { Rgb(0.07, 0.07, 0.08) } else { Rgb(1.0, 1.0, 1.0) }
    }
    /// Kotlin literal: 0xFFRRGGBB
    pub fn kt(self) -> String {
        let c = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u32;
        format!("Color(0xFF{:02X}{:02X}{:02X})", c(self.0), c(self.1), c(self.2))
    }
    pub fn hex(self) -> String {
        let c = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u32;
        format!("#{:02X}{:02X}{:02X}", c(self.0), c(self.1), c(self.2))
    }
}

pub const WHITE: Rgb = Rgb(1.0, 1.0, 1.0);
pub const BLACK: Rgb = Rgb(0.0, 0.0, 0.0);

pub struct Scheme {
    pub entries: Vec<(&'static str, Rgb)>,
}

/// Build light and dark schemes for a style.
pub fn schemes(primary: &str, secondary: &str, style: &str) -> (Scheme, Scheme) {
    schemes_with_background(primary, secondary, style, None)
}

/// Like `schemes`, with an optional background color chosen by the user (used in light and dark mode).
pub fn schemes_with_background(primary: &str, secondary: &str, style: &str, background: Option<&str>) -> (Scheme, Scheme) {
    let p = Rgb::parse(primary);
    let s = Rgb::parse(secondary);
    let tertiary = s.mix(p, 0.5).mix(Rgb(0.9, 0.4, 0.4), 0.25);
    let (bg_l, surf_l, bg_d, surf_d) = match style {
        "minimalist" => (WHITE, WHITE, Rgb(0.04, 0.04, 0.04), Rgb(0.06, 0.06, 0.06)),
        "gaming" => (Rgb(0.95, 0.96, 0.98), WHITE, Rgb(0.03, 0.03, 0.06), Rgb(0.07, 0.07, 0.12)),
        "neumorphism" => (Rgb(0.90, 0.92, 0.95), Rgb(0.90, 0.92, 0.95), Rgb(0.16, 0.18, 0.21), Rgb(0.16, 0.18, 0.21)),
        "ios" => (Rgb(0.95, 0.95, 0.97), WHITE, BLACK, Rgb(0.11, 0.11, 0.12)),
        "modern_saas" => (Rgb(0.98, 0.98, 0.99), WHITE, Rgb(0.04, 0.04, 0.06), Rgb(0.08, 0.08, 0.10)),
        _ => (p.mix(WHITE, 0.96), p.mix(WHITE, 0.98), p.mix(BLACK, 0.92), p.mix(BLACK, 0.88)),
    };
    let (bg_l, surf_l, bg_d, surf_d) = match background {
        Some(b) => {
            let bg = Rgb::parse(b);
            let surf = bg.mix(bg.on(), 0.08);
            (bg, surf, bg, surf)
        }
        None => (bg_l, surf_l, bg_d, surf_d),
    };
    let light = build(p, s, tertiary, bg_l, surf_l, background.map(|b| Rgb::parse(b).lum() < 0.4).unwrap_or(false));
    let pd = p.mix(WHITE, 0.30);
    let sd = s.mix(WHITE, 0.30);
    let dark = build(pd, sd, tertiary.mix(WHITE, 0.3), bg_d, surf_d, background.map(|b| Rgb::parse(b).lum() < 0.4).unwrap_or(true));
    (light, dark)
}

fn build(p: Rgb, s: Rgb, t: Rgb, bg: Rgb, surf: Rgb, dark: bool) -> Scheme {
    let toward = if dark { BLACK } else { WHITE };
    let pc = p.mix(toward, if dark { 0.55 } else { 0.75 });
    let sc = s.mix(toward, if dark { 0.55 } else { 0.75 });
    let tc = t.mix(toward, if dark { 0.55 } else { 0.75 });
    let on_bg = bg.on();
    let sv = surf.mix(p, if dark { 0.12 } else { 0.08 }).mix(if dark { WHITE } else { BLACK }, 0.04);
    let outline = on_bg.mix(bg, 0.55);
    let err = if dark { Rgb(1.0, 0.71, 0.67) } else { Rgb(0.73, 0.10, 0.10) };
    Scheme {
        entries: vec![
            ("primary", p), ("onPrimary", p.on()), ("primaryContainer", pc), ("onPrimaryContainer", pc.on()),
            ("secondary", s), ("onSecondary", s.on()), ("secondaryContainer", sc), ("onSecondaryContainer", sc.on()),
            ("tertiary", t), ("onTertiary", t.on()), ("tertiaryContainer", tc), ("onTertiaryContainer", tc.on()),
            ("background", bg), ("onBackground", on_bg), ("surface", surf), ("onSurface", surf.on()),
            ("surfaceVariant", sv), ("onSurfaceVariant", sv.on().mix(sv, 0.25)), ("outline", outline),
            ("outlineVariant", outline.mix(bg, 0.5)), ("error", err), ("onError", err.on()),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn contrast() {
        assert_eq!(Rgb::parse("#FFFFFF").on(), Rgb(0.07, 0.07, 0.08));
        assert_eq!(Rgb::parse("#000000").on(), WHITE);
        assert_eq!(Rgb::parse("#6750A4").kt(), "Color(0xFF6750A4)");
        let (l, d) = schemes("#6750A4", "#625B71", "material3");
        assert_eq!(l.entries.len(), d.entries.len());
        let (l, _) = schemes_with_background("#6750A4", "#625B71", "material3", Some("#0B1E3F"));
        let bg = l.entries.iter().find(|e| e.0 == "background").unwrap().1;
        let on = l.entries.iter().find(|e| e.0 == "onBackground").unwrap().1;
        assert_eq!(bg.hex(), "#0B1E3F");
        assert_eq!(on, WHITE, "text stays readable on a dark background");
    }
}
