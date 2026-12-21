#![allow(dead_code)]

use eframe::egui::Color32;
use eframe::egui::Context;
use eframe::egui::ecolor::Hsva;
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub base: Color32,
    pub panel: Color32,
    pub raised: Color32,
    pub floating: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub primary_container: Color32,
    pub on_primary_container: Color32,
    pub secondary: Color32,
    pub on_secondary: Color32,
    pub secondary_container: Color32,
    pub on_secondary_container: Color32,
    pub tertiary: Color32,
    pub on_tertiary: Color32,
    pub tertiary_container: Color32,
    pub on_tertiary_container: Color32,
    pub outline: Color32,
    pub outline_variant: Color32,
    pub surface_variant: Color32,
    pub inverse_surface: Color32,
    pub inverse_on_surface: Color32,
    pub scrim: Color32,
    pub shadow: Color32,
    pub dark: bool,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn blend(first: Color32, second: Color32, amount: f32) -> Color32 {
    first.lerp_to_gamma(second, amount.clamp(0.0, 1.0))
}

fn mix(first: Color32, second: Color32, amount: f32) -> Color32 {
    let channel = |from: u8, to: u8| lerp(from as f32, to as f32, amount).round() as u8;
    Color32::from_rgba_premultiplied(
        channel(first.r(), second.r()),
        channel(first.g(), second.g()),
        channel(first.b(), second.b()),
        channel(first.a(), second.a()),
    )
}

fn lerp(from: f32, to: f32, amount: f32) -> f32 {
    from + (to - from) * amount
}

fn hue_shift(color: Color32, degrees: f32) -> Color32 {
    let mut shifted = Hsva::from(color);
    shifted.h = (shifted.h + degrees / 360.0) % 1.0;
    Color32::from(shifted)
}

pub(crate) fn luminance(color: Color32) -> f32 {
    let linear = eframe::egui::Rgba::from(color);
    0.2126 * linear.r() + 0.7152 * linear.g() + 0.0722 * linear.b()
}

pub(crate) fn contrast(first: Color32, second: Color32) -> f32 {
    let (first, second) = (luminance(first), luminance(second));
    let (light, dark) = if first > second { (first, second) } else { (second, first) };
    (light + 0.05) / (dark + 0.05)
}

pub(crate) fn readable(paint: Color32, light: Color32, dark: Color32) -> Color32 {
    if contrast(paint, light) >= contrast(paint, dark) {
        light
    } else {
        dark
    }
}

/// Composes a premultiplied-alpha `color` over `surface` (alpha blending).
pub(crate) fn compose_over(color: Color32, surface: Color32) -> Color32 {
    let a = color.a() as f32 / 255.0;
    let inv = 1.0 - a;
    Color32::from_rgb(
        (color.r() as f32 + inv * surface.r() as f32).clamp(0.0, 255.0) as u8,
        (color.g() as f32 + inv * surface.g() as f32).clamp(0.0, 255.0) as u8,
        (color.b() as f32 + inv * surface.b() as f32).clamp(0.0, 255.0) as u8,
    )
}

/// Returns a secondary/description color with contrast >= 4.5:1 over `surface`.
pub(crate) fn description_on(surface: Color32) -> Color32 {
    description_on_in(get(), surface)
}

fn description_on_in(palette: Palette, surface: Color32) -> Color32 {
    ensure_contrast(compose_over(palette.muted, surface), palette.text, surface, 4.5)
}

/// Returns a disabled title color with contrast >= 3:1 over `surface`.
pub(crate) fn disabled_title_on(surface: Color32) -> Color32 {
    disabled_title_on_in(get(), surface)
}

fn disabled_title_on_in(palette: Palette, surface: Color32) -> Color32 {
    ensure_contrast(compose_over(palette.muted, surface), palette.text, surface, 3.0)
}

fn ensure_contrast(color: Color32, text: Color32, surface: Color32, target: f32) -> Color32 {
    if contrast(color, surface) >= target {
        return color;
    }
    if contrast(text, surface) >= target {
        return text;
    }
    if contrast(Color32::WHITE, surface) >= contrast(Color32::BLACK, surface) {
        Color32::WHITE
    } else {
        Color32::BLACK
    }
}

pub const ICON_CONTRAST: f32 = 3.0;
pub const DIMMED_CONTRAST: f32 = 2.0;
const DIMMED_TARGET: f32 = 2.3;
const ICON_CHROMA_EPSILON: f64 = 0.002;

pub fn dimmed_on(surface: Color32) -> Color32 {
    dimmed_on_in(get(), surface)
}

fn dimmed_on_in(palette: Palette, surface: Color32) -> Color32 {
    let base = disabled_title_on_in(palette, surface);
    let tone = |factor: f32| compose_over(base.gamma_multiply(factor), surface);
    let (mut low, mut high) = (0.0_f32, 1.0_f32);
    for _ in 0..24 {
        let middle = (low + high) / 2.0;
        if contrast(tone(middle), surface) < DIMMED_TARGET {
            low = middle;
        } else {
            high = middle;
        }
    }
    let mut factor = high;
    while contrast(tone(factor), surface) < DIMMED_CONTRAST && factor < 1.0 {
        factor = (factor + 0.02).min(1.0);
    }
    tone(factor)
}

/// Returns the accent-derived icon color with contrast >= 3:1 over `surface`.
pub fn icon_accent(surface: Color32) -> Color32 {
    icon_accent_in(get(), surface)
}

fn icon_accent_in(palette: Palette, surface: Color32) -> Color32 {
    let accent = palette.accent;
    if contrast(accent, surface) >= ICON_CONTRAST {
        return accent;
    }
    let (lightness, chroma, hue) = rgb_to_oklch((accent.r(), accent.g(), accent.b()));
    let chroma = if chroma < ICON_CHROMA_EPSILON { 0.0 } else { chroma };
    let mut best = ensure_contrast(accent, palette.text, surface, ICON_CONTRAST);
    let mut best_delta = f32::INFINITY;
    for target in [1.0_f64, 0.0_f64] {
        if contrast(oklch_color(target, chroma, hue), surface) < ICON_CONTRAST {
            continue;
        }
        let (mut low, mut high) = if target > lightness {
            (lightness, target)
        } else {
            (target, lightness)
        };
        for _ in 0..24 {
            let middle = (low + high) / 2.0;
            if contrast(oklch_color(middle, chroma, hue), surface) >= ICON_CONTRAST {
                if target > lightness {
                    high = middle;
                } else {
                    low = middle;
                }
            } else if target > lightness {
                low = middle;
            } else {
                high = middle;
            }
        }
        let candidate_lightness = if target > lightness { high } else { low };
        let candidate = oklch_color(candidate_lightness, chroma, hue);
        if contrast(candidate, surface) < ICON_CONTRAST {
            continue;
        }
        let delta = (candidate_lightness - lightness).abs() as f32;
        if delta < best_delta {
            best_delta = delta;
            best = candidate;
        }
    }
    best
}

const FALLBACK_ACCENT: (u8, u8, u8) = (0x67, 0x50, 0xA4);

#[derive(Clone, Copy, Debug, PartialEq)]
enum AccentOrder {
    Abgr,
    Argb,
}

fn accent_from_dword(value: u32, order: AccentOrder) -> (u8, u8, u8) {
    let bytes = value.to_le_bytes();
    match order {
        AccentOrder::Abgr => (bytes[0], bytes[1], bytes[2]),
        AccentOrder::Argb => (bytes[2], bytes[1], bytes[0]),
    }
}

fn srgb_to_linear(channel: u8) -> f64 {
    let value = channel as f64 / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn encode_channel(value: f64) -> u8 {
    let value = value.clamp(0.0, 1.0);
    let encoded = if value <= 0.0031308 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round() as u8
}

fn rgb_to_oklch(color: (u8, u8, u8)) -> (f64, f64, f64) {
    let lr = srgb_to_linear(color.0);
    let lg = srgb_to_linear(color.1);
    let lb = srgb_to_linear(color.2);
    let cl = (0.4122214708 * lr + 0.5363325363 * lg + 0.0514459929 * lb).cbrt();
    let cm = (0.2119034982 * lr + 0.6806995451 * lg + 0.1073969566 * lb).cbrt();
    let cs = (0.0883024619 * lr + 0.2817188376 * lg + 0.6299787005 * lb).cbrt();
    let lum = 0.2104542553 * cl + 0.7936177850 * cm - 0.0040720468 * cs;
    let lab_a = 1.9779984951 * cl - 2.4285922050 * cm + 0.4505937099 * cs;
    let lab_b = 0.0259040371 * cl + 0.7827717662 * cm - 0.8086757660 * cs;
    let hue = lab_b.atan2(lab_a).to_degrees();
    let hue = if hue < 0.0 { hue + 360.0 } else { hue };
    (lum, (lab_a * lab_a + lab_b * lab_b).sqrt(), hue)
}

fn oklch_to_rgb(lum: f64, chroma: f64, hue: f64) -> (u8, u8, u8) {
    let radians = hue.to_radians();
    let mut chroma = chroma;
    let mut channels = (0, 0, 0);
    for _ in 0..24 {
        let a = chroma * radians.cos();
        let b = chroma * radians.sin();
        let q1 = lum + 0.3963377774 * a + 0.2158037573 * b;
        let q2 = lum - 0.1055613458 * a - 0.0638541728 * b;
        let q3 = lum - 0.0894841775 * a - 1.2914855480 * b;
        let c1 = q1 * q1 * q1;
        let c2 = q2 * q2 * q2;
        let c3 = q3 * q3 * q3;
        let red = 4.0767416621 * c1 - 3.3077115913 * c2 + 0.2309699292 * c3;
        let green = -1.2684380046 * c1 + 2.6097574011 * c2 - 0.3413193965 * c3;
        let blue = -0.0041960863 * c1 - 0.7034186147 * c2 + 1.7076147010 * c3;
        channels = (encode_channel(red), encode_channel(green), encode_channel(blue));
        if (-0.001..=1.001).contains(&red) && (-0.001..=1.001).contains(&green) && (-0.001..=1.001).contains(&blue) {
            break;
        }
        chroma *= 0.92;
    }
    channels
}

fn oklch_color(lum: f64, chroma: f64, hue: f64) -> Color32 {
    let (red, green, blue) = oklch_to_rgb(lum, chroma, hue);
    rgb((red as u32) << 16 | (green as u32) << 8 | blue as u32)
}

fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

fn windows_palette(accent: (u8, u8, u8)) -> Palette {
    let (_, chroma, hue) = rgb_to_oklch(accent);
    let strength = if chroma < 0.025 { 0.25 } else { 1.0 };
    let tertiary_hue = (hue + 60.0) % 360.0;
    let tone = |lum: f64, tint: f64, angle: f64| oklch_color(lum, tint * strength, angle);
    let surface = tone(0.17, 0.012, hue);
    let on_surface = tone(0.92, 0.010, hue);
    let on_variant = tone(0.80, 0.020, hue);
    let outline = tone(0.62, 0.020, hue);
    let primary = tone(0.80, 0.120, hue);
    let secondary = tone(0.80, 0.040, hue);
    let tertiary = tone(0.80, 0.080, tertiary_hue);
    let primary_container = tone(0.36, 0.100, hue);
    let secondary_container = tone(0.38, 0.040, hue);
    let tertiary_container = tone(0.38, 0.080, tertiary_hue);
    let on_primary = tone(0.25, 0.090, hue);
    let on_secondary = tone(0.25, 0.040, hue);
    let on_tertiary = tone(0.25, 0.070, tertiary_hue);
    let on_primary_container = tone(0.91, 0.050, hue);
    let on_secondary_container = tone(0.91, 0.030, hue);
    let on_tertiary_container = tone(0.91, 0.050, tertiary_hue);
    Palette {
        base: surface,
        panel: tone(0.12, 0.010, hue),
        raised: tone(0.24, 0.018, hue),
        floating: tone(0.29, 0.020, hue),
        text: on_surface,
        muted: with_alpha(on_variant, 210),
        faint: with_alpha(outline, 150),
        accent: primary,
        on_accent: on_primary,
        primary_container,
        on_primary_container,
        secondary,
        on_secondary,
        secondary_container,
        on_secondary_container,
        tertiary,
        on_tertiary,
        tertiary_container,
        on_tertiary_container,
        outline,
        outline_variant: blend(surface, outline, 0.4),
        surface_variant: blend(surface, on_variant, 0.28),
        inverse_surface: on_surface,
        inverse_on_surface: surface,
        scrim: Palette::ORIGINAL.scrim,
        shadow: Palette::ORIGINAL.shadow,
        dark: true,
    }
}

fn cover_primary(tint: Color32, base: Palette) -> Color32 {
    let mut shifted = Hsva::from(tint);
    shifted.s = (shifted.s * 1.5).min(0.8);
    shifted.v = if base.dark { 0.95 } else { 0.55 };
    base.accent.lerp_to_gamma(Color32::from(shifted), 0.9)
}

impl Palette {
    pub const ORIGINAL: Palette = Palette {
        base: rgb(0x0E0F12),
        panel: rgb(0x0A0B0D),
        raised: rgb(0x1A1B20),
        floating: rgb(0x1B1C21),
        text: rgb(0xECEDEF),
        muted: Color32::from_rgba_premultiplied(166, 166, 166, 166),
        faint: Color32::from_rgba_premultiplied(122, 122, 122, 122),
        accent: rgb(0xF4623F),
        on_accent: rgb(0x1A0A05),
        primary_container: rgb(0x6E2E19),
        on_primary_container: rgb(0xFFDBCF),
        secondary: rgb(0xE7B9A5),
        on_secondary: rgb(0x45291E),
        secondary_container: rgb(0x54352A),
        on_secondary_container: rgb(0xFFDBD0),
        tertiary: rgb(0xD9C0E8),
        on_tertiary: rgb(0x3B2D48),
        tertiary_container: rgb(0x4A3A58),
        on_tertiary_container: rgb(0xF5DAFF),
        outline: rgb(0x918F9A),
        outline_variant: rgb(0x46464F),
        surface_variant: rgb(0x46464F),
        inverse_surface: rgb(0xECEDEF),
        inverse_on_surface: rgb(0x1A1B20),
        scrim: rgb(0x000000),
        shadow: rgb(0x000000),
        dark: true,
    };

    fn mix(self, other: Palette, amount: f32) -> Palette {
        Palette {
            base: mix(self.base, other.base, amount),
            panel: mix(self.panel, other.panel, amount),
            raised: mix(self.raised, other.raised, amount),
            floating: mix(self.floating, other.floating, amount),
            text: mix(self.text, other.text, amount),
            muted: mix(self.muted, other.muted, amount),
            faint: mix(self.faint, other.faint, amount),
            accent: mix(self.accent, other.accent, amount),
            on_accent: mix(self.on_accent, other.on_accent, amount),
            primary_container: mix(self.primary_container, other.primary_container, amount),
            on_primary_container: mix(self.on_primary_container, other.on_primary_container, amount),
            secondary: mix(self.secondary, other.secondary, amount),
            on_secondary: mix(self.on_secondary, other.on_secondary, amount),
            secondary_container: mix(self.secondary_container, other.secondary_container, amount),
            on_secondary_container: mix(self.on_secondary_container, other.on_secondary_container, amount),
            tertiary: mix(self.tertiary, other.tertiary, amount),
            on_tertiary: mix(self.on_tertiary, other.on_tertiary, amount),
            tertiary_container: mix(self.tertiary_container, other.tertiary_container, amount),
            on_tertiary_container: mix(self.on_tertiary_container, other.on_tertiary_container, amount),
            outline: mix(self.outline, other.outline, amount),
            outline_variant: mix(self.outline_variant, other.outline_variant, amount),
            surface_variant: mix(self.surface_variant, other.surface_variant, amount),
            inverse_surface: mix(self.inverse_surface, other.inverse_surface, amount),
            inverse_on_surface: mix(self.inverse_on_surface, other.inverse_on_surface, amount),
            scrim: mix(self.scrim, other.scrim, amount),
            shadow: mix(self.shadow, other.shadow, amount),
            dark: if amount < 0.5 { self.dark } else { other.dark },
        }
    }
}

fn for_cover(base: Palette, tint: Color32) -> Palette {
    let accent = cover_primary(tint, base);
    let secondary = blend(accent, base.text, 0.45);
    let tertiary = hue_shift(accent, 52.0);
    let primary_container = blend(accent, base.base, 0.78);
    let secondary_container = blend(secondary, base.base, 0.78);
    let tertiary_container = blend(tertiary, base.base, 0.78);
    Palette {
        accent,
        on_accent: readable(accent, base.text, base.base),
        primary_container,
        on_primary_container: readable(primary_container, base.text, base.base),
        secondary,
        on_secondary: readable(secondary, base.text, base.base),
        secondary_container,
        on_secondary_container: readable(secondary_container, base.text, base.base),
        tertiary,
        on_tertiary: readable(tertiary, base.text, base.base),
        tertiary_container,
        on_tertiary_container: readable(tertiary_container, base.text, base.base),
        ..base
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Request {
    Wallpaper,
    Cover(Color32),
    Keep,
}

fn resolve(request: Request, base: Palette, held: Palette) -> Palette {
    match request {
        Request::Wallpaper => base,
        Request::Cover(tint) => for_cover(base, tint),
        Request::Keep => held,
    }
}

struct Transition {
    from: Palette,
    to: Palette,
    started: Instant,
}

const TRANSITION_TIME: Duration = Duration::from_millis(600);

static CURRENT: RwLock<Palette> = RwLock::new(Palette::ORIGINAL);
static ACTIVE: RwLock<Palette> = RwLock::new(Palette::ORIGINAL);
static ACTIVE_GENERATION: AtomicU64 = AtomicU64::new(0);
static TRANSITION: LazyLock<Mutex<Transition>> = LazyLock::new(|| {
    Mutex::new(Transition {
        from: Palette::ORIGINAL,
        to: Palette::ORIGINAL,
        started: Instant::now(),
    })
});

#[derive(Deserialize)]
struct Scheme {
    surface: String,
    #[serde(rename = "surfaceContainerLowest")]
    surface_container_lowest: String,
    #[serde(rename = "surfaceContainerHigh")]
    surface_container_high: String,
    #[serde(rename = "surfaceContainerHighest")]
    surface_container_highest: String,
    #[serde(rename = "onSurface")]
    on_surface: String,
    #[serde(rename = "onSurfaceVariant")]
    on_surface_variant: String,
    outline: String,
    primary: String,
    #[serde(rename = "onPrimary")]
    on_primary: String,
    #[serde(rename = "primaryContainer")]
    primary_container: Option<String>,
    #[serde(rename = "onPrimaryContainer")]
    on_primary_container: Option<String>,
    secondary: Option<String>,
    #[serde(rename = "onSecondary")]
    on_secondary: Option<String>,
    #[serde(rename = "secondaryContainer")]
    secondary_container: Option<String>,
    #[serde(rename = "onSecondaryContainer")]
    on_secondary_container: Option<String>,
    tertiary: Option<String>,
    #[serde(rename = "onTertiary")]
    on_tertiary: Option<String>,
    #[serde(rename = "tertiaryContainer")]
    tertiary_container: Option<String>,
    #[serde(rename = "onTertiaryContainer")]
    on_tertiary_container: Option<String>,
    #[serde(rename = "outlineVariant")]
    outline_variant: Option<String>,
    #[serde(rename = "surfaceVariant")]
    surface_variant: Option<String>,
    #[serde(rename = "inverseSurface")]
    inverse_surface: Option<String>,
    #[serde(rename = "inverseOnSurface")]
    inverse_on_surface: Option<String>,
    scrim: Option<String>,
    shadow: Option<String>,
}

#[derive(Deserialize)]
struct HyprYouColors {
    dark: Scheme,
    light: Scheme,
    is_dark: bool,
}

fn hex(value: &str) -> Option<Color32> {
    let digits = value.trim().trim_start_matches('#');
    if digits.len() != 6 {
        return None;
    }
    u32::from_str_radix(digits, 16).ok().map(rgb)
}

fn hex_alpha(value: &str, alpha: u8) -> Option<Color32> {
    let digits = value.trim().trim_start_matches('#');
    if digits.len() != 6 {
        return None;
    }
    let hex = u32::from_str_radix(digits, 16).ok()?;
    Some(Color32::from_rgba_unmultiplied(
        (hex >> 16) as u8,
        (hex >> 8) as u8,
        hex as u8,
        alpha,
    ))
}

fn role(value: &Option<String>, fallback: Color32) -> Color32 {
    value.as_deref().and_then(hex).unwrap_or(fallback)
}

fn parse(text: &str) -> Option<Palette> {
    let file: HyprYouColors = serde_json::from_str(text).ok()?;
    let scheme = if file.is_dark { &file.dark } else { &file.light };
    let base = hex(&scheme.surface)?;
    let panel = hex(&scheme.surface_container_lowest)?;
    let raised = hex(&scheme.surface_container_high)?;
    let floating = hex(&scheme.surface_container_highest)?;
    let text_color = hex(&scheme.on_surface)?;
    let variant = hex(&scheme.on_surface_variant)?;
    let outline = hex(&scheme.outline)?;
    let primary = hex(&scheme.primary)?;
    let on_primary = hex(&scheme.on_primary)?;
    let primary_container = role(&scheme.primary_container, blend(primary, base, 0.78));
    let secondary = role(&scheme.secondary, blend(primary, variant, 0.45));
    let tertiary = role(&scheme.tertiary, hue_shift(primary, 52.0));
    Some(Palette {
        base,
        panel,
        raised,
        floating,
        text: text_color,
        muted: hex_alpha(&scheme.on_surface_variant, 210)?,
        faint: hex_alpha(&scheme.outline, 150)?,
        accent: primary,
        on_accent: on_primary,
        primary_container,
        on_primary_container: role(&scheme.on_primary_container, blend(primary, text_color, 0.72)),
        secondary,
        on_secondary: role(&scheme.on_secondary, blend(secondary, text_color, 0.72)),
        secondary_container: role(&scheme.secondary_container, blend(secondary, base, 0.78)),
        on_secondary_container: role(&scheme.on_secondary_container, blend(secondary, text_color, 0.72)),
        tertiary,
        on_tertiary: role(&scheme.on_tertiary, blend(tertiary, text_color, 0.72)),
        tertiary_container: role(&scheme.tertiary_container, blend(tertiary, base, 0.78)),
        on_tertiary_container: role(&scheme.on_tertiary_container, blend(tertiary, text_color, 0.72)),
        outline,
        outline_variant: role(&scheme.outline_variant, blend(base, outline, 0.4)),
        surface_variant: role(&scheme.surface_variant, blend(base, variant, 0.28)),
        inverse_surface: role(&scheme.inverse_surface, text_color),
        inverse_on_surface: role(&scheme.inverse_on_surface, base),
        scrim: role(&scheme.scrim, Palette::ORIGINAL.scrim),
        shadow: role(&scheme.shadow, Palette::ORIGINAL.shadow),
        dark: file.is_dark,
    })
}

fn path() -> Option<PathBuf> {
    if let Some(custom) = std::env::var_os("MATERIALFAST_PALETTE") {
        return Some(PathBuf::from(custom));
    }
    let root = match std::env::var_os("XDG_CACHE_HOME") {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(std::env::var_os("HOME")?).join(".cache"),
    };
    Some(root.join("hypryou").join("colors").join("colors.json"))
}

fn source() -> Palette {
    CURRENT.read().map(|palette| *palette).unwrap_or(Palette::ORIGINAL)
}

pub fn load() {
    let palette = path()
        .and_then(|file| std::fs::read_to_string(file).ok())
        .and_then(|text| parse(&text));
    if let Some(palette) = palette
        && let Ok(mut current) = CURRENT.write()
    {
        *current = palette;
    }
}

pub fn init() {
    #[cfg(not(windows))]
    {
        load();
    }
    #[cfg(windows)]
    {
        refresh_windows(true);
    }
    let palette = source();
    if let Ok(mut active) = ACTIVE.write() {
        *active = palette;
    }
    if let Ok(mut transition) = TRANSITION.lock() {
        *transition = Transition {
            from: palette,
            to: palette,
            started: Instant::now(),
        };
    }
    ACTIVE_GENERATION.fetch_add(1, Ordering::Relaxed);
}

pub fn get() -> Palette {
    ACTIVE.read().map(|palette| *palette).unwrap_or_else(|_| source())
}

pub fn generation() -> u64 {
    GENERATION
        .load(Ordering::Relaxed)
        .wrapping_add(ACTIVE_GENERATION.load(Ordering::Relaxed))
}

pub fn sync(ctx: &Context, request: Request) -> u64 {
    let file_generation = poll();
    let base = source();
    let current = get();
    let mut transition = TRANSITION.lock().unwrap();
    let target = resolve(request, base, transition.to);
    if transition.to != target {
        *transition = Transition {
            from: current,
            to: target,
            started: Instant::now(),
        };
    }
    let elapsed = transition.started.elapsed().as_secs_f32();
    let progress = if crate::motion::suppressed() {
        1.0
    } else {
        (elapsed / TRANSITION_TIME.as_secs_f32()).min(1.0)
    };
    let eased = progress * progress * (3.0 - 2.0 * progress);
    let next = if progress >= 1.0 {
        transition.to
    } else {
        transition.from.mix(transition.to, eased)
    };
    drop(transition);
    if let Ok(mut active) = ACTIVE.write()
        && *active != next
    {
        *active = next;
        ACTIVE_GENERATION.fetch_add(1, Ordering::Relaxed);
    }
    if progress < 1.0 {
        ctx.request_repaint();
    }
    file_generation.wrapping_add(ACTIVE_GENERATION.load(Ordering::Relaxed))
}

struct PollState {
    next_check: Instant,
    last_modified: Option<SystemTime>,
}

static POLL: LazyLock<Mutex<PollState>> = LazyLock::new(|| {
    Mutex::new(PollState {
        next_check: Instant::now(),
        last_modified: None,
    })
});
static GENERATION: AtomicU64 = AtomicU64::new(0);

#[cfg(windows)]
struct WindowsState {
    accent: Option<(u8, u8, u8)>,
    palette: Palette,
}

#[cfg(windows)]
static WINDOWS: LazyLock<Mutex<WindowsState>> = LazyLock::new(|| {
    Mutex::new(WindowsState {
        accent: None,
        palette: windows_palette(FALLBACK_ACCENT),
    })
});

#[cfg(windows)]
const DWM_PATH: &str = r"Software\Microsoft\Windows\DWM";
#[cfg(windows)]
const ACCENT_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";
#[cfg(windows)]
const HKEY_CURRENT_USER: isize = 0x80000001u32 as i32 as isize;
#[cfg(windows)]
const KEY_READ: u32 = 0x0002_0019;
#[cfg(windows)]
const REG_DWORD: u32 = 4;
#[cfg(windows)]
const ERROR_SUCCESS: i32 = 0;

#[cfg(windows)]
#[allow(non_snake_case)]
#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegOpenKeyExW(h_key: isize, sub_key: *const u16, options: u32, sam_desired: u32, result: *mut isize) -> i32;
    fn RegQueryValueExW(
        key: isize,
        value_name: *const u16,
        reserved: *const u32,
        value_type: *mut u32,
        data: *mut u8,
        data_size: *mut u32,
    ) -> i32;
    fn RegCloseKey(key: isize) -> i32;
}

#[cfg(windows)]
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn read_reg_dword(path: &str, name: &str) -> Option<u32> {
    let path = wide(path);
    let name = wide(name);
    let mut key: isize = 0;
    let opened = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_READ, &raw mut key) };
    if opened != ERROR_SUCCESS {
        return None;
    }
    let mut value_type = 0u32;
    let mut size = 0u32;
    let queried = unsafe {
        RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null::<u32>(),
            &raw mut value_type,
            std::ptr::null_mut::<u8>(),
            &raw mut size,
        )
    };
    if queried != ERROR_SUCCESS || value_type != REG_DWORD || size != 4 {
        unsafe { RegCloseKey(key) };
        return None;
    }
    let mut bytes = [0u8; 4];
    let mut size = 4u32;
    let queried = unsafe {
        RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null::<u32>(),
            &raw mut value_type,
            bytes.as_mut_ptr(),
            &raw mut size,
        )
    };
    unsafe { RegCloseKey(key) };
    if queried != ERROR_SUCCESS || value_type != REG_DWORD || size != 4 {
        return None;
    }
    Some(u32::from_le_bytes(bytes))
}

#[cfg(windows)]
fn read_windows_accent() -> Option<(u8, u8, u8)> {
    read_reg_dword(DWM_PATH, "AccentColor")
        .map(|value| accent_from_dword(value, AccentOrder::Abgr))
        .or_else(|| read_reg_dword(ACCENT_PATH, "AccentColorMenu").map(|value| accent_from_dword(value, AccentOrder::Abgr)))
        .or_else(|| read_reg_dword(DWM_PATH, "ColorizationColor").map(|value| accent_from_dword(value, AccentOrder::Argb)))
}

#[cfg(windows)]
fn apply_windows_accent(accent: (u8, u8, u8)) -> u64 {
    let Ok(mut state) = WINDOWS.lock() else {
        return 0;
    };
    if state.accent == Some(accent) {
        return 0;
    }
    state.accent = Some(accent);
    state.palette = windows_palette(accent);
    let palette = state.palette;
    drop(state);
    if let Ok(mut current) = CURRENT.write() {
        *current = palette;
    }
    GENERATION.fetch_add(1, Ordering::Relaxed)
}

#[cfg(windows)]
fn refresh_windows(initial: bool) -> u64 {
    if let Some(accent) = read_windows_accent() {
        return apply_windows_accent(accent);
    }
    if initial {
        let unknown = WINDOWS.lock().is_ok_and(|state| state.accent.is_none());
        if unknown {
            return apply_windows_accent(FALLBACK_ACCENT);
        }
    }
    0
}

pub fn poll() -> u64 {
    let now = Instant::now();
    if let Ok(mut state) = POLL.lock()
        && now >= state.next_check
    {
        state.next_check = now + Duration::from_secs(1);
        #[cfg(windows)]
        {
            refresh_windows(false);
        }
        #[cfg(not(windows))]
        {
            if let Some(file) = path() {
                let modified = std::fs::metadata(&file).ok().and_then(|meta| meta.modified().ok());
                if modified != state.last_modified {
                    state.last_modified = modified;
                    load();
                    GENERATION.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
    }
    GENERATION.load(Ordering::Relaxed)
}

pub fn base() -> Color32 {
    get().base
}

pub fn panel() -> Color32 {
    get().panel
}

pub fn raised() -> Color32 {
    get().raised
}

pub fn floating() -> Color32 {
    get().floating
}

pub fn text() -> Color32 {
    get().text
}

pub fn muted() -> Color32 {
    get().muted
}

pub fn faint() -> Color32 {
    get().faint
}

pub fn accent() -> Color32 {
    get().accent
}

pub fn primary() -> Color32 {
    get().accent
}

pub fn on_primary() -> Color32 {
    get().on_accent
}

pub fn on_accent() -> Color32 {
    get().on_accent
}

pub fn primary_container() -> Color32 {
    get().primary_container
}

pub fn on_primary_container() -> Color32 {
    get().on_primary_container
}

pub fn secondary() -> Color32 {
    get().secondary
}

pub fn on_secondary() -> Color32 {
    get().on_secondary
}

pub fn secondary_container() -> Color32 {
    get().secondary_container
}

pub fn on_secondary_container() -> Color32 {
    get().on_secondary_container
}

pub fn tertiary() -> Color32 {
    get().tertiary
}

pub fn on_tertiary() -> Color32 {
    get().on_tertiary
}

pub fn tertiary_container() -> Color32 {
    get().tertiary_container
}

pub fn on_tertiary_container() -> Color32 {
    get().on_tertiary_container
}

pub fn outline() -> Color32 {
    get().outline
}

pub fn outline_variant() -> Color32 {
    get().outline_variant
}

pub fn surface_variant() -> Color32 {
    get().surface_variant
}

pub fn inverse_surface() -> Color32 {
    get().inverse_surface
}

pub fn inverse_on_surface() -> Color32 {
    get().inverse_on_surface
}

pub fn scrim() -> Color32 {
    get().scrim
}

pub fn shadow() -> Color32 {
    get().shadow
}

pub fn dark() -> bool {
    get().dark
}

pub fn surface() -> Color32 {
    get().base
}

pub fn surface_high() -> Color32 {
    get().raised
}

pub fn glass() -> Color32 {
    get().floating
}

pub fn glass_stroke() -> Color32 {
    translucent(get().outline_variant, 0.32)
}

pub fn emphasis() -> Color32 {
    get().accent
}

pub fn quiet() -> Color32 {
    get().muted
}

pub fn danger() -> Color32 {
    get().tertiary
}

pub fn success() -> Color32 {
    get().tertiary
}

pub fn translucent(color: Color32, opacity: f32) -> Color32 {
    let opacity = (opacity.clamp(0.0, 1.0) * 255.0) as u8;
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), opacity)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_hex_colors() {
        assert_eq!(hex("#D0BCFF"), Some(rgb(0xD0BCFF)));
        assert_eq!(hex("d0bcff"), Some(rgb(0xD0BCFF)));
        assert_eq!(hex("nope"), None);
    }

    #[test]
    fn rejects_incomplete_palette() {
        assert!(parse("{\"dark\":{\"surface\":\"#000000\"}}").is_none());
    }

    #[test]
    fn picks_dark_or_light_scheme() {
        let scheme = |surface: &str| {
            format!(
                "{{\"surface\":\"{surface}\",\"surfaceContainerLowest\":\"#000000\",\"surfaceContainerHigh\":\"#000000\",\
                 \"surfaceContainerHighest\":\"#000000\",\"onSurface\":\"#000000\",\"onSurfaceVariant\":\"#000000\",\
                 \"outline\":\"#000000\",\"primary\":\"#000000\",\"onPrimary\":\"#000000\"}}"
            )
        };
        let dark = scheme("#191112");
        let light = scheme("#fff8f7");
        let text = format!("{{\"dark\":{dark},\"light\":{light},\"is_dark\":true}}");
        assert_eq!(parse(&text).map(|palette| palette.base), Some(rgb(0x191112)));
        let text = format!("{{\"dark\":{dark},\"light\":{light},\"is_dark\":false}}");
        assert_eq!(parse(&text).map(|palette| palette.base), Some(rgb(0xfff8f7)));
    }

    #[test]
    fn reads_every_expressive_color_role() {
        let Ok(home) = std::env::var("HOME") else { return };
        let source = std::fs::read_to_string(home + "/.cache/hypryou/colors/colors.json");
        let Ok(source) = source else { return };
        let Some(palette) = parse(&source) else { return };
        assert_ne!(palette.primary_container, palette.accent);
        assert_ne!(palette.secondary_container, palette.secondary);
        assert_ne!(palette.tertiary, palette.accent);
        assert_ne!(palette.outline_variant, Color32::TRANSPARENT);
    }

    #[test]
    fn derives_missing_roles_from_the_primary_color() {
        let scheme = |surface: &str| {
            format!(
                "{{\"surface\":\"{surface}\",\"surfaceContainerLowest\":\"#000000\",\"surfaceContainerHigh\":\"#000000\",\
                 \"surfaceContainerHighest\":\"#000000\",\"onSurface\":\"#ffffff\",\"onSurfaceVariant\":\"#aaaaaa\",\
                 \"outline\":\"#888888\",\"primary\":\"#bfc1ff\",\"onPrimary\":\"#282a60\"}}"
            )
        };
        let text = format!(
            "{{\"dark\":{},\"light\":{},\"is_dark\":true}}",
            scheme("#131318"),
            scheme("#fbf8ff")
        );
        let palette = parse(&text).unwrap();
        assert_eq!(palette.primary_container, blend(rgb(0xbfc1ff), rgb(0x131318), 0.78));
        assert_eq!(palette.tertiary, hue_shift(rgb(0xbfc1ff), 52.0));
    }

    #[test]
    fn a_cover_changes_the_tonal_roles_but_not_the_wallpaper_surfaces() {
        let base = Palette::ORIGINAL;
        let cover = for_cover(base, rgb(0x00A0FF));
        assert_ne!(cover.accent, base.accent);
        assert_ne!(cover.secondary, base.secondary);
        assert_ne!(cover.tertiary, base.tertiary);
        assert_eq!(cover.base, base.base);
        assert_eq!(cover.panel, base.panel);
        assert_eq!(cover.raised, base.raised);
        assert_eq!(cover.text, base.text);
        assert_eq!(cover.muted, base.muted);
        assert_eq!(cover.outline, base.outline);
    }

    #[test]
    fn cover_roles_keep_readable_on_colors() {
        for tint in [rgb(0xFF0000), rgb(0x00FF00), rgb(0x0000FF), rgb(0x808080), rgb(0xF0F0F0)] {
            let cover = for_cover(Palette::ORIGINAL, tint);
            assert!(contrast(cover.accent, cover.on_accent) >= 4.5, "accent {tint:?}");
            assert!(
                contrast(cover.primary_container, cover.on_primary_container) >= 4.5,
                "primary container {tint:?}"
            );
            assert!(
                contrast(cover.secondary_container, cover.on_secondary_container) >= 4.5,
                "secondary container {tint:?}"
            );
            assert!(
                contrast(cover.tertiary_container, cover.on_tertiary_container) >= 4.5,
                "tertiary container {tint:?}"
            );
        }
    }

    #[test]
    fn a_palette_transition_keeps_alpha_and_reaches_both_endpoints() {
        let base = Palette::ORIGINAL;
        let cover = for_cover(base, rgb(0x00A0FF));
        assert_eq!(base.mix(cover, 0.0), base);
        assert_eq!(base.mix(cover, 1.0), cover);
        let middle = base.mix(cover, 0.5);
        assert_eq!(middle.muted.a(), base.muted.a());
        assert_eq!(middle.faint.a(), base.faint.a());
        assert_ne!(middle.accent, base.accent);
        assert_ne!(middle.accent, cover.accent);
    }

    #[test]
    fn a_current_song_keeps_its_cover_palette_without_a_playback_state() {
        let base = Palette::ORIGINAL;
        let cover = for_cover(base, rgb(0x00A0FF));
        assert_eq!(resolve(Request::Cover(rgb(0x00A0FF)), base, cover), cover);
        assert_eq!(resolve(Request::Keep, base, cover), cover);
        assert_ne!(resolve(Request::Wallpaper, base, cover), cover);
        assert_eq!(resolve(Request::Wallpaper, base, cover), base);
    }

    #[test]
    fn a_song_without_a_loaded_cover_holds_the_previous_palette() {
        let base = Palette::ORIGINAL;
        let first = for_cover(base, rgb(0x00A0FF));
        let held = resolve(Request::Keep, base, first);
        assert_eq!(held, first);
        assert_ne!(held, base);
        let second = resolve(Request::Cover(rgb(0xFF00A0)), base, held);
        assert_ne!(second, held);
        assert_ne!(second, base);
    }

    #[test]
    fn registry_dwords_use_the_powershell_byte_orders() {
        assert_eq!(accent_from_dword(0xFFA45067, AccentOrder::Abgr), (0x67, 0x50, 0xA4));
        assert_eq!(accent_from_dword(0xFF6750A4, AccentOrder::Argb), (0x67, 0x50, 0xA4));
    }

    #[test]
    fn registry_dwords_ignore_their_alpha_byte() {
        assert_eq!(accent_from_dword(0x00A45067, AccentOrder::Abgr), (0x67, 0x50, 0xA4));
        assert_eq!(accent_from_dword(0x806750A4, AccentOrder::Argb), (0x67, 0x50, 0xA4));
    }

    #[test]
    fn oklch_conversion_round_trips_representative_colors() {
        let colors = [
            (0x67u8, 0x50u8, 0xA4u8),
            (255, 255, 255),
            (18, 18, 18),
            (0, 160, 255),
            (240, 98, 63),
        ];
        for color in colors {
            let (lum, chroma, hue) = rgb_to_oklch(color);
            let back = oklch_to_rgb(lum, chroma, hue);
            assert!(back.0.abs_diff(color.0) <= 2, "{color:?} -> {back:?}");
            assert!(back.1.abs_diff(color.1) <= 2, "{color:?} -> {back:?}");
            assert!(back.2.abs_diff(color.2) <= 2, "{color:?} -> {back:?}");
        }
    }

    #[test]
    fn windows_palette_uses_a_sixty_degree_tertiary_hue() {
        let (_, _, hue) = rgb_to_oklch(FALLBACK_ACCENT);
        let palette = windows_palette(FALLBACK_ACCENT);
        assert_eq!(palette.tertiary, oklch_color(0.80, 0.080, (hue + 60.0) % 360.0));
        assert_eq!(palette.tertiary_container, oklch_color(0.38, 0.080, (hue + 60.0) % 360.0));
    }

    #[test]
    fn near_gray_accents_stay_neutral() {
        let palette = windows_palette((128, 128, 128));
        let spread = |color: Color32| {
            let high = color.r().max(color.g()).max(color.b());
            let low = color.r().min(color.g()).min(color.b());
            high - low
        };
        let vivid_spread = spread(windows_palette((0, 160, 255)).accent);
        assert!(spread(palette.accent) <= 32, "{:?}", palette.accent);
        assert!(spread(palette.accent) < vivid_spread / 2, "{:?}", palette.accent);
        assert!(spread(palette.secondary) <= 12, "{:?}", palette.secondary);
    }

    #[test]
    fn windows_palette_has_every_role() {
        let palette = windows_palette(FALLBACK_ACCENT);
        assert!(palette.dark);
        assert_ne!(palette.base, palette.panel);
        assert_ne!(palette.panel, palette.raised);
        assert_ne!(palette.raised, palette.floating);
        assert_eq!(palette.muted.a(), 210);
        assert_eq!(palette.faint.a(), 150);
        assert_ne!(palette.accent, palette.secondary);
        assert_ne!(palette.secondary, palette.tertiary);
        assert_ne!(palette.on_accent, palette.on_secondary);
        assert_ne!(palette.on_secondary, palette.on_tertiary);
    }

    #[test]
    fn windows_palette_roles_are_readable() {
        for accent in [FALLBACK_ACCENT, (128, 128, 128), (0, 160, 255), (240, 98, 63)] {
            let palette = windows_palette(accent);
            assert!(contrast(palette.accent, palette.on_accent) >= 4.5, "accent {accent:?}");
            assert!(contrast(palette.secondary, palette.on_secondary) >= 4.5, "secondary {accent:?}");
            assert!(contrast(palette.tertiary, palette.on_tertiary) >= 4.5, "tertiary {accent:?}");
            assert!(
                contrast(palette.primary_container, palette.on_primary_container) >= 4.5,
                "primary container {accent:?}"
            );
            assert!(
                contrast(palette.secondary_container, palette.on_secondary_container) >= 4.5,
                "secondary container {accent:?}"
            );
            assert!(
                contrast(palette.tertiary_container, palette.on_tertiary_container) >= 4.5,
                "tertiary container {accent:?}"
            );
        }
    }

    struct PaletteSpec {
        surface: &'static str,
        lowest: &'static str,
        high: &'static str,
        highest: &'static str,
        on: &'static str,
        variant: &'static str,
        outline: &'static str,
        primary: &'static str,
        dark: bool,
    }

    fn parsed_palette(spec: PaletteSpec) -> Palette {
        let scheme = format!(
            "{{\"surface\":\"{}\",\"surfaceContainerLowest\":\"{}\",\"surfaceContainerHigh\":\"{}\",\
             \"surfaceContainerHighest\":\"{}\",\"onSurface\":\"{}\",\"onSurfaceVariant\":\"{}\",\
             \"outline\":\"{}\",\"primary\":\"{}\",\"onPrimary\":\"{}\"}}",
            spec.surface, spec.lowest, spec.high, spec.highest, spec.on, spec.variant, spec.outline, spec.primary, spec.on
        );
        let json = format!("{{\"dark\":{scheme},\"light\":{scheme},\"is_dark\":{}}}", spec.dark);
        parse(&json).expect("complete test palette")
    }

    fn test_palettes() -> Vec<(&'static str, Palette)> {
        vec![
            ("original-dark", Palette::ORIGINAL),
            (
                "matugen-light",
                parsed_palette(PaletteSpec {
                    surface: "#FDF7F2",
                    lowest: "#FFFFFF",
                    high: "#ECE1DA",
                    highest: "#E6DAD2",
                    on: "#1F1B19",
                    variant: "#4A403B",
                    outline: "#776C66",
                    primary: "#7A4F31",
                    dark: false,
                }),
            ),
            (
                "matugen-dark-blue",
                parsed_palette(PaletteSpec {
                    surface: "#111827",
                    lowest: "#080B12",
                    high: "#1F2937",
                    highest: "#283341",
                    on: "#E5E7EB",
                    variant: "#9CA3AF",
                    outline: "#6B7280",
                    primary: "#8AB4F8",
                    dark: true,
                }),
            ),
            ("windows-orange", windows_palette((0xF4, 0x62, 0x3F))),
            ("windows-violet", windows_palette((0x67, 0x50, 0xA4))),
        ]
    }

    fn surfaces(palette: Palette) -> [(&'static str, Color32); 4] {
        [
            ("base", palette.base),
            ("panel", palette.panel),
            ("raised", palette.raised),
            ("floating", palette.floating),
        ]
    }

    #[test]
    fn description_color_has_min_45_contrast() {
        for (name, palette) in test_palettes() {
            for (surface_name, surface) in surfaces(palette) {
                let c = description_on_in(palette, surface);
                assert!(
                    contrast(c, surface) >= 4.5,
                    "{name}/{surface_name}: description contrast {:.2} < 4.5: c={:02X}{:02X}{:02X} surf={:02X}{:02X}{:02X}",
                    contrast(c, surface),
                    c.r(),
                    c.g(),
                    c.b(),
                    surface.r(),
                    surface.g(),
                    surface.b()
                );
            }
        }
    }

    #[test]
    fn disabled_title_has_min_3_contrast() {
        for (name, palette) in test_palettes() {
            for (surface_name, surface) in surfaces(palette) {
                let c = disabled_title_on_in(palette, surface);
                assert!(
                    contrast(c, surface) >= 3.0,
                    "{name}/{surface_name}: disabled title contrast {:.2} < 3.0",
                    contrast(c, surface)
                );
            }
        }
    }

    #[test]
    fn settings_contrast_ratios_before_and_after() {
        eprintln!("palette/surface        description before -> after   disabled before -> after");
        for (name, palette) in test_palettes() {
            for (surface_name, surface) in surfaces(palette) {
                let before_description = contrast(compose_over(palette.faint, surface), surface);
                let after_description = contrast(description_on_in(palette, surface), surface);
                let before_disabled = contrast(compose_over(palette.muted, surface), surface);
                let after_disabled = contrast(disabled_title_on_in(palette, surface), surface);
                eprintln!(
                    "{name:17}/{surface_name:8} {before_description:>10.2} -> {after_description:<10.2} {before_disabled:>10.2} -> {after_disabled:<10.2}"
                );
                assert!(after_description >= 4.5);
                assert!(after_disabled >= 3.0);
            }
        }
    }

    fn icon_palettes(accent: Color32) -> [(&'static str, Palette); 2] {
        let light = parsed_palette(PaletteSpec {
            surface: "#FDF7F2",
            lowest: "#FFFFFF",
            high: "#ECE1DA",
            highest: "#E6DAD2",
            on: "#1F1B19",
            variant: "#4A403B",
            outline: "#776C66",
            primary: "#7A4F31",
            dark: false,
        });
        [
            (
                "dark",
                Palette {
                    accent,
                    ..Palette::ORIGINAL
                },
            ),
            ("light", Palette { accent, ..light }),
        ]
    }

    fn icon_tints() -> [(&'static str, Color32); 12] {
        [
            ("gray", rgb(0x808080)),
            ("black", rgb(0x000000)),
            ("near-black", rgb(0x050505)),
            ("white", rgb(0xFFFFFF)),
            ("near-white", rgb(0xFAFAFA)),
            ("red", rgb(0xFF0000)),
            ("orange", rgb(0xFF7A00)),
            ("blue", rgb(0x0080FF)),
            ("green", rgb(0x00C853)),
            ("yellow", rgb(0xFFFF00)),
            ("desaturated", rgb(0x8A8F8A)),
            ("neutral-warm", rgb(0xA08C80)),
        ]
    }

    #[test]
    fn icon_accent_has_min_3_contrast_on_every_surface_and_palette() {
        for (tint_name, tint) in icon_tints() {
            for (palette_name, palette) in icon_palettes(tint) {
                for (surface_name, surface) in surfaces(palette) {
                    let icon = icon_accent_in(palette, surface);
                    let ratio = contrast(icon, surface);
                    assert!(
                        ratio >= ICON_CONTRAST,
                        "{tint_name}/{palette_name}/{surface_name}: contrast {ratio:.2} < {ICON_CONTRAST}: icon={:02X}{:02X}{:02X} surface={:02X}{:02X}{:02X}",
                        icon.r(),
                        icon.g(),
                        icon.b(),
                        surface.r(),
                        surface.g(),
                        surface.b()
                    );
                }
            }
        }
    }

    #[test]
    fn icon_accent_preserves_hue_and_keeps_grays_neutral() {
        for (tint_name, tint) in icon_tints() {
            let (_, tint_chroma, tint_hue) = rgb_to_oklch((tint.r(), tint.g(), tint.b()));
            for (palette_name, palette) in icon_palettes(tint) {
                for (surface_name, surface) in surfaces(palette) {
                    let icon = icon_accent_in(palette, surface);
                    let (_, icon_chroma, icon_hue) = rgb_to_oklch((icon.r(), icon.g(), icon.b()));
                    assert!(icon_chroma.is_finite() && icon_hue.is_finite());
                    if tint_chroma >= 0.02 {
                        let delta = ((icon_hue - tint_hue + 540.0) % 360.0) - 180.0;
                        assert!(
                            delta.abs() <= 6.0,
                            "{tint_name}/{palette_name}/{surface_name}: hue moved {delta:.2} degrees"
                        );
                    } else {
                        assert!(
                            icon_chroma <= 0.02,
                            "{tint_name}/{palette_name}/{surface_name}: gray gained chroma {icon_chroma:.4}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn blocked_title_matches_the_old_opacity_dimming_with_a_two_to_one_floor() {
        eprintln!("palette/surface          opacity-before  blocked-after");
        for (name, palette) in test_palettes() {
            for (surface_name, surface) in surfaces(palette) {
                let before = contrast(
                    compose_over(disabled_title_on_in(palette, surface).gamma_multiply(0.4), surface),
                    surface,
                );
                let after = contrast(dimmed_on_in(palette, surface), surface);
                eprintln!("{name:24}/{surface_name:8} {before:6.2} -> {after:5.2}");
                assert!(
                    after >= DIMMED_CONTRAST,
                    "{name}/{surface_name}: blocked title contrast {after:.2} < {DIMMED_CONTRAST}"
                );
                assert!(
                    after < ICON_CONTRAST,
                    "{name}/{surface_name}: blocked title contrast {after:.2} is not dimmed"
                );
                assert!(
                    (after - DIMMED_TARGET).abs() < 0.25,
                    "{name}/{surface_name}: blocked title contrast {after:.2} missed {DIMMED_TARGET}"
                );
            }
        }
    }

    #[test]
    fn row_states_keep_minimum_contrast_with_and_without_cover_tint() {
        let light = parsed_palette(PaletteSpec {
            surface: "#FDF7F2",
            lowest: "#FFFFFF",
            high: "#ECE1DA",
            highest: "#E6DAD2",
            on: "#1F1B19",
            variant: "#4A403B",
            outline: "#776C66",
            primary: "#7A4F31",
            dark: false,
        });
        let bases = [("dark", Palette::ORIGINAL), ("light", light)];
        let tints = [
            ("wallpaper", None),
            ("cover-orange", Some(rgb(0xFF7A00))),
            ("cover-blue", Some(rgb(0x0080FF))),
        ];
        for (base_name, base) in bases {
            for (tint_name, tint) in tints {
                let palette = tint.map_or(base, |tint| for_cover(base, tint));
                for (surface_name, surface) in surfaces(palette) {
                    let description = description_on_in(palette, surface);
                    let description_ratio = contrast(description, surface);
                    assert!(
                        description_ratio >= 4.5,
                        "{base_name}/{tint_name}/{surface_name}: description contrast {description_ratio:.2} < 4.5"
                    );
                    for state in ["Active", "Off", "Blocked"] {
                        let (icon, title) = match state {
                            "Active" => (icon_accent_in(palette, surface), palette.text),
                            "Off" => (dimmed_on_in(palette, surface), palette.text),
                            _ => (dimmed_on_in(palette, surface), dimmed_on_in(palette, surface)),
                        };
                        let icon_ratio = contrast(icon, surface);
                        let title_ratio = contrast(title, surface);
                        match state {
                            "Active" => {
                                assert!(
                                    icon_ratio >= ICON_CONTRAST,
                                    "{base_name}/{tint_name}/{surface_name}/{state}: icon {icon_ratio:.2} < {ICON_CONTRAST}"
                                );
                                assert!(
                                    title_ratio >= 4.5,
                                    "{base_name}/{tint_name}/{surface_name}/{state}: title {title_ratio:.2} < 4.5"
                                );
                            }
                            "Off" => {
                                assert!(
                                    icon_ratio >= DIMMED_CONTRAST,
                                    "{base_name}/{tint_name}/{surface_name}/{state}: icon {icon_ratio:.2} < {DIMMED_CONTRAST}"
                                );
                                assert!(
                                    title_ratio >= 4.5,
                                    "{base_name}/{tint_name}/{surface_name}/{state}: title {title_ratio:.2} < 4.5"
                                );
                            }
                            _ => {
                                assert!(
                                    icon_ratio >= DIMMED_CONTRAST,
                                    "{base_name}/{tint_name}/{surface_name}/{state}: icon {icon_ratio:.2} < {DIMMED_CONTRAST}"
                                );
                                assert!(
                                    (DIMMED_CONTRAST..ICON_CONTRAST).contains(&title_ratio),
                                    "{base_name}/{tint_name}/{surface_name}/{state}: title {title_ratio:.2} outside {DIMMED_CONTRAST}..{ICON_CONTRAST}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn without_a_song_the_wallpaper_palette_supplies_the_icon_accent() {
        let held = for_cover(Palette::ORIGINAL, rgb(0x11AA33));
        for (name, palette) in test_palettes() {
            assert_eq!(resolve(Request::Wallpaper, palette, held), palette, "{name}: kept the song tint");
            for (surface_name, surface) in surfaces(palette) {
                let icon = icon_accent_in(resolve(Request::Wallpaper, palette, held), surface);
                assert_eq!(
                    icon,
                    icon_accent_in(palette, surface),
                    "{name}/{surface_name}: no-song icon ignored the wallpaper accent"
                );
                assert!(
                    contrast(icon, surface) >= ICON_CONTRAST,
                    "{name}/{surface_name}: no-song icon {:.2} < {ICON_CONTRAST}",
                    contrast(icon, surface)
                );
            }
        }
    }

    #[test]
    fn icon_accent_follows_the_active_palette_and_its_transition() {
        let base = Palette::ORIGINAL;
        let cover = for_cover(base, rgb(0x00A0FF));
        let surface = base.base;
        let wallpaper_icon = icon_accent_in(base, surface);
        let cover_icon = icon_accent_in(cover, surface);
        let middle_icon = icon_accent_in(base.mix(cover, 0.5), surface);
        assert_ne!(wallpaper_icon, cover_icon);
        assert_ne!(middle_icon, wallpaper_icon);
        assert_ne!(middle_icon, cover_icon);
        assert_eq!(icon_accent_in(base, surface), wallpaper_icon);
    }
}
