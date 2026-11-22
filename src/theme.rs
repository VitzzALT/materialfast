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

fn luminance(color: Color32) -> f32 {
    let linear = eframe::egui::Rgba::from(color);
    0.2126 * linear.r() + 0.7152 * linear.g() + 0.0722 * linear.b()
}

fn contrast(first: Color32, second: Color32) -> f32 {
    let (first, second) = (luminance(first), luminance(second));
    let (light, dark) = if first > second { (first, second) } else { (second, first) };
    (light + 0.05) / (dark + 0.05)
}

fn readable(paint: Color32, light: Color32, dark: Color32) -> Color32 {
    if contrast(paint, light) >= contrast(paint, dark) {
        light
    } else {
        dark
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
    load();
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
    let progress = if crate::motion::reduced() {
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

pub fn poll() -> u64 {
    let now = Instant::now();
    if let Ok(mut state) = POLL.lock()
        && now >= state.next_check
    {
        state.next_check = now + Duration::from_secs(1);
        if let Some(file) = path() {
            let modified = std::fs::metadata(&file).ok().and_then(|meta| meta.modified().ok());
            if modified != state.last_modified {
                state.last_modified = modified;
                load();
                GENERATION.fetch_add(1, Ordering::Relaxed);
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
        let source = std::fs::read_to_string(std::env::var("HOME").unwrap() + "/.cache/hypryou/colors/colors.json");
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
}
