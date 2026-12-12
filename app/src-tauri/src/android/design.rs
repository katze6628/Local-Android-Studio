//! Design styles and the design tokens that are compiled into every generated app (ui/theme/Tokens.kt).
//! The chosen style really changes the generated code: shapes, spacing, elevation, surfaces, typography,
//! navigation look and background.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DesignTokens {
    pub style: String,
    pub corner_radius: u32,
    pub spacing: u32,
    pub card_elevation: u32,
    pub button_height: u32,
    /// filled | tonal | outlined
    pub button_style: String,
    /// elevated | outlined | filled | glass | soft
    pub card_style: String,
    /// 0.0 – 1.0, < 1 makes cards translucent (glassmorphism)
    pub surface_alpha: f32,
    pub border_width: f32,
    pub gradient_background: bool,
    /// sans | serif | mono | rounded
    pub font_family: String,
    pub title_weight: u32,
    pub font_scale: f32,
    /// bottom | rail | none
    pub navigation: String,
    /// filled | outlined | rounded
    pub icon_style: String,
    pub dynamic_color: bool,
    pub default_primary: String,
    pub default_secondary: String,
}

impl Default for DesignTokens {
    fn default() -> Self { DesignTokens::preset("material3") }
}

pub const STYLES: &[(&str, &str, &str)] = &[
    ("material3", "Material Design 3", "Google's current design system: tonal colors, rounded cards, clear hierarchy."),
    ("material_you", "Material You", "Material 3 with dynamic colors from the wallpaper on Android 12+."),
    ("minimalist", "Minimalist", "Lots of white space, thin outlines, no shadows, small radii."),
    ("modern_saas", "Modern SaaS", "Crisp cards, bold headings, indigo accents — like Linear or Vercel."),
    ("glassmorphism", "Glassmorphism", "Translucent frosted cards over a soft gradient background."),
    ("ios", "iOS-inspired", "Large titles, grouped rounded sections, thin separators, outlined buttons."),
    ("dashboard", "Dashboard", "Dense data layout, compact spacing, stat cards and charts."),
    ("gaming", "Gaming", "High-contrast dark UI with neon accents and sharp corners."),
    ("neumorphism", "Neumorphism", "Soft extruded surfaces in one tone with gentle shadows."),
    ("custom", "Custom", "Start from Material 3 and tune every token yourself."),
];

impl DesignTokens {
    pub fn preset(style: &str) -> DesignTokens {
        let base = DesignTokens {
            style: "material3".into(), corner_radius: 12, spacing: 16, card_elevation: 1, button_height: 48,
            button_style: "filled".into(), card_style: "elevated".into(), surface_alpha: 1.0, border_width: 0.0,
            gradient_background: false, font_family: "sans".into(), title_weight: 600, font_scale: 1.0,
            navigation: "bottom".into(), icon_style: "filled".into(), dynamic_color: false,
            default_primary: "#6750A4".into(), default_secondary: "#625B71".into(),
        };
        let s = style.trim().to_lowercase().replace([' ', '-'], "_");
        let t = match s.as_str() {
            "material_you" | "materialyou" => DesignTokens { style: "material_you".into(), corner_radius: 16, card_style: "filled".into(), button_style: "tonal".into(),
                dynamic_color: true, default_primary: "#386A20".into(), default_secondary: "#55624C".into(), ..base },
            "minimalist" | "minimal" => DesignTokens { style: "minimalist".into(), corner_radius: 4, spacing: 20, card_elevation: 0, card_style: "outlined".into(),
                button_style: "outlined".into(), border_width: 1.0, title_weight: 500, icon_style: "outlined".into(),
                default_primary: "#111111".into(), default_secondary: "#6B6B6B".into(), ..base },
            "modern_saas" | "saas" => DesignTokens { style: "modern_saas".into(), corner_radius: 12, card_elevation: 2, title_weight: 700, border_width: 1.0,
                card_style: "outlined".into(), default_primary: "#4F46E5".into(), default_secondary: "#0EA5E9".into(), ..base },
            "glassmorphism" | "glass" => DesignTokens { style: "glassmorphism".into(), corner_radius: 20, card_elevation: 0, card_style: "glass".into(),
                surface_alpha: 0.55, border_width: 1.0, gradient_background: true, button_style: "tonal".into(),
                default_primary: "#7C3AED".into(), default_secondary: "#06B6D4".into(), ..base },
            "ios" | "ios_inspired" | "cupertino" => DesignTokens { style: "ios".into(), corner_radius: 10, card_elevation: 0, card_style: "filled".into(),
                button_style: "tonal".into(), title_weight: 700, button_height: 44, icon_style: "outlined".into(),
                default_primary: "#007AFF".into(), default_secondary: "#5856D6".into(), ..base },
            "dashboard" => DesignTokens { style: "dashboard".into(), corner_radius: 8, spacing: 12, card_elevation: 1, title_weight: 600,
                button_height: 40, default_primary: "#0F766E".into(), default_secondary: "#F59E0B".into(), ..base },
            "gaming" | "game" => DesignTokens { style: "gaming".into(), corner_radius: 2, spacing: 14, card_elevation: 0, card_style: "outlined".into(),
                border_width: 1.5, title_weight: 800, font_family: "mono".into(), default_primary: "#22D3EE".into(),
                default_secondary: "#F472B6".into(), gradient_background: true, ..base },
            "neumorphism" | "neumorphic" => DesignTokens { style: "neumorphism".into(), corner_radius: 18, spacing: 18, card_elevation: 6,
                card_style: "soft".into(), button_style: "tonal".into(), default_primary: "#5B7DB1".into(),
                default_secondary: "#8A9BB8".into(), ..base },
            "custom" => DesignTokens { style: "custom".into(), ..base },
            _ => base,
        };
        t.clamped()
    }

    pub fn clamped(mut self) -> Self {
        self.corner_radius = self.corner_radius.min(32);
        self.spacing = self.spacing.clamp(4, 32);
        self.card_elevation = self.card_elevation.min(12);
        self.button_height = self.button_height.clamp(36, 64);
        self.surface_alpha = self.surface_alpha.clamp(0.2, 1.0);
        self.border_width = self.border_width.clamp(0.0, 4.0);
        self.font_scale = self.font_scale.clamp(0.8, 1.4);
        self.title_weight = (self.title_weight / 100 * 100).clamp(300, 900);
        for (v, allowed, d) in [
            (&mut self.button_style, &["filled", "tonal", "outlined"][..], "filled"),
            (&mut self.card_style, &["elevated", "outlined", "filled", "glass", "soft"][..], "elevated"),
            (&mut self.font_family, &["sans", "serif", "mono", "rounded"][..], "sans"),
            (&mut self.navigation, &["bottom", "drawer", "tabs", "rail", "none"][..], "bottom"),
            (&mut self.icon_style, &["filled", "outlined", "rounded"][..], "filled"),
        ] {
            if !allowed.contains(&v.as_str()) { *v = d.to_string(); }
        }
        self
    }
}
