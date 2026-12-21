use crate::app::{
    Action, App, Covers, Load, LocalSort, MiniLyricsPosition, OVERLAY_OPACITY_MIN, QUEUE_WIDTH_MAX, QUEUE_WIDTH_MIN, Repeat, Route,
    SpectrumPosition, Translation, Words, liked_items, recent_items, usable_opacity, usable_queue_width,
};
use crate::art::Art;
use crate::discord::Headline;
use crate::expressive::{self, Glyph};
use crate::hotkeys::{self, Command};
use crate::library::{
    Catalog, FOLDER_COLORS, ItemKind, LibrarySort, LibraryTab, LibraryView, SIDEBAR_COLLAPSED_WIDTH, SIDEBAR_WIDTH_MAX, SIDEBAR_WIDTH_MIN,
    SidebarMode, SidebarSlot, usable_sidebar_width,
};
#[cfg(test)]
use crate::motion::FRAME;
use crate::motion::{self, SPECTRUM_SAMPLE};
#[cfg(all(unix, not(target_os = "macos")))]
use crate::overlay_wayland;
use crate::spectrum::{self, Snapshot};
use crate::theme;
use crate::ytm::{Item, Layout, Lyrics, Section};
use crate::{APP_NAME, VERSION};
use chrono::{Local, TimeZone};
use eframe::egui::ecolor::Hsva;
use eframe::egui::epaint::CircleShape;
use eframe::egui::epaint::{PathShape, PathStroke, RectShape, Shadow};
use eframe::egui::style::ScrollStyle;
use eframe::egui::text::{CCursor, LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{
    self, Align, Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Frame, Galley, Id, Key, Margin, Pos2, Rect, Response,
    RichText, Sense, Shape, Stroke, StrokeKind, TextStyle, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2,
};
use egui_phosphor::regular as icon;
use std::f32::consts::TAU;
use std::ops::Range;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

const QUEUE_MIN_WINDOW: f32 = 1140.0;
const LYRICS_MIN_WINDOW: f32 = 1180.0;
const LYRICS_WIDTH: f32 = 332.0;
const BAR_HEIGHT: f32 = 84.0;
const ACCOUNT_HEIGHT: f32 = 68.0;
const RAIL_BRAND_HEIGHT: f32 = 66.0;
const RAIL_TOGGLE_TOP: f32 = 39.0;
const RAIL_GROUP_GAP: f32 = 18.0;
const RAIL_FOOT_HEIGHT: f32 = 96.0;
const RAIL_ROW: f32 = 46.0;
const UPDATE_HEIGHT: f32 = 50.0;
const TOPBAR_HEIGHT: f32 = 68.0;
const AMBIENT_HEIGHT: f32 = 380.0;
const HERO_ART: f32 = 216.0;
const BAR_ART: f32 = 52.0;
const ROW_HEIGHT: f32 = 56.0;
const ROW_RADIUS: f32 = expressive::RADIUS_LG;
const ART_RADIUS: f32 = expressive::RADIUS_LG;
const CARD_MIN: f32 = 164.0;
const CARD_GAP: f32 = 20.0;
const CARD_TEXT: f32 = 68.0;
const COMPACT_MIN: f32 = 320.0;
const COMPACT_ROWS: usize = 3;
const PAGE_MARGIN: i8 = 32;
const HEADING_GAP: f32 = 5.0;
const HOVER_TIME: f32 = 0.1;
const MENU_WIDTH: f32 = 248.0;
const QUEUE_ROW: f32 = 52.0;
const QUEUE_ART: f32 = 76.0;
const STICKY_HEIGHT: f32 = 60.0;
const STAGE_ART: f32 = 512.0;
const STAGE_LUMINANCE: f32 = 0.14;
const STAGE_BLUR: u8 = 84;
const STAGE_HALO_X: f32 = 28.0;
const STAGE_HALO_Y: f32 = 18.0;
const STAGE_HALO_SPREAD: f32 = 16.0;
const VINYL_RING_RATIO: f32 = 0.06;
const VINYL_RING_MAX: f32 = 24.0;
const VINYL_GROOVES: usize = 5;
const VINYL_SPEED: f32 = TAU / 3.6;
const VINYL_ACCEL: f32 = 0.35;
const VINYL_DECEL: f32 = 0.55;
const VINYL_STOPPED: f32 = 0.004;
const VINYL_STEP: Duration = Duration::from_millis(100);
const VINYL_RETURN: Duration = Duration::from_millis(420);

const STAGE_MOOD: f32 = 0.46;
const BAR_MOOD_MIX: f32 = 0.34;
const QUEUE_MOOD_MIX: f32 = 0.62;
const WAVE_HEIGHT: f32 = 9.0;
const SPECTRUM_TOP: f32 = 16.0;
const SPECTRUM_HEIGHT: f32 = 32.0;
const SPECTRUM_LEFT_CLEARANCE: f32 = 132.0;
const SPECTRUM_RIGHT_MARGIN: f32 = 12.0;
const SPECTRUM_GAP: f32 = 2.0;

const SPECTRUM_ENTER: Duration = Duration::from_millis(280);
const SPECTRUM_EXIT: Duration = Duration::from_millis(300);
const SPECTRUM_BOTTOM: f32 = 12.0;
const SPECTRUM_CARD_GAP: f32 = 8.0;
const SPECTRUM_CARD_INSET: f32 = 12.0;
const WAVE_AMPLITUDE: f32 = 6.5;
const WAVE_MIN: f32 = 0.25;
const WAVE_BREATH_BASE: f32 = 1.7;
const WAVE_BREATH_RANGE: f32 = 0.5;
const PAGE_FADE: f64 = 0.12;
const SETTINGS_WIDTH: f32 = 640.0;
const SETTING_ROW: f32 = 48.0;
const STATUS_ROW: f32 = 26.0;
const SECTION_GAP: f32 = 32.0;
const OVERLAY_TITLE: &str = "Nimbo overlay";
const OVERLAY_CLOSE_DIM: f32 = 0.22;
pub const OVERLAY_WIDTH: f32 = 340.0;
const OVERLAY_HOME: [f32; 2] = [24.0, 24.0];
const OVERLAY_ROWS: usize = 4;
const OVERLAY_ROW: f32 = 48.0;
const OVERLAY_PAD: f32 = 14.0;
const OVERLAY_ART: f32 = 56.0;
const SLIDER_WIDTH: f32 = 160.0;
const CARD_PAD: f32 = 6.0;
const CARD_RADIUS: f32 = expressive::RADIUS_XL;

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn veil(opacity: f32) -> Color32 {
    Color32::from_white_alpha((opacity.clamp(0.0, 1.0) * 255.0) as u8)
}

fn translucent(color: Color32, opacity: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), (opacity.clamp(0.0, 1.0) * 255.0) as u8)
}

fn shade(opacity: f32) -> Color32 {
    Color32::from_black_alpha((opacity.clamp(0.0, 1.0) * 255.0) as u8)
}

const SETTING_PAD_V: f32 = 10.0;
const SETTING_ROW_MIN: f32 = 40.0;
const SETTING_TITLE_SIZE: f32 = 13.5;
const SETTING_DESC_SIZE: f32 = 11.5;
const SETTING_DESC_ROWS: usize = 16;
const SETTING_TEXT_X: f32 = 46.0;
const SETTING_ICON_X: f32 = 22.0;
const SETTING_ICON_SIZE: f32 = 17.0;
const BLOCKED_CONTROL_DIM: f32 = 0.4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Prerequisite {
    Overlay,
    VinylRecord,
    MiniLyrics,
    GlobalHotkeys,
}

impl Prerequisite {
    fn reason(self) -> &'static str {
        match self {
            Self::Overlay => "Requires Overlay to be enabled.",
            Self::VinylRecord => "Requires Vinyl record to be enabled.",
            Self::MiniLyrics => "Requires Minilyrics to be enabled.",
            Self::GlobalHotkeys => "Requires Global hotkeys to be enabled.",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum BlockCause {
    Preference(Prerequisite),
    Unavailable,
}

impl BlockCause {
    // Single policy point: a preference can be edited while its prerequisite is off;
    // a feature that the system does not provide cannot be edited at all.
    fn editable(self) -> bool {
        matches!(self, Self::Preference(_))
    }

    fn reason(self) -> Option<&'static str> {
        match self {
            Self::Preference(prerequisite) => Some(prerequisite.reason()),
            Self::Unavailable => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum RowState {
    Active,
    Off,
    Blocked(BlockCause),
}

impl RowState {
    fn toggle(on: bool) -> Self {
        if on { Self::Active } else { Self::Off }
    }

    fn dependent(prerequisite: Prerequisite, enabled: bool, on: bool) -> Self {
        if enabled {
            Self::toggle(on)
        } else {
            Self::Blocked(BlockCause::Preference(prerequisite))
        }
    }

    fn value(prerequisite: Prerequisite, available: bool) -> Self {
        if available {
            Self::Active
        } else {
            Self::Blocked(BlockCause::Preference(prerequisite))
        }
    }

    fn unavailable() -> Self {
        Self::Blocked(BlockCause::Unavailable)
    }

    fn interactive(self) -> bool {
        !matches!(self, Self::Blocked(cause) if !cause.editable())
    }

    fn blocked(self) -> bool {
        matches!(self, Self::Blocked(_))
    }

    fn reason(self) -> Option<&'static str> {
        match self {
            Self::Blocked(cause) => cause.reason(),
            Self::Active | Self::Off => None,
        }
    }

    // The row helper owns the reason text: a blocked row replaces its normal
    // description with the prerequisite's reason, in the same wrapped slot.
    fn description(self, fallback: Option<&str>) -> Option<&str> {
        self.reason().or(fallback)
    }

    fn icon_on(self, surface: Color32, emphasis: f32) -> Color32 {
        match self {
            Self::Active => {
                let accent = theme::icon_accent(surface);
                let emphasized = accent.lerp_to_gamma(theme::text(), emphasis.clamp(0.0, 1.0) * 0.18);
                if theme::contrast(emphasized, surface) >= theme::ICON_CONTRAST {
                    emphasized
                } else {
                    accent
                }
            }
            Self::Off | Self::Blocked(_) => theme::dimmed_on(surface),
        }
    }

    fn title_on(self, surface: Color32) -> Color32 {
        match self {
            Self::Active | Self::Off => theme::text(),
            Self::Blocked(_) => theme::dimmed_on(surface),
        }
    }
}

fn blocked_dim(state: RowState) -> f32 {
    if state.blocked() { BLOCKED_CONTROL_DIM } else { 1.0 }
}

/// Track/knob colors for a settings switch. A blocked switch keeps the knob
/// position of its saved preference, but never borrows the primary colors:
/// blocked therefore reads as unavailable, not as "on".
fn toggle_control_colors(state: RowState, lit: f32) -> (Color32, Color32) {
    let dim = blocked_dim(state);
    if state.blocked() {
        let track = theme::surface_variant()
            .lerp_to_gamma(theme::outline_variant(), 0.55)
            .gamma_multiply(dim);
        let knob = theme::dimmed_on(card_surface()).gamma_multiply(dim);
        (track, knob)
    } else {
        let track = theme::surface_variant().lerp_to_gamma(theme::primary(), lit).gamma_multiply(dim);
        let knob = theme::outline().lerp_to_gamma(theme::on_primary(), lit).gamma_multiply(dim);
        (track, knob)
    }
}

/// Filled portion/thumb colors for a settings slider. Blocked sliders stay
/// neutral instead of showing a dimmed version of the accent fill.
fn slider_control_colors(state: RowState) -> (Color32, Color32) {
    let dim = blocked_dim(state);
    if state.blocked() {
        let thumb = theme::dimmed_on(card_surface()).gamma_multiply(dim);
        (thumb, thumb)
    } else {
        (theme::accent().gamma_multiply(dim), theme::text().gamma_multiply(dim))
    }
}

/// Stroke for the DeepL key field: transparent at rest, `glass_stroke`
/// faded in by the row hover amount, and the theme primary while focused.
fn deepl_field_stroke(focused: bool, lit: f32) -> Stroke {
    if focused {
        Stroke::new(1.5_f32, theme::primary())
    } else {
        Stroke::new(1.0_f32, theme::glass_stroke().gamma_multiply(lit))
    }
}

fn deepl_field_surface(focused: bool, lit: f32) -> Color32 {
    theme::floating().gamma_multiply(if focused { 1.0 } else { lit })
}

/// Caret color for the translation-language picker: description-level
/// contrast at rest, primary accent on hover or while the menu is open.
fn deepl_caret_color(engaged: bool) -> Color32 {
    if engaged {
        theme::primary()
    } else {
        theme::description_on(card_surface())
    }
}

// Pure: line height for a settings row given real text galley heights and ui_scale.
// No pixel offsets; height derives from title + description + padding, scaled.
fn settings_line_height(scale: f32, title_h: f32, desc_h: f32, has_desc: bool) -> f32 {
    let pad = SETTING_PAD_V * scale;
    let content = title_h + if has_desc { desc_h + pad * 0.5 } else { 0.0 };
    (2.0 * pad + content).max(SETTING_ROW_MIN * scale)
}

fn setting_title_font() -> FontId {
    medium(SETTING_TITLE_SIZE)
}

fn setting_description_font() -> FontId {
    sans(SETTING_DESC_SIZE)
}

fn setting_scale(app: &App) -> f32 {
    app.saved
        .ui_scale
        .unwrap_or(1.0)
        .clamp(crate::scale::RELATIVE_MIN, crate::scale::RELATIVE_MAX)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingControlKind {
    Toggle,
    Value,
    Slider,
}

enum SettingControl<'a> {
    Toggle { on: bool, state: RowState },
    Value { text: &'a str, state: RowState },
    Slider { value: f32, state: RowState },
}

impl SettingControl<'_> {
    fn kind(&self) -> SettingControlKind {
        match self {
            Self::Toggle { .. } => SettingControlKind::Toggle,
            Self::Value { .. } => SettingControlKind::Value,
            Self::Slider { .. } => SettingControlKind::Slider,
        }
    }

    fn state(&self) -> RowState {
        match self {
            Self::Toggle { state, .. } | Self::Value { state, .. } | Self::Slider { state, .. } => *state,
        }
    }

    fn interactive(&self) -> bool {
        self.state().interactive()
    }

    fn text_width(&self, width: f32) -> f32 {
        match self.kind() {
            SettingControlKind::Toggle => width - 58.0,
            SettingControlKind::Value => width - 190.0,
            SettingControlKind::Slider => width - 146.0,
        }
    }
}

struct SettingRow {
    rect: Rect,
    response: Response,
    toggled: bool,
    slider: Option<f32>,
}

fn setting_galleys(
    ui: &Ui,
    title: &str,
    description: Option<&str>,
    text_width: f32,
    state: RowState,
) -> (Arc<Galley>, Option<Arc<Galley>>) {
    let surface = card_surface();
    let title_color = state.title_on(surface);
    let desc_color = theme::description_on(surface);
    let title = fit(ui, title, setting_title_font(), title_color, text_width, 1);
    let description = state
        .description(description)
        .map(|text| fit(ui, text, setting_description_font(), desc_color, text_width, SETTING_DESC_ROWS));
    (title, description)
}

fn setting_row_galleys(
    ui: &Ui,
    title: &str,
    description: Option<&str>,
    width: f32,
    control: &SettingControl<'_>,
) -> (Arc<Galley>, Option<Arc<Galley>>) {
    setting_galleys(ui, title, description, control.text_width(width), control.state())
}

fn setting_row_measure(ui: &Ui, scale: f32, width: f32, title: &str, description: Option<&str>, control: &SettingControl<'_>) -> f32 {
    let (title, description) = setting_row_galleys(ui, title, description, width, control);
    settings_line_height(
        scale,
        title.size().y,
        description.as_ref().map_or(0.0, |galley| galley.size().y),
        description.is_some(),
    )
}

struct SettingText<'a> {
    symbol: &'a str,
    title: Arc<Galley>,
    description: Option<Arc<Galley>>,
    state: RowState,
    emphasis: f32,
    description_tint: Color32,
}

fn setting_icon_font() -> FontId {
    glyph(SETTING_ICON_SIZE)
}

fn setting_icon_color(surface: Color32, state: RowState, emphasis: f32) -> Color32 {
    state.icon_on(surface, emphasis)
}

fn setting_text_block(ui: &Ui, rect: Rect, text: SettingText<'_>) -> (f32, f32) {
    let surface = card_surface();
    let title_color = text.state.title_on(surface);
    let icon_tone = setting_icon_color(surface, text.state, text.emphasis);
    ui.painter().text(
        pos2(rect.left() + SETTING_ICON_X, rect.center().y),
        Align2::CENTER_CENTER,
        text.symbol,
        setting_icon_font(),
        icon_tone,
    );
    let title_h = text.title.size().y;
    let top = if let Some(description) = &text.description {
        rect.center().y - (title_h + 2.0 + description.size().y) / 2.0
    } else {
        rect.center().y - title_h / 2.0
    };
    let left = rect.left() + SETTING_TEXT_X;
    ui.painter().galley(pos2(left, top), text.title, title_color);
    if let Some(description) = text.description {
        ui.painter()
            .galley(pos2(left, top + title_h + 2.0), description, text.description_tint);
    }
    (top, title_h)
}

fn setting_row(ui: &mut Ui, scale: f32, symbol: &str, title: &str, description: Option<&str>, control: SettingControl<'_>) -> SettingRow {
    let width = ui.available_width();
    let state = control.state();
    let (title_galley, desc_galley) = setting_row_galleys(ui, title, description, width, &control);
    let row_h = settings_line_height(
        scale,
        title_galley.size().y,
        desc_galley.as_ref().map_or(0.0, |galley| galley.size().y),
        desc_galley.is_some(),
    );
    let sense = if control.interactive() { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(width, row_h), sense);
    let hover = if state.interactive() { hover_of(ui, &response) } else { 0.0 };
    ui.painter()
        .rect_filled(rect, ROW_RADIUS, translucent(theme::secondary_container(), hover));
    let (title_top, title_h) = setting_text_block(
        ui,
        rect,
        SettingText {
            symbol,
            title: title_galley,
            description: desc_galley,
            state,
            emphasis: hover,
            description_tint: theme::description_on(card_surface()),
        },
    );
    let mut toggled = false;
    let mut slider = None;
    match control {
        SettingControl::Toggle { on, state } => {
            let lit = animated_bool(ui.ctx(), response.id.with("switch"), on, HOVER_TIME);
            let (track_color, knob_color) = toggle_control_colors(state, lit);
            let track = Rect::from_center_size(pos2(rect.right() - 27.0, rect.center().y), vec2(30.0, 18.0));
            ui.painter().rect_filled(track, track.height() / 2.0, track_color);
            let knob = pos2(egui::lerp(track.left() + 9.0..=track.right() - 9.0, lit), track.center().y);
            ui.painter().circle_filled(knob, 6.0, knob_color);
            toggled = state.interactive() && response.clicked();
        }
        SettingControl::Value { text, state } => {
            let tone = theme::on_primary_container().gamma_multiply(blocked_dim(state));
            label(
                ui,
                pos2(rect.right() - 22.0, rect.center().y),
                Align2::RIGHT_CENTER,
                text,
                setting_title_font(),
                tone,
                120.0,
            );
        }
        SettingControl::Slider { value, state } => {
            let fraction = (value - OVERLAY_OPACITY_MIN) / (1.0 - OVERLAY_OPACITY_MIN);
            let dim = blocked_dim(state);
            let track_y = title_top + title_h / 2.0;
            let track = Rect::from_center_size(pos2(rect.right() - 27.0 - SLIDER_WIDTH / 2.0, track_y), vec2(SLIDER_WIDTH, 4.0));
            let reach = pos2(track.left() + track.width() * fraction, track_y);
            ui.painter().rect_filled(track, 2.0, veil(0.16).gamma_multiply(dim));
            let (fill_color, thumb_color) = slider_control_colors(state);
            ui.painter()
                .rect_filled(Rect::from_min_max(track.min, pos2(reach.x, track.bottom())), 2.0, fill_color);
            ui.painter().circle_filled(reach, 7.0, thumb_color);
            label(
                ui,
                pos2(track.left() - 14.0, track_y),
                Align2::RIGHT_CENTER,
                &format!("{}%", (value * 100.0).round()),
                sans(12.5),
                theme::muted().gamma_multiply(dim),
                60.0,
            );
            if state.interactive() {
                let grab = ui.interact(track.expand2(vec2(10.0, 12.0)), Id::new(("slider", title)), Sense::click_and_drag());
                describe(&grab, title);
                if let Some(pointer) = grab.interact_pointer_pos().filter(|_| grab.dragged() || grab.clicked()) {
                    let fraction = ((pointer.x - track.left()) / track.width()).clamp(0.0, 1.0);
                    slider = Some(egui::lerp(OVERLAY_OPACITY_MIN..=1.0, fraction));
                }
            }
        }
    }
    describe(&response, title);
    SettingRow {
        rect,
        response,
        toggled,
        slider,
    }
}

static FAMILIES: LazyLock<[FontFamily; 5]> =
    LazyLock::new(|| ["medium", "bold", "display", "icons", "icons-fill"].map(|name| FontFamily::Name(name.into())));

fn sans(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

fn medium(size: f32) -> FontId {
    FontId::new(size, FAMILIES[0].clone())
}

fn bold(size: f32) -> FontId {
    FontId::new(size, FAMILIES[1].clone())
}

fn display(size: f32) -> FontId {
    FontId::new(size, FAMILIES[2].clone())
}

fn glyph(size: f32) -> FontId {
    FontId::new(size, FAMILIES[3].clone())
}

fn solid(size: f32) -> FontId {
    FontId::new(size, FAMILIES[4].clone())
}

fn system_font(file: &str) -> Option<&'static [u8]> {
    let fonts = if cfg!(target_os = "macos") {
        std::path::PathBuf::from("/System/Library/Fonts")
    } else {
        std::path::Path::new(&std::env::var_os("WINDIR")?).join("Fonts")
    };
    mapped(&fonts.join(file))
}

fn mapped(path: &std::path::Path) -> Option<&'static [u8]> {
    let file = std::fs::File::open(path).ok()?;
    let map = unsafe { memmap2::Mmap::map(&file) }.ok()?;
    Some(&Box::leak(Box::new(map))[..])
}

/// Fonts each system ships for the scripts the fonts above lack, in fallback order. Every Noto font follows them, the sans ones first.
const FALLBACK_FONTS: [&str; 44] = [
    // Linux
    "NotoSansCJK-Regular.ttc",
    "NotoSansCJK-VF.ttc",
    "DroidSansFallbackFull.ttf",
    "wqy-microhei.ttc",
    "NanumGothic.ttf",
    "Loma.ttf",
    "Lohit-Devanagari.ttf",
    "DejaVuSans.ttf",
    "FreeSans.ttf",
    // macOS
    "SFArabic.ttf",
    "GeezaPro.ttc",
    "SFHebrew.ttf",
    "SFArmenian.ttf",
    "SFGeorgian.ttf",
    "KohinoorBangla.ttc",
    "KohinoorGujarati.ttc",
    "KohinoorTelugu.ttc",
    "MuktaMahee.ttc",
    "Tamil Sangam MN.ttc",
    "Kannada Sangam MN.ttc",
    "Malayalam Sangam MN.ttc",
    "Oriya Sangam MN.ttc",
    "Sinhala Sangam MN.ttc",
    "Khmer Sangam MN.ttf",
    "Lao Sangam MN.ttf",
    "Myanmar Sangam MN.ttc",
    "KefaIII.ttf",
    "Kailasa.ttc",
    "Arial Unicode.ttf",
    // Windows
    "msjh.ttc",
    "YuGothR.ttc",
    "ebrima.ttf",
    "mmrtext.ttf",
    "himalaya.ttf",
    "monbaiti.ttf",
    "gadugi.ttf",
    "javatext.ttf",
    "msyi.ttf",
    "taile.ttf",
    "ntailu.ttf",
    "phagspa.ttf",
    "seguihis.ttf",
    "seguiemj.ttf",
    "simsunb.ttf",
];

fn fallback_fonts() -> Vec<(String, &'static [u8])> {
    let mut dirs: Vec<std::path::PathBuf> = [
        "/usr/share/fonts",
        "/usr/local/share/fonts",
        "/System/Library/Fonts",
        "/Library/Fonts",
    ]
    .map(Into::into)
    .into();
    for (var, below) in [
        ("HOME", ".local/share/fonts"),
        ("HOME", ".fonts"),
        ("HOME", "Library/Fonts"),
        ("WINDIR", "Fonts"),
    ] {
        dirs.extend(std::env::var_os(var).map(|root| std::path::Path::new(&root).join(below)));
    }
    let mut found = Vec::new();
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let noto = name.starts_with("Noto")
                && !name.contains("Italic")
                && ["-Regular.ttf", "-Regular.otf", "[wght].ttf"].iter().any(|end| name.ends_with(end));
            let listed = FALLBACK_FONTS.iter().position(|font| name.eq_ignore_ascii_case(font));
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                dirs.push(entry.path());
            } else if listed.is_some() || noto {
                let rank = listed.unwrap_or(FALLBACK_FONTS.len() + usize::from(!name.starts_with("NotoSans")));
                found.push((rank, name.to_lowercase(), entry.path()));
            }
        }
    }
    found.sort();
    found.dedup_by(|a, b| a.1 == b.1);
    found
        .into_iter()
        .filter_map(|(_, name, path)| Some((name, mapped(&path)?)))
        .collect()
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let embedded: [(&str, &'static [u8]); 8] = [
        ("onest-400", include_bytes!("../assets/fonts/onest-latin-400.ttf")),
        ("onest-400-ext", include_bytes!("../assets/fonts/onest-latin-ext-400.ttf")),
        ("onest-500", include_bytes!("../assets/fonts/onest-latin-500.ttf")),
        ("onest-500-ext", include_bytes!("../assets/fonts/onest-latin-ext-500.ttf")),
        ("onest-600", include_bytes!("../assets/fonts/onest-latin-600.ttf")),
        ("onest-600-ext", include_bytes!("../assets/fonts/onest-latin-ext-600.ttf")),
        (
            "shoulders-800",
            include_bytes!("../assets/fonts/big-shoulders-display-latin-800.ttf"),
        ),
        (
            "shoulders-800-ext",
            include_bytes!("../assets/fonts/big-shoulders-display-latin-ext-800.ttf"),
        ),
    ];
    for (name, bytes) in embedded {
        fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    }
    fonts
        .font_data
        .insert("phosphor".to_owned(), Arc::new(egui_phosphor::Variant::Regular.font_data()));
    fonts
        .font_data
        .insert("phosphor-fill".to_owned(), Arc::new(egui_phosphor::Variant::Fill.font_data()));
    let system: &[_] = if cfg!(target_os = "macos") {
        &[
            ("segoe", "SFNS.ttf"),
            ("segoe-bold", "SFNS.ttf"),
            ("yahei", "Hiragino Sans GB.ttc"),
            ("malgun", "AppleSDGothicNeo.ttc"),
            ("thai", "ThonburiUI.ttc"),
            ("indic", "Kohinoor.ttc"),
            ("symbols", "Apple Symbols.ttf"),
        ]
    } else {
        &[
            ("segoe", "segoeui.ttf"),
            ("segoe-bold", "segoeuib.ttf"),
            ("yahei", "msyh.ttc"),
            ("malgun", "malgun.ttf"),
            ("thai", "leelawui.ttf"),
            ("indic", "Nirmala.ttc"),
            ("indic-legacy", "Nirmala.ttf"),
            ("symbols", "seguisym.ttf"),
            ("emoji", "seguiemj.ttf"),
        ]
    };
    for &(name, file) in system {
        if let Some(bytes) = system_font(file) {
            fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
        }
    }
    let fallback = fallback_fonts();
    for (name, bytes) in &fallback {
        fonts.font_data.insert(name.clone(), Arc::new(FontData::from_static(bytes)));
    }
    let known = fonts.font_data.clone();
    let stack = |own: [&str; 2], system: &str| -> Vec<String> {
        let fallbacks = [
            system,
            "NotoEmoji-Regular",
            "emoji-icon-font",
            "yahei",
            "malgun",
            "thai",
            "indic",
            "indic-legacy",
            "symbols",
            "emoji",
            "Ubuntu-Light",
        ];
        own.into_iter()
            .chain(fallbacks)
            .chain(fallback.iter().map(|(name, _)| name.as_str()))
            .filter(|name| known.contains_key(*name))
            .map(str::to_owned)
            .collect()
    };
    fonts
        .families
        .insert(FontFamily::Proportional, stack(["onest-400", "onest-400-ext"], "segoe"));
    fonts
        .families
        .insert(FAMILIES[0].clone(), stack(["onest-500", "onest-500-ext"], "segoe"));
    fonts
        .families
        .insert(FAMILIES[1].clone(), stack(["onest-600", "onest-600-ext"], "segoe-bold"));
    fonts
        .families
        .insert(FAMILIES[2].clone(), stack(["shoulders-800", "shoulders-800-ext"], "segoe-bold"));
    fonts.families.insert(FAMILIES[3].clone(), vec!["phosphor".to_owned()]);
    fonts.families.insert(FAMILIES[4].clone(), vec!["phosphor-fill".to_owned()]);
    ctx.set_fonts(fonts);

    restyle(ctx);
}

pub fn restyle(ctx: &egui::Context) {
    ctx.style_mut(|style| {
        let visuals = &mut style.visuals;
        *visuals = if theme::dark() {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.panel_fill = theme::base();
        visuals.window_fill = theme::floating();
        visuals.extreme_bg_color = theme::panel();
        visuals.override_text_color = Some(theme::text());
        visuals.window_stroke = Stroke::new(1.0_f32, theme::outline_variant().gamma_multiply(0.55));
        visuals.window_corner_radius = expressive::RADIUS_XL_INCREASED.into();
        visuals.menu_corner_radius = expressive::RADIUS_LG_INCREASED.into();
        visuals.popup_shadow = Shadow {
            offset: [0, 12],
            blur: 32,
            spread: 0,
            color: theme::shadow().gamma_multiply(0.45),
        };
        visuals.selection.bg_fill = theme::primary_container();
        visuals.selection.stroke = Stroke::new(1.0_f32, theme::on_primary_container());
        visuals.text_cursor.stroke = Stroke::new(1.5_f32, theme::primary());
        visuals.hyperlink_color = theme::primary();
        visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
        for (widget, fill) in [
            (&mut visuals.widgets.inactive, Color32::TRANSPARENT),
            (&mut visuals.widgets.hovered, theme::secondary_container().gamma_multiply(0.55)),
            (&mut visuals.widgets.active, theme::secondary_container()),
            (&mut visuals.widgets.open, theme::secondary_container().gamma_multiply(0.7)),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = Stroke::NONE;
            widget.fg_stroke = Stroke::new(1.0_f32, theme::text());
            widget.corner_radius = expressive::RADIUS_MD.into();
            widget.expansion = 0.0;
        }
        style.spacing.item_spacing = Vec2::ZERO;
        style.spacing.button_padding = vec2(12.0, 8.0);
        style.spacing.menu_margin = Margin::same(6);
        style.spacing.scroll = ScrollStyle {
            bar_width: 8.0,
            floating_width: 4.0,
            dormant_handle_opacity: 0.0,
            ..ScrollStyle::floating()
        };
        style.interaction.selectable_labels = false;
        style.animation_time = 0.15;
        style.text_styles = [
            (TextStyle::Body, sans(expressive::typography::BODY_MEDIUM)),
            (TextStyle::Button, medium(expressive::typography::LABEL_LARGE)),
            (TextStyle::Small, sans(expressive::typography::LABEL_MEDIUM)),
            (TextStyle::Heading, bold(expressive::typography::HEADLINE_MEDIUM)),
            (TextStyle::Monospace, FontId::monospace(13.0)),
        ]
        .into();
    });
}

pub fn app_icon() -> egui::IconData {
    // Brand icon (see assets/logo.svg); embedded so the window/tray icon matches everywhere.
    const ICON: &[u8] = include_bytes!("../assets/icon.png");
    match image::load_from_memory(ICON) {
        Ok(decoded) => {
            let rgba = decoded.to_rgba8();
            let (width, height) = (rgba.width(), rgba.height());
            egui::IconData {
                rgba: rgba.into_raw(),
                width,
                height,
            }
        }
        Err(_) => egui::IconData {
            rgba: Vec::new(),
            width: 0,
            height: 0,
        },
    }
}

struct Cx<'a> {
    art: &'a Art,
    covers: &'a Covers,
    playing: &'a str,
    paused: bool,
    liked: &'a [Item],
    single: bool,
    cover_shape: usize,
    loading_sections: Vec<usize>,
    out: &'a mut Vec<Action>,
}

impl Cx<'_> {
    fn is_liked(&self, item: &Item) -> bool {
        item.is_song() && self.liked.iter().any(|liked| liked.video_id == item.video_id)
    }

    fn is_playing(&self, item: &Item) -> bool {
        item.is_song() && item.video_id == self.playing
    }

    fn activate(&mut self, items: &[Item], index: usize) {
        let item = &items[index];
        if self.is_playing(item) {
            self.out.push(Action::Toggle);
        } else if item.is_song() {
            let (queue, at) = if self.single {
                (vec![item.clone()], 0)
            } else {
                (items.to_vec(), index)
            };
            self.out.push(Action::Play(queue, at));
        } else if !item.browse_id.is_empty() {
            self.out.push(Action::Go(Route::Browse(item.browse_id.clone())));
        }
    }
}

struct Scrub {
    bar: Rect,
    played: f32,
    buffered: f32,
    hover: f32,
    aim: Option<(f32, u64)>,
    tint: Color32,
    wave: f32,
    phase: f32,
}

#[derive(Clone, Copy)]
struct Waves {
    bar: f32,
    stage: f32,
    queue: f32,
    card: f32,
    phase: f32,
    level: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SpectrumPhase {
    Hidden,
    Entering(Instant),
    Playing,
    Pausing(Instant, [u8; spectrum::BANDS]),
    Paused,
}

pub struct SpectrumView {
    visible: bool,
    reduced: bool,
    reset: u64,
    bands: [u8; spectrum::BANDS],
    target: [u8; spectrum::BANDS],
    sampled: Option<Instant>,
    phase: SpectrumPhase,
    opacity: f32,
}

impl SpectrumView {
    pub fn new() -> Self {
        Self {
            visible: false,
            reduced: false,
            reset: 0,
            bands: [0; spectrum::BANDS],
            target: [0; spectrum::BANDS],
            sampled: None,
            phase: SpectrumPhase::Hidden,
            opacity: 0.0,
        }
    }

    pub fn sync(&mut self, spectrum: &spectrum::Spectrum, visible: bool, reduced: bool, playing: bool, now: Instant) {
        self.reduced = reduced;
        if !visible {
            if self.visible {
                spectrum.reset();
                spectrum.clear();
            }
            self.visible = false;
            self.reset = spectrum.reset_epoch();
            self.bands = [0; spectrum::BANDS];
            self.target = [0; spectrum::BANDS];
            self.sampled = None;
            self.phase = SpectrumPhase::Hidden;
            self.opacity = 0.0;
            spectrum.set_enabled(false);
            return;
        }
        if !self.visible {
            self.visible = true;
            self.bands = [0; spectrum::BANDS];
            self.target = [0; spectrum::BANDS];
            self.sampled = None;
            self.phase = if playing && !reduced {
                SpectrumPhase::Entering(now)
            } else if playing {
                SpectrumPhase::Playing
            } else {
                SpectrumPhase::Paused
            };
        }
        spectrum.set_enabled(true);
        let reset = spectrum.reset_epoch();
        if reset != self.reset {
            self.reset = reset;
            self.bands = [0; spectrum::BANDS];
            self.target = [0; spectrum::BANDS];
            self.sampled = None;
            self.phase = if playing && !reduced {
                SpectrumPhase::Entering(now)
            } else if playing {
                SpectrumPhase::Playing
            } else {
                SpectrumPhase::Paused
            };
        }
        if playing {
            if matches!(self.phase, SpectrumPhase::Paused | SpectrumPhase::Pausing(..)) {
                self.sampled = None;
                self.phase = if reduced {
                    SpectrumPhase::Playing
                } else {
                    SpectrumPhase::Entering(now)
                };
            }
        } else if matches!(self.phase, SpectrumPhase::Entering(_) | SpectrumPhase::Playing) {
            self.phase = if reduced {
                SpectrumPhase::Paused
            } else {
                SpectrumPhase::Pausing(now, self.bands)
            };
        }
        if playing {
            let gap = if reduced { SPECTRUM_SAMPLE } else { Duration::ZERO };
            let due = self.sampled.is_none_or(|at| now.saturating_duration_since(at) >= gap);
            if due {
                self.accept(spectrum.snapshot(), now);
            }
        }
        match self.phase {
            SpectrumPhase::Entering(started) => {
                let elapsed = now.saturating_duration_since(started);
                if reduced || elapsed >= SPECTRUM_ENTER {
                    self.phase = SpectrumPhase::Playing;
                    self.bands = self.target;
                    self.opacity = 1.0;
                } else {
                    let amount = eased(elapsed, SPECTRUM_ENTER);
                    self.bands = scaled_bands(&self.target, amount);
                    self.opacity = amount;
                }
            }
            SpectrumPhase::Pausing(started, from) => {
                let elapsed = now.saturating_duration_since(started);
                if reduced || elapsed >= SPECTRUM_EXIT {
                    self.phase = SpectrumPhase::Paused;
                    self.bands = [0; spectrum::BANDS];
                    self.opacity = 0.0;
                } else {
                    let amount = 1.0 - eased(elapsed, SPECTRUM_EXIT);
                    self.bands = scaled_bands(&from, amount);
                    self.opacity = amount;
                }
            }
            SpectrumPhase::Playing => {
                self.bands = self.target;
                self.opacity = 1.0;
            }
            SpectrumPhase::Paused | SpectrumPhase::Hidden => {
                self.bands = [0; spectrum::BANDS];
                self.opacity = 0.0;
            }
        }
    }

    fn accept(&mut self, snapshot: Option<Snapshot>, now: Instant) {
        if let Some(snapshot) = snapshot {
            self.target = snapshot.bands;
            self.sampled = Some(now);
            if !self.animating() {
                self.bands = snapshot.bands;
            }
        }
    }

    fn animating(&self) -> bool {
        matches!(self.phase, SpectrumPhase::Entering(_) | SpectrumPhase::Pausing(..))
    }

    pub fn bands(&self) -> &[u8; spectrum::BANDS] {
        &self.bands
    }

    pub fn opacity(&self) -> f32 {
        self.opacity
    }

    pub fn tick(&self, ctx: &egui::Context, playing: bool, renderable: bool) {
        if !self.visible || !renderable || (!playing && !matches!(self.phase, SpectrumPhase::Pausing(..))) {
            return;
        }
        let cadence = if self.reduced {
            crate::motion::Cadence::SpectrumSample
        } else {
            crate::motion::Cadence::Frame
        };
        crate::motion::schedule(ctx, cadence);
    }
}

static VINYL_POINTS: LazyLock<Vec<Vec2>> = LazyLock::new(|| expressive::Glyph::Circle.sample(expressive::SAMPLES));

pub struct VinylView {
    phase: f32,
    speed: f32,
    target: f32,
    last: Option<Instant>,
    returning: Option<(Instant, f32, f32)>,
    key: String,
    reduced: bool,
}

impl VinylView {
    pub fn new() -> Self {
        Self {
            phase: 0.0,
            speed: 0.0,
            target: 0.0,
            last: None,
            returning: None,
            key: String::new(),
            reduced: false,
        }
    }

    pub fn sync(&mut self, key: &str, playing: bool, visible: bool, spin: bool, reduced: bool) {
        self.sync_at(key, playing, visible, spin, reduced, Instant::now());
    }

    fn sync_at(&mut self, key: &str, playing: bool, visible: bool, spin: bool, reduced: bool, now: Instant) {
        self.reduced = reduced;
        if key.is_empty() {
            self.key.clear();
            self.reset_motion();
            self.phase = 0.0;
            return;
        }
        if self.key != key {
            self.key.clear();
            self.key.push_str(key);
        }
        if reduced {
            self.reset_motion();
            self.phase = 0.0;
            return;
        }
        if spin {
            self.returning = None;
        }
        if !visible {
            self.speed = 0.0;
            self.target = 0.0;
            self.last = None;
            self.advance_return(now);
            return;
        }
        if !spin {
            self.target = 0.0;
            if self.returning.is_some() {
                self.advance_return(now);
                return;
            }
            self.advance_speed(now);
            if self.speed == 0.0 {
                self.start_return(now);
                self.advance_return(now);
            }
            return;
        }
        self.target = if playing { VINYL_SPEED } else { 0.0 };
        self.advance_speed(now);
    }

    fn advance_speed(&mut self, now: Instant) {
        let Some(last) = self.last else {
            self.last = Some(now);
            return;
        };
        let seconds = now.saturating_duration_since(last).min(VINYL_STEP).as_secs_f32();
        let response = if self.target > self.speed { VINYL_ACCEL } else { VINYL_DECEL };
        let amount = 1.0 - (-seconds / response).exp();
        self.speed += (self.target - self.speed) * amount;
        if (self.speed - self.target).abs() < VINYL_STOPPED {
            self.speed = self.target;
        }
        self.phase = (self.phase + self.speed * seconds).rem_euclid(TAU);
        self.last = Some(now);
    }

    fn start_return(&mut self, now: Instant) {
        let from = self.phase.rem_euclid(TAU);
        let forward = (TAU - from).rem_euclid(TAU);
        let delta = if forward > TAU * 0.5 { forward - TAU } else { forward };
        self.returning = Some((now, from, delta));
    }

    fn advance_return(&mut self, now: Instant) {
        let Some((started, from, delta)) = self.returning else {
            return;
        };
        let elapsed = now.saturating_duration_since(started);
        self.phase = (from + delta * eased(elapsed, VINYL_RETURN)).rem_euclid(TAU);
        if elapsed >= VINYL_RETURN {
            self.phase = 0.0;
            self.reset_motion();
        }
    }

    fn reset_motion(&mut self) {
        self.speed = 0.0;
        self.target = 0.0;
        self.last = None;
        self.returning = None;
    }

    pub fn tick(&self, ctx: &egui::Context, visible: bool) {
        if !visible || self.reduced || (self.returning.is_none() && self.target == 0.0 && self.speed == 0.0) {
            return;
        }
        crate::motion::schedule(ctx, crate::motion::Cadence::Frame);
    }

    pub fn phase(&self) -> f32 {
        self.phase
    }
}

fn eased(elapsed: Duration, total: Duration) -> f32 {
    let progress = (elapsed.as_secs_f32() / total.as_secs_f32()).clamp(0.0, 1.0);
    progress * progress * (3.0 - 2.0 * progress)
}

fn scaled_bands(bands: &[u8; spectrum::BANDS], amount: f32) -> [u8; spectrum::BANDS] {
    std::array::from_fn(|index| (bands[index] as f32 * amount).round().clamp(0.0, 255.0) as u8)
}

#[cfg(windows)]
pub struct TitleBar {
    window: isize,
    painted: Option<Color32>,
}

#[cfg(windows)]
impl TitleBar {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let window = match cc.window_handle().map(|handle| handle.as_raw()) {
            Ok(RawWindowHandle::Win32(window)) => window.hwnd.get(),
            _ => 0,
        };
        Self { window, painted: None }
    }

    fn paint(&mut self, color: Color32) {
        use windows_sys::Win32::Graphics::Dwm::{
            DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute,
        };
        if self.window == 0 || self.painted == Some(color) {
            return;
        }
        self.painted = Some(color);
        let packed = |color: Color32| color.r() as u32 | (color.g() as u32) << 8 | (color.b() as u32) << 16;
        let attributes = [
            (DWMWA_USE_IMMERSIVE_DARK_MODE, 1),
            (DWMWA_CAPTION_COLOR, packed(color)),
            (DWMWA_TEXT_COLOR, packed(theme::text())),
        ];
        for (attribute, value) in attributes {
            unsafe { DwmSetWindowAttribute(self.window as _, attribute as u32, (&raw const value).cast(), 4) };
        }
    }
}

#[cfg(not(windows))]
pub struct TitleBar;

#[cfg(not(windows))]
impl TitleBar {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self
    }

    fn paint(&mut self, _color: Color32) {}
}

fn sync_theme(ctx: &egui::Context, generation: u64) {
    let key = Id::new("theme-generation");
    let known = ctx.data(|data| data.get_temp::<u64>(key).unwrap_or_default());
    if known != generation {
        ctx.data_mut(|data| data.insert_temp(key, generation));
        restyle(ctx);
        ctx.request_repaint();
    }
}

fn palette_request(follow_cover: bool, tint: Option<Color32>) -> theme::Request {
    match (follow_cover, tint) {
        (false, _) => theme::Request::Wallpaper,
        (true, Some(tint)) => theme::Request::Cover(tint),
        (true, None) => theme::Request::Keep,
    }
}

fn cover_palette_tint(dynamic_colors: bool, tint: Option<Color32>) -> Option<Color32> {
    if dynamic_colors { tint } else { None }
}

fn stage_color(dynamic_colors: bool, has_song: bool, ctx: &egui::Context, cover_tint: Option<Color32>) -> Color32 {
    if dynamic_colors && has_song {
        playing_mood(ctx, cover_tint)
    } else {
        theme::panel()
    }
}

fn side_panels(width: f32, queue_wanted: bool, lyrics_wanted: bool, queue_width: f32) -> (bool, bool, bool) {
    let queue_fits = queue_wanted && width >= QUEUE_MIN_WINDOW;
    let queue_instead = queue_wanted && !queue_fits;
    let beside_lyrics = width - if queue_fits { queue_width } else { 0.0 };
    let lyrics_fits = lyrics_wanted && beside_lyrics >= LYRICS_MIN_WINDOW;
    (queue_fits, queue_instead, lyrics_fits)
}

pub fn draw(app: &mut App, ctx: &egui::Context) -> Vec<Action> {
    let playing = app.playing() && !app.player.loading();
    let current = app.now_playing();
    let cover_tint = if app.saved.dynamic_colors {
        current.and_then(|item| playing_tint(app, ctx, item))
    } else {
        None
    };
    let generation = theme::sync(ctx, palette_request(app.saved.dynamic_colors && current.is_some(), cover_tint));
    sync_theme(ctx, generation);
    motion::tick(ctx);
    let mut out = Vec::new();
    let plain = |fill: Color32| Frame::new().fill(fill);
    let stage_tint = stage_color(app.saved.dynamic_colors, current.is_some(), ctx, cover_tint);
    let waves = waves_for(app, ctx, playing);
    motion::wave_tick(ctx, playing, waves.level);
    let scrub = egui::TopBottomPanel::bottom("player")
        .exact_height(BAR_HEIGHT)
        .show_separator_line(false)
        .frame(plain(theme::panel()))
        .show(ctx, |ui| player_bar(app, ui, &mut out, stage_tint, waves))
        .inner;
    let mut frame = theme::panel();
    let forget_scroll = |heading: bool| ctx.data_mut(|data| data.remove_temp::<String>(Id::new(("queue-scrolled", heading))));
    if app.expanded && app.now_playing().is_some() {
        forget_scroll(true);
        if app.saved.lyrics_open {
            forget_scroll(false);
        }
        frame = egui::CentralPanel::default()
            .frame(plain(theme::panel()))
            .show(ctx, |ui| now_playing(app, ui, &mut out, stage_tint, waves))
            .inner;
    } else {
        // Animated width: spring the panel between the rail and the user's expanded
        // width. The spring starts at the target on first frame (no startup slide),
        // snaps instantly when motion is suppressed, and drives the repaint loop via
        // spring() itself -- no busy redraw while settled.
        let expanded_width = usable_sidebar_width(app.saved.sidebar.width);
        let sidebar_target = if app.saved.sidebar.collapsed { 0.0 } else { 1.0 };
        let sidebar_t = expressive::spring(ctx, Id::new("sidebar-width"), sidebar_target, expressive::EMPHASIZED_SPATIAL);
        let sidebar_width = egui::lerp(SIDEBAR_COLLAPSED_WIDTH..=expanded_width, sidebar_t.clamp(0.0, 1.0));
        ctx.data_mut(|data| data.insert_temp(Id::new("sidebar-width-t"), sidebar_t));
        egui::SidePanel::left("sidebar")
            .exact_width(sidebar_width)
            .resizable(false)
            .show_separator_line(false)
            .frame(plain(theme::panel()))
            .show(ctx, |ui| sidebar(app, ui, &mut out));
        let width = ctx.content_rect().width();
        let queue_wanted = app.saved.queue_open;
        let lyrics_wanted = app.saved.lyrics_open && app.now_playing().is_some();
        let queue_width = usable_queue_width(app.saved.queue_width);
        let (queue_fits, queue_instead, lyrics_fits) = side_panels(width, queue_wanted, lyrics_wanted, queue_width);
        forget_scroll(false);
        let beside = Id::new("queue-beside");
        if !queue_wanted || ctx.data(|data| data.get_temp::<bool>(beside)) != Some(queue_fits) {
            ctx.data_mut(|data| data.insert_temp(beside, queue_fits));
            forget_scroll(true);
        }
        if motion::suppressed() {
            if queue_fits {
                egui::SidePanel::right("queue")
                    .exact_width(queue_width)
                    .resizable(false)
                    .show_separator_line(false)
                    .frame(plain(theme::panel()))
                    .show(ctx, |ui| queue_panel(app, ui, &mut out, stage_tint, waves));
            }
            if lyrics_fits {
                egui::SidePanel::right("lyrics")
                    .exact_width(LYRICS_WIDTH)
                    .resizable(false)
                    .show_separator_line(false)
                    .frame(plain(theme::panel()))
                    .show(ctx, |ui| lyrics_panel(app, ui, &mut out, stage_tint));
            }
        } else {
            egui::SidePanel::right("queue")
                .exact_width(queue_width)
                .resizable(false)
                .show_separator_line(false)
                .frame(plain(theme::panel()))
                .show_animated(ctx, queue_fits, |ui| queue_panel(app, ui, &mut out, stage_tint, waves));
            egui::SidePanel::right("lyrics")
                .exact_width(LYRICS_WIDTH)
                .resizable(false)
                .show_separator_line(false)
                .frame(plain(theme::panel()))
                .show_animated(ctx, lyrics_fits, |ui| lyrics_panel(app, ui, &mut out, stage_tint));
        }
        egui::CentralPanel::default().frame(plain(theme::base())).show(ctx, |ui| {
            if queue_instead {
                queue_panel(app, ui, &mut out, stage_tint, waves);
            } else {
                content(app, ui, &mut out, stage_tint, waves);
            }
        });
    }
    app.title_bar.paint(frame);
    paint_scrubber(ctx, &scrub);
    sign_in_dialog(app, ctx, &mut out);
    notice(app, ctx, &mut out);
    release_notes(app, ctx, &mut out);
    sidebar_hint_dialog(app, ctx, &mut out);
    folder_dialog(app, ctx, &mut out);
    tag_dialog(app, ctx, &mut out);
    out
}

#[derive(Clone, PartialEq)]
pub struct OverlayEntry {
    pub index: usize,
    pub title: String,
    pub subtitle: String,
    pub cover: String,
}

#[derive(Clone, PartialEq)]
pub struct OverlayView {
    pub controls: bool,
    pub cover_visible: bool,
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub track: Option<OverlayEntry>,
    pub next_up: Vec<OverlayEntry>,
    pub cover_shape: usize,
}

impl OverlayView {
    fn of(app: &App) -> Self {
        let entry = |index: usize, item: &Item| OverlayEntry {
            index,
            title: item.title.clone(),
            subtitle: item.subtitle.clone(),
            cover: app.saved.covers.of(item).to_owned(),
        };
        let upcoming = overlay_upcoming(app);
        let rows = if app.saved.overlay_next_up {
            app.saved.queue.len().saturating_sub(upcoming).min(OVERLAY_ROWS)
        } else {
            0
        };
        Self {
            controls: app.saved.overlay_controls,
            cover_visible: app.saved.overlay_cover,
            cover_shape: app.saved.cover_shape,
            playing: app.playing(),
            position_ms: app.player.position_ms(),
            duration_ms: app.player.duration_ms(),
            track: app
                .saved
                .current
                .and_then(|current| Some(entry(current, app.saved.queue.get(current)?))),
            next_up: (upcoming..upcoming + rows)
                .map(|index| entry(index, &app.saved.queue[index]))
                .collect(),
        }
    }

    pub fn height(&self) -> f32 {
        overlay_height(self.next_up.len(), self.controls)
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn draw_overlay_card(ctx: &egui::Context, view: &OverlayView, art: &Art, opacity: f32) -> Vec<Action> {
    sync_theme(ctx, theme::generation());
    let mut out = Vec::new();
    egui::CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
        ui.multiply_opacity(opacity);
        overlay_card(view, art, ui, &mut out);
    });
    out
}

pub fn overlay(app: &App, ctx: &egui::Context) -> Vec<Action> {
    sync_theme(ctx, theme::generation());
    let mut out = Vec::new();
    let open = app.saved.overlay && app.overlay_open;
    #[cfg(all(unix, not(target_os = "macos")))]
    if hotkeys::layer_overlay() {
        return layer_overlay(app, open);
    }
    if !open {
        forget_overlay_window();
        return out;
    }
    let home = app.overlay_origin.unwrap_or(OVERLAY_HOME);
    let saved = app.saved.overlay_position.unwrap_or(OVERLAY_HOME);
    let builder = egui::ViewportBuilder::default()
        .with_title(OVERLAY_TITLE)
        .with_inner_size([OVERLAY_WIDTH, OverlayView::of(app).height()])
        .with_position(home)
        .with_decorations(false)
        .with_always_on_top()
        .with_transparent(!cfg!(windows))
        .with_taskbar(false)
        .with_resizable(false)
        .with_active(false);
    ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("overlay"), builder, |ctx, _| {
        style_overlay_window(ctx, usable_opacity(app.saved.overlay_opacity));
        egui::CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            if !cfg!(windows) {
                ui.multiply_opacity(usable_opacity(app.saved.overlay_opacity));
            }
            overlay_card(&OverlayView::of(app), &app.art, ui, &mut out);
        });
        let (outer, closing) = ctx.input(|input| (input.viewport().outer_rect, input.viewport().close_requested()));
        let near = |target: [f32; 2]| outer.is_some_and(|outer| (outer.min - pos2(target[0], target[1])).length() <= 1.0);
        if app.overlay_snapping {
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos2(OVERLAY_HOME[0], OVERLAY_HOME[1])));
            ctx.request_repaint();
            if near(OVERLAY_HOME) {
                out.push(Action::OverlaySnapped);
            }
        } else if let (Some(outer), false) = (outer, near(saved)) {
            out.push(Action::OverlayMoved([outer.min.x, outer.min.y]));
        }
        if closing {
            out.push(Action::ToggleOverlay);
        }
    });
    out
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn layer_overlay(app: &App, open: bool) -> Vec<Action> {
    if !open {
        if let Some(Some(handle)) = app.layer_overlay.get() {
            handle.hide();
        }
        return Vec::new();
    }
    let started = app.layer_overlay.get_or_init(|| overlay_wayland::Handle::start(app.http_agent()));
    let Some(handle) = started else {
        return vec![Action::ToggleOverlay];
    };
    handle.show(overlay_wayland::Frame {
        view: OverlayView::of(app),
        opacity: usable_opacity(app.saved.overlay_opacity),
        position: app.saved.overlay_position.unwrap_or(OVERLAY_HOME),
    });
    let mut out = handle.actions();
    if app.overlay_snapping {
        out.push(Action::OverlaySnapped);
    }
    out
}

#[cfg(windows)]
static OVERLAY_WINDOW: std::sync::Mutex<(isize, u8)> = std::sync::Mutex::new((0, 0));

#[cfg(windows)]
fn own_overlay_window() -> Option<windows_sys::Win32::Foundation::HWND> {
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId};
    let title: Vec<u16> = OVERLAY_TITLE.encode_utf16().chain([0]).collect();
    let mut window = std::ptr::null_mut();
    loop {
        window = unsafe { FindWindowExW(std::ptr::null_mut(), window, std::ptr::null(), title.as_ptr()) };
        if window.is_null() {
            return None;
        }
        let mut owner = 0;
        unsafe { GetWindowThreadProcessId(window, &mut owner) };
        if owner == unsafe { GetCurrentProcessId() } {
            return Some(window);
        }
    }
}

#[cfg(windows)]
fn style_overlay_window(ctx: &egui::Context, opacity: f32) {
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, LWA_ALPHA, SetLayeredWindowAttributes, SetWindowLongPtrW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    };
    let alpha = (opacity * 255.0) as u8;
    let mut styled = OVERLAY_WINDOW.lock().unwrap();
    if styled.0 != 0 && styled.1 == alpha {
        return;
    }
    let window = if styled.0 != 0 { Some(styled.0 as _) } else { own_overlay_window() };
    let Some(window) = window else {
        ctx.request_repaint();
        return;
    };
    unsafe {
        if styled.0 == 0 {
            let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
            SetWindowLongPtrW(window, GWL_EXSTYLE, style | (WS_EX_NOACTIVATE | WS_EX_LAYERED) as isize);
            let corners = DWMWCP_ROUND;
            DwmSetWindowAttribute(window, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&raw const corners).cast(), 4);
        }
        SetLayeredWindowAttributes(window, 0, alpha, LWA_ALPHA);
    }
    *styled = (window as isize, alpha);
}

#[cfg(windows)]
fn forget_overlay_window() {
    *OVERLAY_WINDOW.lock().unwrap() = (0, 0);
}

#[cfg(not(windows))]
fn style_overlay_window(_: &egui::Context, _: f32) {}

#[cfg(not(windows))]
fn forget_overlay_window() {}

/// Monitor-space position of the pointer, in the same ui-point unit as
/// `viewport().outer_rect` and `ViewportCommand::OuterPosition`.
///
/// egui-winit converts both of those with `pixels_per_point =
/// zoom_factor * native_pixels_per_point` (see `outer_rect_in_points` and the
/// `OuterPosition` handler), so physical pixels -- from `GetCursorPos` or
/// from the egui-supplied pointer position plus the inner rect -- must be
/// divided by exactly that factor to land in the same unit. Dividing by only
/// the native DPI (or only the zoom) would drift the overlay whenever the
/// UI scale differs from 100%.
#[cfg(windows)]
fn physical_to_monitor_points(physical: Pos2, pixels_per_point: f32) -> Pos2 {
    physical / pixels_per_point
}

#[cfg(windows)]
fn cursor_in_points(ctx: &egui::Context) -> Option<Pos2> {
    // Preferred: let egui convert. `interact_pos`/`hover_pos` are already in
    // ui points relative to the content rect, and `inner_rect.min` is in
    // monitor points in the same unit as `outer_rect`, so offsetting needs no
    // DPI or zoom factor at all. This also avoids depending on Windows DPI
    // virtualization for a process whose monitor scale may differ.
    let from_egui = ctx.input(|input| {
        let viewport = input.viewport();
        let pointer = input.pointer.interact_pos().or_else(|| input.pointer.hover_pos());
        pointer
            .zip(viewport.inner_rect)
            .map(|(pointer, inner)| inner.min + pointer.to_vec2())
    });
    if let Some(monitor) = from_egui {
        return Some(monitor);
    }
    // Fallback only (egui has no pointer position yet): `GetCursorPos`
    // returns physical pixels, so divide by the same combined factor egui
    // uses for `outer_rect`/`OuterPosition` -- never by DPI or zoom alone.
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut cursor = POINT { x: 0, y: 0 };
    (unsafe { GetCursorPos(&mut cursor) != 0 })
        .then(|| physical_to_monitor_points(pos2(cursor.x as f32, cursor.y as f32), ctx.pixels_per_point()))
}

#[cfg(not(windows))]
fn cursor_in_points(_: &egui::Context) -> Option<Pos2> {
    None
}

fn overlay_upcoming(app: &App) -> usize {
    app.saved.current.map_or(0, |current| current + 1)
}

fn overlay_base_height(controls: bool) -> f32 {
    2.0 * OVERLAY_PAD + OVERLAY_ART + 38.0 + if controls { 28.0 } else { 0.0 }
}

fn overlay_height(rows: usize, controls: bool) -> f32 {
    let queue_height = if rows > 0 { 28.0 + rows as f32 * OVERLAY_ROW } else { 0.0 };
    overlay_base_height(controls) + queue_height
}

fn overlay_card(view: &OverlayView, art: &Art, ui: &mut Ui, out: &mut Vec<Action>) {
    let rows = view.next_up.len();
    let controls = view.controls;
    let height = overlay_height(rows, controls);
    let area = ui.max_rect();
    let card = Rect::from_min_size(area.min, vec2(area.width(), height));
    ui.painter()
        .rect(card, 8.0, theme::panel(), Stroke::new(1.0_f32, veil(0.1)), StrokeKind::Inside);
    let drag = ui.interact(card, Id::new("overlay-drag"), Sense::drag());
    let grip = Id::new("overlay-grip");
    let outer = ui.ctx().input(|input| input.viewport().outer_rect);
    if drag.drag_started() && !cfg!(windows) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if let (true, Some(cursor), Some(outer)) = (drag.drag_started(), cursor_in_points(ui.ctx()), outer) {
        ui.data_mut(|data| data.insert_temp(grip, cursor - outer.min));
    }
    if let (true, Some(cursor), Some(offset)) = (
        drag.dragged(),
        cursor_in_points(ui.ctx()),
        ui.data(|data| data.get_temp::<Vec2>(grip)),
    ) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::OuterPosition(cursor - offset));
    }
    let inner = card.shrink(OVERLAY_PAD);
    let close = Rect::from_center_size(pos2(inner.right() - 12.0, inner.top() + 12.0), Vec2::splat(28.0));
    let over_card = ui
        .ctx()
        .input(|input| input.pointer.hover_pos())
        .is_some_and(|pointer| card.contains(pointer));
    let seen = animated_bool(ui.ctx(), Id::new("overlay-hover"), over_card, HOVER_TIME);
    let close_tone = theme::muted().gamma_multiply(egui::lerp(OVERLAY_CLOSE_DIM..=1.0, seen));
    if icon_button(
        ui,
        close,
        Id::new("overlay-close"),
        icon::X,
        glyph(14.0),
        close_tone,
        "Hide overlay",
    )
    .clicked()
    {
        out.push(Action::ToggleOverlay);
    }
    let cover = Rect::from_min_size(inner.min, Vec2::splat(OVERLAY_ART));
    let left = if view.cover_visible { cover.right() + 12.0 } else { inner.left() };
    let width = inner.right() - left - 52.0;
    match &view.track {
        Some(track) => {
            if view.cover_visible {
                self::cover(ui, art, &track.cover, cover, view.cover_shape, false);
            }
            let (title, byline) = (pos2(left, cover.center().y - 10.0), pos2(left, cover.center().y + 10.0));
            label(ui, title, Align2::LEFT_CENTER, &track.title, medium(14.0), theme::text(), width);
            label(ui, byline, Align2::LEFT_CENTER, &track.subtitle, sans(12.5), theme::muted(), width);
        }
        None => {
            if view.cover_visible {
                ui.painter().rect_filled(cover, 8.0, theme::raised());
            }
            let at = pos2(left, cover.center().y);
            label(ui, at, Align2::LEFT_CENTER, "Nothing playing", medium(14.0), theme::muted(), width);
        }
    }

    let (duration, position) = (view.duration_ms, view.position_ms);
    let played = if duration > 0 {
        (position as f32 / duration as f32).min(1.0)
    } else {
        0.0
    };
    let bar = Rect::from_min_size(pos2(inner.left(), cover.bottom() + 14.0), vec2(inner.width(), 4.0));
    ui.painter().rect_filled(bar, 2.0, veil(0.16));
    ui.painter().rect_filled(
        Rect::from_min_size(bar.min, vec2(bar.width() * played, bar.height())),
        2.0,
        theme::accent(),
    );
    let (start, end) = (pos2(bar.left(), bar.bottom() + 10.0), pos2(bar.right(), bar.bottom() + 10.0));
    label(
        ui,
        start,
        Align2::LEFT_CENTER,
        &clock(position),
        sans(11.5),
        theme::description_on(theme::panel()),
        60.0,
    );
    label(
        ui,
        end,
        Align2::RIGHT_CENTER,
        &clock(duration),
        sans(11.5),
        theme::description_on(theme::panel()),
        60.0,
    );

    if controls {
        overlay_controls(view, ui, out, pos2(bar.center().x, bar.bottom() + 40.0));
    }

    if rows == 0 {
        return;
    }
    let heading = pos2(inner.left(), card.top() + overlay_base_height(controls) + 14.0);
    label(
        ui,
        heading,
        Align2::LEFT_CENTER,
        "Next up",
        bold(12.0),
        theme::description_on(theme::panel()),
        inner.width(),
    );
    for (at, entry) in view.next_up.iter().enumerate() {
        let top = heading.y + 14.0 + at as f32 * OVERLAY_ROW;
        let slot = Rect::from_min_size(pos2(inner.left(), top), vec2(inner.width(), OVERLAY_ROW));
        let response = ui.interact(slot, Id::new(("overlay-row", entry.index)), Sense::click());
        let hover = hover_of(ui, &response);
        let (below, width) = queue_row(
            ui,
            art,
            &entry.cover,
            &entry.title,
            slot.shrink2(vec2(0.0, 4.0)),
            QueueRowStyle {
                hover,
                ink: theme::text(),
                shape: view.cover_shape,
                current: false,
                cover_visible: view.cover_visible,
            },
        );
        label(ui, below, Align2::LEFT_CENTER, &entry.subtitle, sans(12.5), theme::muted(), width);
        describe(&response, &entry.title);
        if response.clicked() {
            out.push(Action::Jump(entry.index));
        }
    }
}

fn overlay_controls(view: &OverlayView, ui: &Ui, out: &mut Vec<Action>, middle: Pos2) {
    let around = |offset: f32, size: f32| Rect::from_center_size(middle + vec2(offset, 0.0), Vec2::splat(size));
    let tone = if view.track.is_some() { theme::text() } else { theme::faint() };
    if icon_button(
        ui,
        around(-52.0, 36.0),
        Id::new("overlay-previous"),
        icon::SKIP_BACK,
        solid(18.0),
        tone,
        "Previous",
    )
    .clicked()
    {
        out.push(Action::Previous);
    }
    let (symbol, hint) = if view.playing {
        (icon::PAUSE, "Pause")
    } else {
        (icon::PLAY, "Play")
    };
    if icon_button(ui, around(0.0, 40.0), Id::new("overlay-toggle"), symbol, solid(22.0), tone, hint).clicked() {
        out.push(Action::Toggle);
    }
    if icon_button(
        ui,
        around(52.0, 36.0),
        Id::new("overlay-next"),
        icon::SKIP_FORWARD,
        solid(18.0),
        tone,
        "Next",
    )
    .clicked()
    {
        out.push(Action::Next);
    }
}

fn fit(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32, rows: usize) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = TextWrapping {
        max_width: width.max(1.0),
        max_rows: rows,
        break_anywhere: rows == 1,
        overflow_character: Some('…'),
    };
    ui.painter().layout_job(job)
}

fn label(ui: &Ui, at: Pos2, anchor: Align2, text: &str, font: FontId, color: Color32, width: f32) -> Rect {
    let galley = fit(ui, text, font, color, width, 1);
    let rect = anchor.anchor_size(at, galley.size());
    ui.painter().galley(rect.min, galley, color);
    rect
}

fn label_wrap(ui: &Ui, at: Pos2, anchor: Align2, text: &str, font: FontId, color: Color32, width: f32) -> Rect {
    let galley = fit(ui, text, font, color, width, 10);
    let rect = anchor.anchor_size(at, galley.size());
    ui.painter().galley(rect.min, galley, color);
    rect
}

fn artist_spans<'a>(item: &'a Item, subtitle: &str) -> Vec<(Range<usize>, &'a str)> {
    if item.artists.is_empty() && !item.artist_id.is_empty() {
        return vec![(0..subtitle.chars().count(), &item.artist_id)];
    }
    let mut searched = 0;
    let mut spans = Vec::new();
    for (name, browse_id) in &item.artists {
        let later = subtitle[searched..].find(name.as_str()).map(|at| searched + at);
        let Some(start) = later.or_else(|| subtitle.find(name.as_str())) else {
            continue;
        };
        searched = start + name.len();
        let first = subtitle[..start].chars().count();
        spans.push((first..first + name.chars().count(), browse_id.as_str()));
    }
    spans
}

fn text_link(ui: &Ui, id: Id, rect: Rect, origin: Pos2, galley: &Arc<Galley>, hint: &str) -> bool {
    let response = ui.interact(rect, id, Sense::click());
    let hover = hover_of(ui, &response);
    if hover > 0.0 {
        ui.painter().with_clip_rect(rect).galley_with_override_text_color(
            origin,
            galley.clone(),
            theme::muted().lerp_to_gamma(theme::text(), hover),
        );
        let line = Stroke::new(1.0_f32, theme::text().gamma_multiply(hover));
        ui.painter().hline(rect.x_range(), rect.bottom() - 1.0, line);
    }
    describe(&response, hint);
    response.clicked()
}

fn span_rect(galley: &Galley, origin: Pos2, chars: Range<usize>) -> Rect {
    let edge = |at: usize| galley.pos_from_cursor(CCursor::new(at));
    Rect::from_min_max(edge(chars.start).min, edge(chars.end).max).translate(origin.to_vec2() + galley.rect.min.to_vec2())
}

fn album_span(extra: &str, shown: usize) -> Option<Range<usize>> {
    let total = extra.chars().count();
    let start = extra.rfind(" • ").map_or(0, |at| extra[..at + " • ".len()].chars().count());
    let visible = if shown < total { shown.saturating_sub(1) } else { total };
    (start < visible).then_some(start..visible)
}

fn artist_links(ui: &Ui, out: &mut Vec<Action>, item: &Item, id: Id, origin: Pos2, galley: &Arc<Galley>, text: &str) {
    if item.is_artist {
        return;
    }
    for (index, (chars, browse_id)) in artist_spans(item, text).into_iter().enumerate() {
        let rect = span_rect(galley, origin, chars);
        if rect.width() < 1.0 {
            continue;
        }
        if text_link(ui, id.with(index), rect, origin, galley, "Go to artist") {
            out.push(Action::Go(Route::Browse(browse_id.to_owned())));
        }
    }
}

fn byline(ui: &Ui, out: &mut Vec<Action>, item: &Item, id: Id, at: Pos2, font: FontId, width: f32) -> Rect {
    let galley = fit(ui, &item.subtitle, font, theme::muted(), width, 1);
    let rect = Align2::LEFT_CENTER.anchor_size(at, galley.size());
    ui.painter().galley(rect.min, galley.clone(), theme::muted());
    artist_links(ui, out, item, id, rect.min, &galley, &item.subtitle);
    rect
}

fn paragraph(ui: &mut Ui, text: &str, font: FontId, color: Color32, rows: usize) {
    let galley = fit(ui, text, font, color, ui.available_width(), rows);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), galley.size().y), Sense::hover());
    ui.painter().galley(rect.min, galley, color);
}

fn eyebrow(ui: &mut Ui, text: &str, inset: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
    let format = TextFormat {
        font_id: bold(11.0),
        color: theme::description_on(theme::base()),
        extra_letter_spacing: 1.3,
        ..TextFormat::default()
    };
    let mut job = LayoutJob::default();
    job.append(&text.to_uppercase(), 0.0, format);
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(
        pos2(rect.left() + inset, rect.center().y - galley.size().y / 2.0),
        galley,
        theme::description_on(theme::base()),
    );
}

fn animated_bool(ctx: &egui::Context, id: Id, on: bool, time: f32) -> f32 {
    if motion::suppressed() {
        return if on { 1.0 } else { 0.0 };
    }
    ctx.animate_bool_with_time(id, on, time)
}

fn hover_of(ui: &Ui, response: &Response) -> f32 {
    animated_bool(ui.ctx(), response.id, response.hovered() || response.has_focus(), HOVER_TIME)
}

fn describe(response: &Response, name: &str) {
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
    point_at(response);
}

fn point_at(response: &Response) {
    if response.hovered() {
        response.ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

fn centered_text_origin(center: Pos2, size: Vec2, scale: f32) -> Pos2 {
    let half = ((size.y / 2.0) * scale).round() / scale;
    let y = ((center.y - half) * scale).round() / scale;
    pos2(center.x - size.x / 2.0, y)
}

fn centered_galley(ui: &Ui, rect: Rect, galley: Arc<Galley>, color: Color32) {
    let origin = centered_text_origin(rect.center(), galley.size(), ui.ctx().pixels_per_point());
    ui.painter().galley_with_override_text_color(origin, galley, color);
}

fn icon_button(ui: &Ui, rect: Rect, id: Id, symbol: &str, font: FontId, color: Color32, hint: &str) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    let hover = hover_of(ui, &response);
    let pressed = if response.is_pointer_button_down_on() { 1.0 } else { 0.0 };
    let morph = expressive::spring(ui.ctx(), id.with("press"), pressed, expressive::EMPHASIZED_SPATIAL);
    let slot = rect.shrink(pressed * 1.5);
    let fill = if hover > 0.01 || morph > 0.01 {
        theme::translucent(theme::glass(), 0.5 + 0.5 * hover)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().add(expressive::morph(
        Glyph::Circle,
        Glyph::Cookie9,
        morph,
        slot,
        fill,
        Stroke::new(1.0_f32, theme::translucent(theme::glass_stroke(), 0.5 + 0.5 * hover)),
    ));
    let tone = if color == theme::muted() || color == theme::faint() {
        color.lerp_to_gamma(theme::text(), hover)
    } else {
        color
    };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, symbol, font, tone);
    describe(&response, hint);
    response.on_hover_text(hint)
}

fn text_button(ui: &Ui, right_center: Pos2, id: Id, text: &str) -> Response {
    let galley = fit(ui, text, medium(13.0), theme::muted(), 120.0, 1);
    let slot = Align2::RIGHT_CENTER
        .anchor_size(right_center, galley.size())
        .expand2(vec2(10.0, 6.0));
    let response = ui.interact(slot, id, Sense::click());
    let hover = hover_of(ui, &response);
    ui.painter()
        .rect_filled(slot, expressive::RADIUS_MD, translucent(theme::secondary_container(), hover));
    ui.painter().galley_with_override_text_color(
        slot.shrink2(vec2(10.0, 6.0)).min,
        galley,
        theme::muted().lerp_to_gamma(theme::text(), hover),
    );
    describe(&response, text);
    response
}

fn pill(ui: &Ui, at: Pos2, id: Id, symbol: &str, text: &str, primary: bool) -> Response {
    let galley = fit(
        ui,
        text,
        bold(14.0),
        if primary { theme::on_accent() } else { theme::text() },
        240.0,
        1,
    );
    let rect = Rect::from_min_size(at, vec2(galley.size().x + 62.0, 42.0));
    let response = ui.interact(rect, id, Sense::click());
    let hover = hover_of(ui, &response);
    let body = if response.is_pointer_button_down_on() {
        rect.shrink(1.0)
    } else {
        rect
    };
    let fill = if primary {
        theme::accent().lerp_to_gamma(theme::primary_container(), 0.28 * hover)
    } else {
        theme::secondary_container().lerp_to_gamma(theme::tertiary_container(), hover)
    };
    let ink = if primary {
        theme::on_accent()
    } else {
        theme::on_secondary_container()
    };
    ui.painter().rect_filled(body, body.height() / 2.0, fill);
    ui.painter().text(
        pos2(rect.left() + 28.0, rect.center().y),
        Align2::CENTER_CENTER,
        symbol,
        solid(16.0),
        ink,
    );
    ui.painter()
        .galley(pos2(rect.left() + 42.0, rect.center().y - galley.size().y / 2.0), galley, ink);
    describe(&response, text);
    response
}

fn artwork(ui: &Ui, art: &Art, url: &str, rect: Rect, glyph: Glyph) {
    match art.get(ui.ctx(), url, rect.width()) {
        Some(picture) => {
            ui.painter().add(glyph.textured(rect, picture.id, Color32::WHITE));
        }
        None => {
            ui.painter().add(glyph.shape(rect, theme::surface_variant(), Stroke::NONE));
        }
    }
}

fn cover(ui: &Ui, art: &Art, url: &str, rect: Rect, shape: usize, circular: bool) {
    let glyph = if circular { Glyph::Circle } else { expressive::cover_shape(shape) };
    artwork(ui, art, url, rect, glyph);
}

fn morph_cover(ui: &Ui, art: &Art, url: &str, rect: Rect, shape: usize, id: Id) {
    let amount = expressive::spring_hashed(ui.ctx(), id, &(shape, url), 1.0, expressive::FAST_SPATIAL);
    let points = expressive::morph_outline(Glyph::Circle, expressive::cover_shape(shape), amount);
    match art.get(ui.ctx(), url, rect.width()) {
        Some(picture) => {
            ui.painter()
                .add(expressive::textured_outline(rect, points, picture.id, Color32::WHITE));
        }
        None => {
            ui.painter()
                .add(expressive::outline_shape(points, rect, theme::surface_variant(), Stroke::NONE));
        }
    }
}

fn draw_vinyl(painter: &egui::Painter, rect: Rect, phase: f32, tint: Color32) {
    let center = rect.center();
    let radius = rect.width() * 0.5;
    let body = theme::surface_variant()
        .lerp_to_gamma(Color32::BLACK, 0.55)
        .lerp_to_gamma(tint, 0.10);
    painter.add(Shape::Circle(CircleShape {
        center,
        radius,
        fill: body,
        stroke: Stroke::new(1.0_f32, translucent(tint, 0.18)),
    }));
    painter.circle_stroke(center, radius * 0.97, Stroke::new(1.0_f32, translucent(theme::text(), 0.06)));
    for index in 0..VINYL_GROOVES {
        let fraction = 0.62 + index as f32 * 0.07;
        painter.circle_stroke(center, radius * fraction, Stroke::new(1.0_f32, translucent(theme::text(), 0.045)));
    }
    let (sin, cos) = phase.sin_cos();
    for side in [1.0, -1.0] {
        let direction = vec2(cos * side, sin * side);
        painter.line_segment(
            [center + direction * radius * 0.28, center + direction * radius * 0.92],
            Stroke::new(2.0_f32, translucent(tint, 0.16)),
        );
    }
}

fn vinyl_label(ui: &Ui, art: &Art, url: &str, rect: Rect, phase: f32) {
    match art.get(ui.ctx(), url, rect.width()) {
        Some(picture) => ui.painter().add(expressive::textured_outline_rotated(
            rect,
            &VINYL_POINTS,
            picture.id,
            Color32::WHITE,
            phase,
        )),
        None => ui.painter().add(Glyph::Circle.shape(rect, theme::surface_variant(), Stroke::NONE)),
    };
}

fn bars(ui: &Ui, center: Pos2, moving: bool) {
    let moving = moving && !motion::suppressed();
    let time = if moving { ui.input(|input| input.time) } else { 0.9 };
    for bar in 0..3 {
        let wave = (time * (5.2 + bar as f64 * 1.9) + bar as f64 * 2.1).sin() as f32;
        let x = center.x + (bar as f32 - 1.0) * 5.0;
        let top = center.y + 7.0 - (4.0 + 5.0 * (1.0 + wave));
        ui.painter().rect_filled(
            Rect::from_min_max(pos2(x - 1.5, top), pos2(x + 1.5, center.y + 7.0)),
            1.0,
            theme::accent(),
        );
    }
    if moving && ui.input(|input| input.focused) {
        ui.ctx().request_repaint_after(Duration::from_millis(66));
    }
}

fn clock(ms: u64) -> String {
    format!("{}:{:02}", ms / 60_000, ms / 1000 % 60)
}

fn menu_row(ui: &mut Ui, symbol: &str, font: FontId, tint: Color32, text: &str) -> Response {
    wide_row(ui, vec2(MENU_WIDTH, 38.0), symbol, font, tint, text, None)
}

fn wide_row_text_width(width: f32) -> f32 {
    (width - 58.0).max(1.0)
}

fn wide_row_galleys(ui: &Ui, text: &str, description: Option<&str>, width: f32) -> (Arc<Galley>, Option<Arc<Galley>>) {
    let surface = card_surface();
    let title_color = if ui.is_enabled() {
        theme::text()
    } else {
        theme::disabled_title_on(surface)
    };
    let text_width = wide_row_text_width(width);
    let title = fit(ui, text, setting_title_font(), title_color, text_width, 1);
    let description = description.map(|description| {
        fit(
            ui,
            description,
            setting_description_font(),
            theme::description_on(surface),
            text_width,
            4,
        )
    });
    (title, description)
}

fn wide_row(ui: &mut Ui, size: Vec2, symbol: &str, font: FontId, tint: Color32, text: &str, description: Option<&str>) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let hover = hover_of(ui, &response);
    ui.painter()
        .rect_filled(rect, expressive::RADIUS_MD, translucent(theme::secondary_container(), hover));
    let tone = if tint == theme::accent() {
        tint
    } else {
        tint.lerp_to_gamma(theme::text(), hover)
    };
    ui.painter().text(
        pos2(rect.left() + SETTING_ICON_X, rect.center().y),
        Align2::CENTER_CENTER,
        symbol,
        font,
        tone,
    );
    let (title, description) = wide_row_galleys(ui, text, description, rect.width());
    let title_color = if ui.is_enabled() {
        theme::text()
    } else {
        theme::disabled_title_on(card_surface())
    };
    if let Some(description) = description {
        let gap = 2.0;
        let total = title.size().y + gap + description.size().y;
        let top = rect.center().y - total / 2.0;
        ui.painter().galley(pos2(rect.left() + SETTING_TEXT_X, top), title, title_color);
        ui.painter().galley(
            pos2(rect.left() + SETTING_TEXT_X, top + total - description.size().y),
            description,
            theme::description_on(card_surface()),
        );
    } else {
        ui.painter().galley(
            pos2(rect.left() + SETTING_TEXT_X, rect.center().y - title.size().y / 2.0),
            title,
            title_color,
        );
    }
    describe(&response, text);
    response
}

fn switch_row_height(ui: &Ui, scale: f32, width: f32, text: &str, description: Option<&str>) -> f32 {
    if let Some(description) = description {
        setting_row_measure(
            ui,
            scale,
            width,
            text,
            Some(description),
            &SettingControl::Toggle {
                on: false,
                state: RowState::Off,
            },
        )
    } else {
        SETTING_ROW * scale
    }
}

fn switch_row_at(ui: &mut Ui, scale: f32, width: f32, symbol: &str, text: &str, description: Option<&str>, on: bool) -> bool {
    let row_h = switch_row_height(ui, scale, width, text, description);
    let response = wide_row(
        ui,
        vec2(width, row_h),
        symbol,
        glyph(17.0 * scale),
        theme::muted(),
        text,
        description,
    );
    let lit = animated_bool(ui.ctx(), response.id.with("switch"), on, HOVER_TIME);
    let dim = if ui.is_enabled() { 1.0 } else { 0.45 };
    let track = Rect::from_center_size(pos2(response.rect.right() - 27.0, response.rect.center().y), vec2(30.0, 18.0));
    ui.painter().rect_filled(
        track,
        track.height() / 2.0,
        theme::surface_variant().lerp_to_gamma(theme::primary(), lit).gamma_multiply(dim),
    );
    let knob = pos2(egui::lerp(track.left() + 9.0..=track.right() - 9.0, lit), track.center().y);
    ui.painter().circle_filled(
        knob,
        6.0,
        theme::outline().lerp_to_gamma(theme::on_primary(), lit).gamma_multiply(dim),
    );
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, on, text));
    response.clicked() && ui.is_enabled()
}

fn switch_row(ui: &mut Ui, app: &App, width: f32, symbol: &str, text: &str, description: Option<&str>, on: bool) -> bool {
    let scale = app
        .saved
        .ui_scale
        .unwrap_or(1.0)
        .clamp(crate::scale::RELATIVE_MIN, crate::scale::RELATIVE_MAX);
    switch_row_at(ui, scale, width, symbol, text, description, on)
}

fn toggle_row(ui: &mut Ui, app: &App, symbol: &str, text: &str, description: Option<&str>, on: bool, state: RowState) -> bool {
    let row = setting_row(
        ui,
        setting_scale(app),
        symbol,
        text,
        description,
        SettingControl::Toggle { on, state },
    );
    row.response
        .widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, state.interactive(), on, text));
    row.toggled
}

fn menu_divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(MENU_WIDTH, 11.0), Sense::hover());
    ui.painter().hline(
        rect.shrink2(vec2(8.0, 0.0)).x_range(),
        rect.center().y,
        Stroke::new(1.0_f32, theme::outline_variant()),
    );
}

fn song_actions(ui: &mut Ui, cx: &mut Cx, item: &Item) {
    ui.set_width(MENU_WIDTH);
    let (head, _) = ui.allocate_exact_size(vec2(MENU_WIDTH, 56.0), Sense::hover());
    let art = Rect::from_min_size(pos2(head.left() + 8.0, head.center().y - 20.0), Vec2::splat(40.0));
    cover(ui, cx.art, cx.covers.of(item), art, cx.cover_shape, false);
    let (left, width) = (art.right() + 12.0, head.right() - art.right() - 20.0);
    label(
        ui,
        pos2(left, head.center().y - 9.0),
        Align2::LEFT_CENTER,
        &item.title,
        medium(13.5),
        theme::text(),
        width,
    );
    label(
        ui,
        pos2(left, head.center().y + 9.0),
        Align2::LEFT_CENTER,
        &item.subtitle,
        sans(12.5),
        theme::muted(),
        width,
    );
    menu_divider(ui);

    let mut choice = None;
    if menu_row(ui, icon::ARROW_BEND_DOWN_RIGHT, glyph(17.0), theme::muted(), "Play next").clicked() {
        choice = Some(Action::PlayNext(item.clone()));
    }
    if menu_row(ui, icon::LIST_PLUS, glyph(17.0), theme::muted(), "Add to queue").clicked() {
        choice = Some(Action::Enqueue(item.clone()));
    }
    let (font, tint, text) = if cx.is_liked(item) {
        (solid(17.0), theme::accent(), "Remove from Liked songs")
    } else {
        (glyph(17.0), theme::muted(), "Add to Liked songs")
    };
    if menu_row(ui, icon::HEART, font, tint, text).clicked() {
        choice = Some(Action::Like(item.clone()));
    }
    if menu_row(ui, icon::SHARE_NETWORK, glyph(17.0), theme::muted(), "Share").clicked() {
        choice = Some(Action::Share(item.clone()));
    }
    if !item.artist_id.is_empty() || !item.album_id.is_empty() {
        menu_divider(ui);
    }
    if !item.artist_id.is_empty() && menu_row(ui, icon::MICROPHONE_STAGE, glyph(17.0), theme::muted(), "Go to artist").clicked() {
        choice = Some(Action::Go(Route::Browse(item.artist_id.clone())));
    }
    if !item.album_id.is_empty() && menu_row(ui, icon::VINYL_RECORD, glyph(17.0), theme::muted(), "Go to album").clicked() {
        choice = Some(Action::Go(Route::Browse(item.album_id.clone())));
    }
    if let Some(action) = choice {
        cx.out.push(action);
        ui.close();
    }
}

fn song_menu(response: &Response, cx: &mut Cx, item: &Item) {
    if item.is_song() {
        response.context_menu(|ui| song_actions(ui, cx, item));
    }
}

fn track_row(ui: &mut Ui, cx: &mut Cx, items: &[Item], index: usize, number: Option<usize>, trailing: Option<&str>) {
    let item = &items[index];
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let more_slot = Rect::from_center_size(pos2(rect.right() - 24.0, rect.center().y), Vec2::splat(30.0));
    let more = item
        .is_song()
        .then(|| ui.interact(more_slot, response.id.with("more"), Sense::click()));
    let more_open = more.as_ref().is_some_and(|more| egui::Popup::menu(more).is_open());
    let engaged = response.hovered() || response.context_menu_opened() || more_open;
    let hover = animated_bool(ui.ctx(), response.id, engaged, HOVER_TIME);
    let playing = cx.is_playing(item);
    let mid = rect.center().y;
    ui.painter().rect_filled(rect, ROW_RADIUS, veil(0.06 * hover));
    if response.has_focus() {
        ui.painter()
            .rect_stroke(rect, ROW_RADIUS, Stroke::new(1.0_f32, theme::muted()), StrokeKind::Inside);
    }

    let mut left = rect.left() + 12.0;
    match number {
        Some(number) => {
            let slot = pos2(left + 12.0, mid);
            if playing {
                bars(ui, slot, !cx.paused);
            } else {
                ui.painter().text(
                    slot,
                    Align2::CENTER_CENTER,
                    number.to_string(),
                    sans(13.5),
                    theme::description_on(theme::base()),
                );
            }
            left += 40.0;
        }
        None => {
            let art = Rect::from_min_size(pos2(left, mid - 20.0), Vec2::splat(40.0));
            cover(ui, cx.art, cx.covers.of(item), art, cx.cover_shape, item.is_artist);
            if playing {
                ui.painter().rect_filled(art, 5.0, shade(0.6));
                bars(ui, art.center(), !cx.paused);
            }
            left += 54.0;
        }
    }

    let mut right = rect.right() - 14.0;
    if let Some(more) = &more {
        if hover > 0.0 {
            let lift = hover_of(ui, more);
            ui.painter().circle_filled(more_slot.center(), 15.0, veil(0.09 * lift));
            ui.painter().text(
                more_slot.center(),
                Align2::CENTER_CENTER,
                icon::DOTS_THREE,
                glyph(19.0),
                theme::muted().gamma_multiply(hover).lerp_to_gamma(theme::text(), lift),
            );
        }
        describe(more, "More");
        egui::Popup::menu(more).gap(4.0).show(|ui| song_actions(ui, cx, item));
        right -= 36.0;
        label(
            ui,
            pos2(right, mid),
            Align2::RIGHT_CENTER,
            trailing.unwrap_or(item.duration.as_str()),
            sans(13.0),
            theme::muted(),
            60.0,
        );
        right -= 52.0;
        let liked = cx.is_liked(item);
        if liked || hover > 0.0 {
            let slot = Rect::from_center_size(pos2(right - 14.0, mid), Vec2::splat(30.0));
            let (font, color) = if liked {
                (solid(16.0), theme::accent())
            } else {
                (glyph(16.0), theme::muted().gamma_multiply(hover))
            };
            let hint = if liked { "Remove from Liked songs" } else { "Add to Liked songs" };
            if icon_button(ui, slot, response.id.with("like"), icon::HEART, font, color, hint).clicked() {
                cx.out.push(Action::Like(item.clone()));
            }
        }
        right -= 40.0;
    } else {
        ui.painter().text(
            pos2(right - 6.0, mid),
            Align2::CENTER_CENTER,
            icon::CARET_RIGHT,
            glyph(14.0),
            theme::faint(),
        );
        right -= 28.0;
    }
    if rect.width() > 700.0 && !item.extra.is_empty() {
        let column = rect.width() * 0.26;
        let galley = fit(ui, &item.extra, sans(13.0), theme::muted(), column - 12.0, 1);
        let album = Align2::LEFT_CENTER.anchor_size(pos2(right - column, mid), galley.size());
        ui.painter().galley(album.min, galley.clone(), theme::muted());
        let shown = galley.rows.iter().map(|row| row.char_count_excluding_newline()).sum();
        let span = album_span(&item.extra, shown).filter(|_| !item.album_id.is_empty() && !item.is_artist);
        if let Some(span) = span {
            let name = span_rect(&galley, album.min, span);
            if text_link(ui, response.id.with("album"), name, album.min, &galley, "Go to album") {
                cx.out.push(Action::Go(Route::Browse(item.album_id.clone())));
            }
        }
        right -= column + 20.0;
    }

    let title = if playing { theme::accent() } else { theme::text() };
    label(
        ui,
        pos2(left, mid - 10.0),
        Align2::LEFT_CENTER,
        &item.title,
        medium(14.0),
        title,
        right - left,
    );
    let artist = response.id.with("artist");
    byline(ui, cx.out, item, artist, pos2(left, mid + 10.0), sans(13.0), right - left);

    describe(&response, &item.title);
    if response.clicked() {
        cx.activate(items, index);
    }
    song_menu(&response, cx, item);
}

fn card(ui: &Ui, cx: &mut Cx, items: &[Item], index: usize, cell: Rect, id: Id) {
    let item = &items[index];
    let response = ui.interact(cell, id, Sense::click());
    let hover = animated_bool(
        ui.ctx(),
        id,
        response.hovered() || response.has_focus() || response.context_menu_opened(),
        0.14,
    );
    let playing = cx.is_playing(item);
    let art = Rect::from_min_size(cell.min, Vec2::splat(cell.width()));
    let glyph = if item.is_artist {
        Glyph::Circle
    } else {
        expressive::cover_shape(cx.cover_shape)
    };
    cover(ui, cx.art, cx.covers.of(item), art, cx.cover_shape, item.is_artist);
    if hover > 0.0 || playing {
        let lit = if playing { 1.0 } else { hover };
        ui.painter().add(glyph.shape(art, shade(0.28 * lit), Stroke::NONE));
        if item.is_song() {
            let badge = pos2(art.right() - 32.0, art.bottom() - 26.0 - 6.0 * lit);
            ui.painter().circle_filled(badge, 22.0, theme::accent().gamma_multiply(lit));
            let symbol = if playing && !cx.paused { icon::PAUSE } else { icon::PLAY };
            ui.painter().text(
                badge,
                Align2::CENTER_CENTER,
                symbol,
                solid(19.0),
                theme::on_accent().gamma_multiply(lit),
            );
        }
    }
    if response.has_focus() {
        ui.painter()
            .add(glyph.shape(art, Color32::TRANSPARENT, Stroke::new(2.0_f32, theme::primary())));
    }
    let title = if playing { theme::accent() } else { theme::text() };
    label(
        ui,
        pos2(cell.left(), art.bottom() + 24.0),
        Align2::LEFT_CENTER,
        &item.title,
        medium(14.0),
        title,
        cell.width(),
    );
    let below = pos2(cell.left(), art.bottom() + 46.0);
    byline(ui, cx.out, item, id.with("artist"), below, sans(13.0), cell.width());
    describe(&response, &item.title);
    if response.clicked() {
        cx.activate(items, index);
    }
    song_menu(&response, cx, item);
}

fn compact(ui: &Ui, cx: &mut Cx, items: &[Item], index: usize, cell: Rect, id: Id) {
    let item = &items[index];
    let response = ui.interact(cell, id, Sense::click());
    let hover = animated_bool(
        ui.ctx(),
        id,
        response.hovered() || response.has_focus() || response.context_menu_opened(),
        HOVER_TIME,
    );
    let playing = cx.is_playing(item);
    ui.painter().rect_filled(cell, ROW_RADIUS, veil(0.06 * hover));
    let art = Rect::from_min_size(pos2(cell.left() + 8.0, cell.center().y - 24.0), Vec2::splat(48.0));
    cover(ui, cx.art, cx.covers.of(item), art, cx.cover_shape, item.is_artist);
    if playing {
        ui.painter().rect_filled(art, 6.0, shade(0.6));
        bars(ui, art.center(), !cx.paused);
    }
    let (left, width) = (art.right() + 14.0, cell.right() - art.right() - 26.0);
    let title = if playing { theme::accent() } else { theme::text() };
    label(
        ui,
        pos2(left, cell.center().y - 10.0),
        Align2::LEFT_CENTER,
        &item.title,
        medium(14.0),
        title,
        width,
    );
    let below = pos2(left, cell.center().y + 10.0);
    byline(ui, cx.out, item, id.with("artist"), below, sans(13.0), width);
    describe(&response, &item.title);
    if response.clicked() {
        cx.activate(items, index);
    }
    song_menu(&response, cx, item);
}

fn columns(width: f32, minimum: f32, gap: f32) -> (usize, f32) {
    let count = (((width + gap) / (minimum + gap)).floor() as usize).max(1);
    (count, ((width - gap * (count - 1) as f32) / count as f32).floor())
}

fn grid(ui: &mut Ui, count: usize, columns: usize, cell: Vec2, gap: Vec2, mut paint: impl FnMut(&Ui, usize, Rect)) {
    let rows = count.div_ceil(columns);
    let height = rows as f32 * cell.y + rows.saturating_sub(1) as f32 * gap.y;
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    for index in 0..count {
        let offset = vec2(
            (index % columns) as f32 * (cell.x + gap.x),
            (index / columns) as f32 * (cell.y + gap.y),
        );
        let rect = Rect::from_min_size(area.min + offset, cell);
        if ui.is_rect_visible(rect) {
            paint(ui, index, rect);
        }
    }
}

fn section_view(ui: &mut Ui, cx: &mut Cx, section: &Section, id: Id, numbered: bool, fetchable: bool, loading: bool) -> bool {
    let (title, layout, items) = (section.title.as_str(), section.layout, section.items.as_slice());
    let width = ui.available_width();
    let (cards, card_width) = columns(width, CARD_MIN, CARD_GAP);
    let (cells, cell_width) = columns(width, COMPACT_MIN, 12.0);
    let visible = match layout {
        Layout::Cards => cards,
        Layout::Compact => cells * COMPACT_ROWS,
        Layout::Tracks | Layout::Top => section.brief.unwrap_or(usize::MAX),
    };
    let remote = fetchable && section.all.is_some();
    let foldable = !remote && items.len() > visible;
    let mut open = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false);
    let mut navigate = false;
    if !title.is_empty() || foldable || remote {
        let (row, _) = ui.allocate_exact_size(vec2(width, 34.0), Sense::hover());
        label(
            ui,
            row.left_center(),
            Align2::LEFT_CENTER,
            title,
            bold(expressive::typography::HEADLINE_MEDIUM),
            theme::text(),
            (width - 132.0).max(80.0),
        );
        if loading {
            egui::Spinner::new()
                .color(theme::accent())
                .paint_at(ui, Rect::from_center_size(row.right_center() - vec2(16.0, 0.0), Vec2::splat(16.0)));
        } else if remote || foldable {
            let text = if !remote && open { "Show less" } else { "Show all" };
            if text_button(ui, row.right_center(), id.with("fold"), text).clicked() {
                if remote {
                    navigate = true;
                } else {
                    open = !open;
                    ui.data_mut(|data| data.insert_temp(id, open));
                }
            }
        }
        ui.add_space(10.0);
    }
    let shown = if open && !remote { items.len() } else { items.len().min(visible) };
    match layout {
        Layout::Cards => {
            let cell = vec2(card_width, card_width + CARD_TEXT);
            grid(ui, shown, cards, cell, vec2(CARD_GAP, 14.0), |ui, index, rect| {
                card(ui, cx, items, index, rect, id.with(index))
            });
        }
        Layout::Compact => {
            let cell = vec2(cell_width, 64.0);
            grid(ui, shown, cells, cell, vec2(12.0, 2.0), |ui, index, rect| {
                compact(ui, cx, items, index, rect, id.with(index))
            });
        }
        Layout::Tracks => {
            for index in 0..shown {
                track_row(ui, cx, items, index, numbered.then_some(index + 1), None);
            }
        }
        Layout::Top => {
            top_result(ui, cx, items, id);
            for index in 1..shown {
                track_row(ui, cx, items, index, None, None);
            }
        }
    }
    navigate
}

fn top_result(ui: &mut Ui, cx: &mut Cx, items: &[Item], id: Id) {
    let item = &items[0];
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 128.0), Sense::click());
    let hover = hover_of(ui, &response);
    ui.painter().rect_filled(rect, 12.0, veil(0.045 + 0.035 * hover));
    let art = Rect::from_min_size(rect.min + vec2(16.0, 16.0), Vec2::splat(96.0));
    cover(ui, cx.art, cx.covers.of(item), art, cx.cover_shape, item.is_artist);
    let left = art.right() + 22.0;
    let width = rect.right() - left - 150.0;
    label(
        ui,
        pos2(left, rect.center().y - 16.0),
        Align2::LEFT_CENTER,
        &item.title,
        display(38.0),
        theme::text(),
        width,
    );
    let below = pos2(left, rect.center().y + 20.0);
    byline(ui, cx.out, item, id.with("artist"), below, sans(14.0), width);
    let (symbol, text) = if item.is_song() {
        (icon::PLAY, "Play")
    } else {
        (icon::CARET_RIGHT, "Open")
    };
    let button = pill(
        ui,
        pos2(rect.right() - 128.0, rect.center().y - 21.0),
        id.with("top"),
        symbol,
        text,
        item.is_song(),
    );
    describe(&response, &item.title);
    if response.clicked() || button.clicked() {
        cx.activate(items, 0);
    }
    song_menu(&response, cx, item);
    ui.add_space(8.0);
}

fn hero(ui: &mut Ui, cx: &mut Cx, item: &Item, symbol: Option<&str>, playable: bool, pinned: Option<bool>, shuffle: bool) -> (bool, bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), HERO_ART), Sense::hover());
    let art = Rect::from_min_size(rect.min, Vec2::splat(HERO_ART));
    match symbol {
        Some(symbol) => {
            ui.painter()
                .add(Glyph::Cookie12.shape(art, theme::secondary_container(), Stroke::NONE));
            ui.painter().text(
                art.center(),
                Align2::CENTER_CENTER,
                symbol,
                solid(84.0),
                theme::on_secondary_container(),
            );
        }
        None => {
            if item.is_artist {
                artwork(ui, cx.art, &item.thumb, art, Glyph::Circle);
            } else {
                morph_cover(
                    ui,
                    cx.art,
                    &item.thumb,
                    art,
                    cx.cover_shape,
                    Id::new(("hero-cover", item.video_id.as_str())),
                );
            }
        }
    }
    let left = art.right() + 30.0;
    let width = (rect.right() - left).max(120.0);
    let mut bottom = rect.bottom();

    let mut at = pos2(left, bottom - 42.0);
    let mut play_clicked = false;
    let mut shuffle_clicked = false;
    if playable {
        let play = pill(ui, at, ui.id().with("hero-play"), icon::PLAY, "Play", true);
        play_clicked = play.clicked();
        at.x = play.rect.right() + 10.0;
        if shuffle {
            let button = pill(ui, at, ui.id().with("hero-shuffle"), icon::SHUFFLE, "Shuffle", false);
            shuffle_clicked = button.clicked();
        }
    }
    if let Some(pinned) = pinned {
        let slot = Rect::from_min_size(at, Vec2::splat(42.0));
        let (font, color, hint) = if pinned {
            (solid(19.0), theme::accent(), "Remove from library")
        } else {
            (glyph(19.0), theme::muted(), "Save to library")
        };
        if icon_button(ui, slot, ui.id().with("hero-pin"), icon::BOOKMARK_SIMPLE, font, color, hint).clicked() {
            cx.out.push(Action::Pin(item.clone()));
        }
        at.x = slot.right() + 10.0;
    }
    let share = Rect::from_min_size(at, Vec2::splat(42.0));
    if symbol.is_none()
        && icon_button(
            ui,
            share,
            ui.id().with("hero-share"),
            icon::SHARE_NETWORK,
            glyph(19.0),
            theme::muted(),
            "Copy link",
        )
        .clicked()
    {
        cx.out.push(Action::Share(item.clone()));
    }
    bottom -= 60.0;

    for (text, font, color, linked) in [
        (&item.subtitle, sans(14.0), theme::muted(), false),
        (&item.extra, medium(15.0), theme::text(), true),
    ] {
        if !text.is_empty() {
            let galley = fit(ui, text, font, color, width, 1);
            let line = Align2::LEFT_BOTTOM.anchor_size(pos2(left, bottom), galley.size());
            ui.painter().galley(line.min, galley.clone(), color);
            if linked {
                artist_links(ui, cx.out, item, ui.id().with("hero-artist"), line.min, &galley, text);
            }
            bottom = line.top() - 5.0;
        }
    }
    let size = match item.title.chars().count() {
        0..=16 => 68.0,
        17..=34 => 50.0,
        _ => 38.0,
    };
    let title = fit(ui, &item.title, display(size), theme::text(), width, 2);
    ui.painter().galley(pos2(left, bottom - title.size().y), title, theme::text());
    (play_clicked, shuffle_clicked)
}

fn skeleton(ui: &mut Ui) {
    let pulse = veil(0.05 + 0.025 * (motion::clock(ui.ctx()) * 3.2).sin());
    if motion::animating(ui.ctx()) {
        ui.ctx().request_repaint_after(Duration::from_millis(60));
    }
    let (count, side) = columns(ui.available_width(), CARD_MIN, CARD_GAP);
    for _ in 0..2 {
        let (heading, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
        ui.painter()
            .rect_filled(Rect::from_min_size(heading.min + vec2(0.0, 6.0), vec2(190.0, 22.0)), 6.0, pulse);
        ui.painter().rect_filled(
            Rect::from_center_size(heading.right_center() - vec2(34.0, 0.0), vec2(56.0, 14.0)),
            7.0,
            pulse,
        );
        ui.add_space(10.0);
        grid(
            ui,
            count,
            count,
            vec2(side, side + CARD_TEXT),
            vec2(CARD_GAP, 0.0),
            |ui, _, cell| {
                ui.painter()
                    .rect_filled(Rect::from_min_size(cell.min, Vec2::splat(side)), ART_RADIUS, pulse);
                ui.painter().rect_filled(
                    Rect::from_min_size(cell.min + vec2(0.0, side + 14.0), vec2(side * 0.7, 13.0)),
                    4.0,
                    pulse,
                );
                ui.painter().rect_filled(
                    Rect::from_min_size(cell.min + vec2(0.0, side + 35.0), vec2(side * 0.45, 12.0)),
                    4.0,
                    pulse,
                );
            },
        );
        ui.add_space(26.0);
    }
}

fn message(ui: &mut Ui, symbol: &str, title: &str, hint: &str) -> Rect {
    ui.add_space(72.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 132.0), Sense::hover());
    let center = rect.center_top();
    let halo = center + vec2(0.0, 34.0);
    ui.painter().add(Glyph::Circle.shape(
        Rect::from_center_size(halo, Vec2::splat(68.0)),
        theme::secondary_container(),
        Stroke::NONE,
    ));
    ui.painter()
        .text(halo, Align2::CENTER_CENTER, symbol, solid(34.0), theme::on_secondary_container());
    label(
        ui,
        center + vec2(0.0, 92.0),
        Align2::CENTER_CENTER,
        title,
        bold(18.0),
        theme::text(),
        rect.width(),
    );
    label(
        ui,
        center + vec2(0.0, 118.0),
        Align2::CENTER_CENTER,
        hint,
        sans(14.0),
        theme::muted(),
        rect.width(),
    );
    rect
}

fn stamp(millis: u64) -> Option<chrono::DateTime<chrono::Local>> {
    if millis == 0 {
        None
    } else {
        Local.timestamp_millis_opt(millis as i64).single()
    }
}

fn recent_day(item: &Item, today: &str, yesterday: &str) -> (String, String) {
    let Some(at) = stamp(item.played_at) else {
        return ("earlier".to_owned(), "Earlier".to_owned());
    };
    let key = at.format("%Y-%m-%d").to_string();
    let title = if key == today {
        "Today"
    } else if key == yesterday {
        "Yesterday"
    } else {
        return (key, at.format("%d %b").to_string());
    };
    (key, title.to_owned())
}

fn local_toolbar(ui: &mut Ui, cx: &mut Cx, filter: &mut String, id: Id, sort: Option<LocalSort>, clear: bool) {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
    let field = Rect::from_min_size(row.min, vec2((row.width() - 132.0).clamp(140.0, 320.0), 42.0));
    let background = ui.painter().add(Shape::Noop);
    ui.painter().text(
        pos2(field.left() + 20.0, field.center().y),
        Align2::CENTER_CENTER,
        icon::MAGNIFYING_GLASS,
        glyph(17.0),
        theme::muted(),
    );
    let input = Rect::from_min_max(pos2(field.left() + 38.0, field.top()), pos2(field.right() - 36.0, field.bottom()));
    let response = ui
        .scope_builder(
            UiBuilder::new().max_rect(input).layout(egui::Layout::left_to_right(Align::Center)),
            |ui| {
                ui.add(
                    egui::TextEdit::singleline(filter)
                        .id(id.with("filter"))
                        .frame(false)
                        .margin(Margin::ZERO)
                        .desired_width(input.width())
                        .font(sans(14.0))
                        .text_color(theme::text())
                        .hint_text(RichText::new("Search in this list").color(theme::description_on(theme::base()))),
                )
            },
        )
        .inner;
    let focus = animated_bool(ui.ctx(), id.with("filter-focus"), response.has_focus(), 0.12);
    let stroke = Stroke::new(1.0 + focus, theme::outline().lerp_to_gamma(theme::primary(), focus));
    ui.painter().set(
        background,
        RectShape::new(field, field.height() / 2.0, theme::floating(), stroke, StrokeKind::Inside),
    );
    if !filter.is_empty()
        && icon_button(
            ui,
            Rect::from_center_size(pos2(field.right() - 20.0, field.center().y), Vec2::splat(30.0)),
            id.with("filter-clear"),
            icon::X,
            glyph(14.0),
            theme::muted(),
            "Clear search",
        )
        .clicked()
    {
        filter.clear();
        response.request_focus();
    }
    if let Some(sort) = sort {
        if text_button(ui, row.right_center(), id.with("sort"), sort.label()).clicked() {
            cx.out.push(Action::CycleLocalSort);
        }
    } else if clear && text_button(ui, row.right_center(), id.with("clear"), "Clear history").clicked() {
        cx.out.push(Action::ClearHistory);
    }
}

fn local_header(ui: &mut Ui, cx: &mut Cx, title: &str, symbol: &str, items: &[Item]) {
    let count = if items.len() == 1 {
        "1 song".to_owned()
    } else {
        format!("{} songs", items.len())
    };
    let header = Item {
        title: title.to_owned(),
        subtitle: count,
        ..Item::default()
    };
    let (play, shuffle) = hero(ui, cx, &header, Some(symbol), !items.is_empty(), None, true);
    if play {
        cx.out.push(Action::Play(items.to_vec(), 0));
    }
    if shuffle {
        cx.out.push(Action::ShufflePlay(items.to_vec()));
    }
    ui.add_space(18.0);
}

fn liked_view(ui: &mut Ui, cx: &mut Cx, saved: &[Item], filter: &mut String, sort: LocalSort) {
    local_header(ui, cx, "Liked songs", icon::HEART, saved);
    local_toolbar(ui, cx, filter, ui.id().with("liked"), Some(sort), false);
    ui.add_space(16.0);
    if saved.is_empty() {
        message(ui, icon::HEART, "No liked songs yet", "Tap the heart on any track to keep it here.");
        return;
    }
    let shown = liked_items(saved, filter, sort);
    if shown.is_empty() {
        message(ui, icon::MAGNIFYING_GLASS, "No liked songs found", "Try a different search.");
        return;
    }
    for index in 0..shown.len() {
        track_row(ui, cx, &shown, index, None, None);
    }
}

fn recent_view(ui: &mut Ui, cx: &mut Cx, saved: &[Item], filter: &mut String) {
    local_header(ui, cx, "Recently played", icon::CLOCK_COUNTER_CLOCKWISE, saved);
    local_toolbar(ui, cx, filter, ui.id().with("recent"), None, !saved.is_empty());
    ui.add_space(16.0);
    if saved.is_empty() {
        message(
            ui,
            icon::CLOCK_COUNTER_CLOCKWISE,
            "Nothing played yet",
            "Tracks you listen to are remembered here.",
        );
        return;
    }
    let shown = recent_items(saved, filter);
    if shown.is_empty() {
        message(ui, icon::MAGNIFYING_GLASS, "Nothing found in history", "Try a different search.");
        return;
    }
    let now = Local::now();
    let today = now.format("%Y-%m-%d").to_string();
    let yesterday = (now - chrono::Duration::days(1)).format("%Y-%m-%d").to_string();
    let mut group = String::new();
    for (index, item) in shown.iter().enumerate() {
        let (key, title) = recent_day(item, &today, &yesterday);
        if group != key {
            group = key;
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
            label(
                ui,
                row.left_center(),
                Align2::LEFT_CENTER,
                &title,
                bold(expressive::typography::TITLE_MEDIUM),
                theme::text(),
                row.width(),
            );
            ui.add_space(6.0);
        }
        let time = stamp(item.played_at).map(|at| at.format("%H:%M").to_string());
        track_row(ui, cx, &shown, index, None, time.as_deref());
    }
}

fn page(ui: &mut Ui, cx: &mut Cx, load: Option<&Load>, pinned: &[Item], query: Option<&str>) {
    match load {
        Some(Load::Ready(page)) => {
            if let Some(header) = &page.header {
                let saved = pinned.iter().any(|item| item.browse_id == header.browse_id);
                let playable = page.sections.iter().flat_map(|section| &section.items).any(Item::is_song);
                if hero(ui, cx, header, None, playable, Some(saved), false).0 {
                    cx.out.push(Action::Play(page.songs(), 0));
                }
                ui.add_space(8.0);
            }
            if let (true, Some(query)) = (page.sections.is_empty(), query) {
                message(
                    ui,
                    icon::MAGNIFYING_GLASS,
                    &format!("Nothing found for \"{query}\""),
                    "Check the spelling or try fewer words.",
                );
            }
            for (index, section) in page.sections.iter().enumerate() {
                ui.add_space(if index == 0 && page.header.is_none() { 4.0 } else { 26.0 });
                let numbered = section.layout == Layout::Tracks
                    && page
                        .header
                        .as_ref()
                        .is_some_and(|header| !header.is_artist && section.items.iter().all(|item| item.thumb == header.thumb));
                let id = ui.id().with(index);
                let loading = cx.loading_sections.contains(&index);
                if section_view(
                    ui,
                    cx,
                    section,
                    id,
                    numbered,
                    page.header.as_ref().is_some_and(|header| header.is_artist),
                    loading,
                ) {
                    cx.out.push(Action::ShowAll(index));
                }
            }
            if page.partial {
                ui.add_space(26.0);
                skeleton(ui);
            }
        }
        Some(Load::Failed(error)) => {
            let rect = message(ui, icon::WARNING_CIRCLE, "This page did not load", error);
            ui.add_space(12.0);
            let (row, _) = ui.allocate_exact_size(vec2(rect.width(), 42.0), Sense::hover());
            if pill(
                ui,
                pos2(row.center().x - 70.0, row.top()),
                ui.id().with("retry"),
                icon::ARROW_CLOCKWISE,
                "Try again",
                false,
            )
            .clicked()
            {
                cx.out.push(Action::Reload);
            }
        }
        _ => skeleton(ui),
    }
}

fn mood(ui: &Ui, name: &str, tint: Option<Color32>, floor: Color32, brightness: f32) -> Color32 {
    mood_ctx(ui.ctx(), name, tint, floor, brightness)
}

fn mood_ctx(ctx: &egui::Context, name: &str, tint: Option<Color32>, floor: Color32, brightness: f32) -> Color32 {
    let target = tint.map_or(floor, |tint| {
        let mut color = Hsva::from(tint);
        color.s = (color.s * 1.5).min(0.8);
        color.v = brightness;
        floor.lerp_to_gamma(Color32::from(color), 0.8)
    });
    if motion::suppressed() {
        return target;
    }
    let channel = |index: usize, value: u8| ctx.animate_value_with_time(Id::new((name, index)), value as f32, 0.6) as u8;
    Color32::from_rgb(channel(0, target.r()), channel(1, target.g()), channel(2, target.b()))
}

fn playing_tint(app: &App, ctx: &egui::Context, item: &Item) -> Option<Color32> {
    let cover = app.saved.covers.of(item);
    let key = Id::new(("cover-tint", cover.to_owned()));
    if let Some(tint) = app.art.get(ctx, cover, BAR_ART).map(|picture| picture.tint) {
        ctx.data_mut(|data| data.insert_temp(key, tint));
        return Some(tint);
    }
    ctx.data(|data| data.get_temp::<Color32>(key))
}

fn playing_mood(ctx: &egui::Context, tint: Option<Color32>) -> Color32 {
    mood_ctx(ctx, "stage", tint, theme::panel(), STAGE_MOOD)
}

fn luminance(color: Color32) -> f32 {
    let linear = egui::Rgba::from(color);
    0.2126 * linear.r() + 0.7152 * linear.g() + 0.0722 * linear.b()
}

fn dimmed(color: Color32, limit: f32) -> Color32 {
    let scale = limit / luminance(color);
    if scale >= 1.0 {
        return color;
    }
    let linear = egui::Rgba::from(color);
    Color32::from(egui::Rgba::from_rgb(linear.r() * scale, linear.g() * scale, linear.b() * scale))
}

fn wash(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    if top == bottom {
        return;
    }
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    painter.add(Shape::mesh(mesh));
}

fn backdrop_shapes(ui: &Ui, area: Rect, time: f32) {
    let painter = ui.painter().with_clip_rect(area);
    let pieces: [(f32, f32, f32, Glyph, Color32, f32); 5] = [
        (0.86, 0.18, 116.0, Glyph::Circle, theme::primary_container(), 0.0),
        (0.70, 0.76, 88.0, Glyph::Pentagon, theme::tertiary_container(), 1.7),
        (0.97, 0.60, 72.0, Glyph::Cookie9, theme::secondary_container(), 3.1),
        (0.54, 0.10, 56.0, Glyph::Zigzag, theme::primary_container(), 4.6),
        (0.34, 0.88, 64.0, Glyph::Flower, theme::tertiary_container(), 5.8),
    ];
    for (x, y, size, glyph, color, phase) in pieces {
        let wave = time * 0.22 + phase;
        let shift = vec2(wave.sin() * 9.0, (wave * 0.73 + 1.1).cos() * 7.0);
        let scale = 1.0 + (wave * 0.51).sin() * 0.045;
        let alpha = 0.12 + 0.035 * (wave * 0.83).sin();
        let center = pos2(area.left() + area.width() * x, area.top() + area.height() * y) + shift;
        let slot = Rect::from_center_size(center, Vec2::splat(size * scale));
        painter.add(glyph.shape(slot, translucent(color, alpha), Stroke::NONE));
    }
}

fn wave_strip(rect: Rect, color: Color32, amplitude: f32) -> Shape {
    let steps = ((rect.width() / 6.0).max(4.0) as usize).max(4);
    let middle = rect.center().y;
    let mut points = Vec::with_capacity(steps * 2);
    for index in 0..=steps {
        let x = rect.left() + rect.width() * index as f32 / steps as f32;
        let wave = (index as f32 * 0.9).sin() * amplitude;
        points.push(pos2(x, middle - rect.height() * 0.5 + wave));
    }
    for index in (0..=steps).rev() {
        let x = rect.left() + rect.width() * index as f32 / steps as f32;
        let wave = (index as f32 * 0.9).sin() * amplitude;
        points.push(pos2(x, middle + rect.height() * 0.5 + wave));
    }
    Shape::Path(PathShape {
        points,
        closed: true,
        fill: color,
        stroke: PathStroke::NONE,
    })
}

fn wave_amplitude(settle: f32) -> f32 {
    (1.0 - settle) * WAVE_AMPLITUDE
}

fn wave_points(strip: Rect, amplitude: f32, phase: f32) -> Vec<Pos2> {
    let steps = ((strip.width() / 8.0).max(6.0) as usize).max(6);
    let mut points = Vec::with_capacity((steps + 1) * 2);
    for index in 0..=steps {
        let t = index as f32 / steps as f32;
        let taper = (t * std::f32::consts::PI).sin();
        let sweep = t * std::f32::consts::TAU;
        let wave = 0.75 * (sweep + phase).sin() + 0.25 * (sweep * 2.0 - phase * 2.0).sin();
        points.push(pos2(strip.left() + strip.width() * t, strip.top() + amplitude * taper * wave));
    }
    for index in (0..=steps).rev() {
        let t = index as f32 / steps as f32;
        points.push(pos2(strip.left() + strip.width() * t, strip.bottom()));
    }
    points
}

fn wave_band(painter: &egui::Painter, strip: Rect, color: Color32, amplitude: f32, phase: f32) {
    if amplitude.abs() < WAVE_MIN {
        return;
    }
    let clip = Rect::from_min_max(
        pos2(strip.left(), strip.top() - WAVE_AMPLITUDE),
        pos2(strip.right(), strip.bottom()),
    );
    painter.with_clip_rect(clip).add(Shape::Path(PathShape {
        points: wave_points(strip, amplitude, phase),
        closed: true,
        fill: color,
        stroke: PathStroke::NONE,
    }));
}

fn wave_surface(ripple: f32, level: f32, phase: f32) -> f32 {
    let breath = (WAVE_BREATH_BASE + WAVE_BREATH_RANGE * (phase * 2.0).sin()) * level.clamp(0.0, 1.0);
    (ripple + breath).clamp(-WAVE_AMPLITUDE, WAVE_AMPLITUDE)
}

fn wave_seam(ui: &Ui, strip: Rect, color: Color32, ripple: f32, phase: f32, level: f32) {
    wave_band(ui.painter(), strip, color, wave_surface(ripple, level, phase), phase);
}

#[derive(Clone, Copy, Debug)]
struct SpectrumLayout {
    card: Option<Rect>,
    strip: Rect,
}

fn spectrum_layout(stage: Rect, area: Rect, focused: bool, visible: bool, position: SpectrumPosition) -> SpectrumLayout {
    let card_left = stage.right();
    let card_right = area.right() - 24.0;
    let card_top = area.top() + 24.0;
    let edge = (area.bottom() - SPECTRUM_BOTTOM).max(area.top());
    let (strip_top, strip_bottom) = if position == SpectrumPosition::Bottom {
        let top = edge - SPECTRUM_HEIGHT.min(edge - area.top());
        (top, edge)
    } else {
        let top = (area.top() + SPECTRUM_TOP).min(area.bottom());
        (top, top + SPECTRUM_HEIGHT.min(area.bottom() - top))
    };
    let card_bottom = if position == SpectrumPosition::Bottom && visible {
        strip_top - SPECTRUM_CARD_GAP
    } else {
        edge
    };
    let card = if !focused && stage.width() > 160.0 && card_right > card_left && card_bottom > card_top + 56.0 {
        Some(Rect::from_min_max(pos2(card_left, card_top), pos2(card_right, card_bottom)))
    } else {
        None
    };
    let (left, right) = match (position, card) {
        (SpectrumPosition::Bottom, Some(card)) => (card.left() + SPECTRUM_CARD_INSET, card.right() - SPECTRUM_CARD_INSET),
        _ => (stage.left() + SPECTRUM_LEFT_CLEARANCE, stage.right() - SPECTRUM_RIGHT_MARGIN),
    };
    let (left, right) = if right > left {
        (left.max(area.left()), right.min(area.right()))
    } else {
        let fallback_left = (area.left() + 124.0).max(stage.left() + 12.0);
        let fallback_right = area.right() - 24.0;
        if fallback_right > fallback_left {
            (fallback_left, fallback_right)
        } else {
            (area.left() + 12.0, area.right() - 12.0)
        }
    };
    let left = left.max(area.left()).min(area.right());
    let right = right.min(area.right()).max(left);
    let strip = if visible {
        Rect::from_min_max(pos2(left, strip_top), pos2(right, strip_bottom))
    } else {
        Rect::NOTHING
    };
    SpectrumLayout { card, strip }
}

fn spectrum_color(fraction: f32, tint: Color32) -> Color32 {
    let base = theme::primary().lerp_to_gamma(tint, 0.22);
    let middle = theme::secondary().lerp_to_gamma(tint, 0.18);
    let peak = theme::tertiary().lerp_to_gamma(theme::accent(), 0.35);
    if fraction < 0.55 {
        base.lerp_to_gamma(middle, fraction / 0.55)
    } else {
        middle.lerp_to_gamma(peak, (fraction - 0.55) / 0.45)
    }
}

fn spectrum_slot(strip: Rect, index: usize) -> Rect {
    let step = strip.width() / spectrum::BANDS as f32;
    let gap = SPECTRUM_GAP.min(step * 0.35);
    let width = (step - gap).max(0.75);
    Rect::from_min_size(pos2(strip.left() + index as f32 * step, strip.top()), vec2(width, strip.height()))
}

fn spectrum_bar(slot: Rect, value: u8) -> Option<(Rect, f32)> {
    if value == 0 {
        return None;
    }
    let fraction = (value as f32 / 255.0).clamp(0.0, 1.0);
    let height = (fraction * slot.height()).max(1.0);
    Some((Rect::from_min_max(pos2(slot.left(), slot.bottom() - height), slot.max), fraction))
}

fn spectrum_bars(ui: &Ui, strip: Rect, bands: &[u8; spectrum::BANDS], tint: Color32, opacity: f32) {
    if strip.width() <= 0.0 || opacity <= 0.0 {
        return;
    }
    let track = translucent(theme::outline_variant(), 0.16 * opacity);
    for (index, value) in bands.iter().enumerate() {
        let slot = spectrum_slot(strip, index);
        ui.painter().rect_filled(slot, 2.0, track);
        if let Some((bar, fraction)) = spectrum_bar(slot, *value) {
            ui.painter()
                .rect_filled(bar, 2.0, translucent(spectrum_color(fraction, tint), opacity));
        }
    }
}

fn waves_for(app: &App, ctx: &egui::Context, playing: bool) -> Waves {
    let level = if motion::suppressed() {
        0.0
    } else {
        expressive::spring(ctx, Id::new("wave-level"), if playing { 1.0 } else { 0.0 }, expressive::WAVE_LEVEL).clamp(0.0, 1.0)
    };
    let phase = motion::wave_phase(ctx, playing, level);
    let spring = |id: &str, key: bool| wave_amplitude(expressive::spring_keyed_value(ctx, Id::new(id), key, 1.0, expressive::WAVE));
    Waves {
        bar: spring("wave-bar", app.expanded),
        stage: spring("wave-stage", app.expanded),
        queue: spring("wave-queue", app.saved.queue_open),
        card: spring("wave-card", app.saved.lyrics_open),
        phase,
        level,
    }
}

fn entrance(ui: &Ui, scene: Id) -> f32 {
    if motion::suppressed() {
        return 1.0;
    }
    let now = ui.input(|input| input.time);
    let key = Id::new(("entrance", scene));
    let started = ui.data_mut(|data| *data.get_temp_mut_or_insert_with(key, || now));
    let progress = ((now - started) / PAGE_FADE).clamp(0.0, 1.0) as f32;
    if progress < 1.0 {
        ui.ctx().request_repaint_after(Duration::from_millis(16));
    }
    expressive::smoothstep(progress)
}

fn sticky(ui: &Ui, strip: Rect, title: &str, playable: bool) -> bool {
    ui.interact(strip, Id::new("sticky"), Sense::click());
    let mid = strip.bottom() - STICKY_HEIGHT / 2.0;
    let mut left = strip.left() + PAGE_MARGIN as f32;
    let mut clicked = false;
    if playable {
        let slot = Rect::from_center_size(pos2(left + 20.0, mid), Vec2::splat(40.0));
        let play = ui.interact(slot, Id::new("sticky-play"), Sense::click());
        let hover = hover_of(ui, &play);
        let pressed = if play.is_pointer_button_down_on() { 1.0 } else { 0.0 };
        let lift = expressive::spring(ui.ctx(), play.id.with("fab"), hover, expressive::EMPHASIZED_SPATIAL);
        let fab = Rect::from_center_size(slot.center(), Vec2::splat(38.0 + 4.0 * lift - 2.0 * pressed));
        ui.painter().add(expressive::morph(
            Glyph::Circle,
            Glyph::Puffy,
            pressed,
            fab,
            theme::primary_container(),
            Stroke::NONE,
        ));
        ui.painter().text(
            slot.center(),
            Align2::CENTER_CENTER,
            icon::PLAY,
            solid(17.0),
            theme::on_primary_container(),
        );
        describe(&play, "Play");
        clicked = play.clicked();
        left = slot.right() + 16.0;
    }
    let width = strip.right() - left - PAGE_MARGIN as f32;
    label(ui, pos2(left, mid), Align2::LEFT_CENTER, title, bold(18.0), theme::text(), width);
    ui.painter()
        .hline(strip.x_range(), strip.bottom() - 0.5, Stroke::new(1.0_f32, veil(0.07)));
    clicked
}

fn topbar(app: &mut App, ui: &mut Ui, out: &mut Vec<Action>) {
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), TOPBAR_HEIGHT), Sense::hover());
    let mid = bar.center().y;
    let mut left = bar.left() + 24.0;
    let steps = [
        (icon::CARET_LEFT, app.at > 0, Action::Back, "Back"),
        (icon::CARET_RIGHT, app.at + 1 < app.history.len(), Action::Forward, "Forward"),
    ];
    for (symbol, enabled, action, hint) in steps {
        let slot = Rect::from_center_size(pos2(left + 18.0, mid), Vec2::splat(36.0));
        if !enabled {
            ui.painter().text(
                slot.center(),
                Align2::CENTER_CENTER,
                symbol,
                glyph(17.0),
                theme::faint().gamma_multiply(0.5),
            );
        } else if icon_button(ui, slot, Id::new(hint), symbol, glyph(17.0), theme::muted(), hint).clicked() {
            out.push(action);
        }
        left += 40.0;
    }
    left += 12.0;

    let right_group = 44.0;
    let available = (bar.right() - PAGE_MARGIN as f32 - left - right_group).max(0.0);
    let field_width = available.clamp(220.0, 560.0);
    let compact = field_width < 340.0;
    let field = Rect::from_min_size(pos2(left, mid - 21.0), vec2(field_width, 42.0));
    let background = ui.painter().add(Shape::Noop);
    ui.painter().text(
        pos2(field.left() + 20.0, mid),
        Align2::CENTER_CENTER,
        icon::MAGNIFYING_GLASS,
        glyph(17.0),
        theme::muted(),
    );
    let input_left = field.left() + 42.0;
    let input_right = if app.query.is_empty() {
        field.right() - if compact { 14.0 } else { 66.0 }
    } else {
        field.right() - 44.0
    };
    let input = Rect::from_min_max(
        pos2(input_left, field.top()),
        pos2(input_right.max(input_left + 24.0), field.bottom()),
    );
    let layout = egui::Layout::left_to_right(Align::Center);
    let hint = if compact { "Search" } else { "Search songs, albums, artists" };
    let response = ui
        .scope_builder(UiBuilder::new().max_rect(input).layout(layout), |ui| {
            let edit = egui::TextEdit::singleline(&mut app.query)
                .id(Id::new("search"))
                .frame(false)
                .margin(Margin::ZERO)
                .desired_width(input.width())
                .font(sans(14.5))
                .text_color(theme::text())
                .hint_text(RichText::new(hint).color(theme::description_on(theme::floating())));
            ui.add(edit)
        })
        .inner;
    if std::mem::take(&mut app.focus_search) {
        response.request_focus();
    }
    if response.changed() {
        app.typed = Some(Instant::now());
    }
    let query = app.query.trim();
    if response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) && !query.is_empty() {
        app.typed = None;
        out.push(Action::Go(Route::Search(query.to_owned())));
    }
    let focus = animated_bool(ui.ctx(), Id::new("search-focus"), response.has_focus(), 0.12);
    let stroke = Stroke::new(1.0 + focus, theme::outline().lerp_to_gamma(theme::primary(), focus));
    ui.painter().set(
        background,
        RectShape::new(field, field.height() / 2.0, theme::floating(), stroke, StrokeKind::Inside),
    );
    let trailing = pos2(field.right() - 24.0, mid);
    if app.query.is_empty() {
        if !compact {
            ui.painter().text(
                pos2(field.right() - 16.0, mid),
                Align2::RIGHT_CENTER,
                "Ctrl K",
                sans(12.0),
                theme::description_on(theme::floating()),
            );
        }
    } else if icon_button(
        ui,
        Rect::from_center_size(trailing, Vec2::splat(30.0)),
        Id::new("search-clear"),
        icon::X,
        glyph(14.0),
        theme::muted(),
        "Clear",
    )
    .clicked()
    {
        app.query.clear();
        app.typed = None;
        response.request_focus();
    }
    let menu_slot = Rect::from_center_size(pos2(bar.right() - 28.0, mid), Vec2::splat(36.0));
    let menu = icon_button(
        ui,
        menu_slot,
        Id::new("topbar-menu"),
        icon::DOTS_THREE_VERTICAL,
        glyph(18.0),
        theme::muted(),
        "More options",
    );
    egui::Popup::menu(&menu).gap(4.0).align(egui::RectAlign::BOTTOM_END).show(|ui| {
        ui.set_width(MENU_WIDTH);
        if menu_row(ui, icon::SPARKLE, glyph(15.0), theme::muted(), "What's new").clicked() {
            out.push(Action::OpenNotes);
            ui.close();
        }
    });
    ui.allocate_rect(bar, Sense::hover());
}

fn content(app: &mut App, ui: &mut Ui, out: &mut Vec<Action>, stage: Color32, waves: Waves) {
    let area = ui.max_rect();
    let route = app.route().clone();
    let header = match app.pages.get(&route) {
        Some(Load::Ready(page)) => page.header.as_ref().map(|header| (header.thumb.as_str(), HERO_ART)),
        _ => None,
    };
    let playing = app.now_playing().map(|item| (app.saved.covers.of(item), BAR_ART));
    let picture = |source: Option<(&str, f32)>| source.and_then(|(thumb, size)| app.art.get(ui.ctx(), thumb, size));
    let tint = cover_palette_tint(
        app.saved.dynamic_colors,
        picture(header).or_else(|| picture(playing)).map(|picture| picture.tint),
    );
    let glow = if app.saved.dynamic_colors {
        mood(ui, "ambient", tint, theme::base(), 0.36)
    } else {
        theme::base()
    };
    let haze = Rect::from_min_size(area.min, vec2(area.width(), AMBIENT_HEIGHT.min(area.height())));
    wash(ui.painter(), haze, glow, theme::base());
    backdrop_shapes(ui, haze, motion::clock(ui.ctx()));
    topbar(app, ui, out);

    let shown = entrance(ui, Id::new((&route, app.nav_epoch)));
    let headline: Option<(String, bool)> = match (&route, app.pages.get(&route)) {
        (Route::Liked, _) => Some(("Liked songs".to_owned(), !app.saved.liked.is_empty())),
        (Route::Recent, _) => Some(("Recently played".to_owned(), !app.saved.recent.is_empty())),
        (Route::Browse(_), Some(Load::Ready(page))) => page.header.as_ref().map(|header| {
            let playable = page.sections.iter().flat_map(|section| &section.items).any(Item::is_song);
            (header.title.clone(), playable)
        }),
        (Route::Section(_, title), Some(Load::Ready(page))) => {
            let playable = page.sections.iter().flat_map(|section| &section.items).any(Item::is_song);
            Some((title.clone(), playable))
        }
        _ => None,
    };
    let mut local_filter = std::mem::take(&mut app.local_filter);
    let margin = Margin {
        left: PAGE_MARGIN,
        right: PAGE_MARGIN,
        top: 8,
        bottom: 56,
    };
    let scrolled = if route == Route::Library {
        egui::ScrollArea::vertical()
            .id_salt((&route, app.library_tab))
            .auto_shrink(false)
            .show(ui, |ui| {
                Frame::new().inner_margin(margin).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_opacity(shown);
                    library_page(app, ui, out);
                });
            })
    } else {
        let mut cx = Cx {
            art: &app.art,
            covers: &app.saved.covers,
            playing: app.now_playing().map_or("", |item| item.video_id.as_str()),
            paused: app.player.paused(),
            liked: &app.saved.liked,
            single: matches!(route, Route::Search(_) | Route::Home),
            cover_shape: app.saved.cover_shape,
            loading_sections: app
                .fetching_all
                .iter()
                .filter(|(fetching, _)| *fetching == route)
                .map(|(_, at)| *at)
                .collect(),
            out: &mut *out,
        };
        egui::ScrollArea::vertical().id_salt(&route).auto_shrink(false).show(ui, |ui| {
            Frame::new().inner_margin(margin).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_opacity(shown);
                match &route {
                    Route::Liked => liked_view(ui, &mut cx, &app.saved.liked, &mut local_filter, app.local_sort),
                    Route::Recent => recent_view(ui, &mut cx, &app.saved.recent, &mut local_filter),
                    Route::Settings => settings(ui, app, cx.out),
                    Route::Library => {}
                    Route::Search(query) => page(ui, &mut cx, app.pages.get(&route), &app.saved.pinned, Some(query)),
                    Route::Home => home_view(app, ui, &mut cx, stage, waves),
                    Route::Browse(_) | Route::Section(..) => page(ui, &mut cx, app.pages.get(&route), &app.saved.pinned, None),
                }
            });
        })
    };
    app.local_filter = local_filter;

    let past_hero = scrolled.state.offset.y > HERO_ART - 36.0;
    let stuck = animated_bool(ui.ctx(), Id::new("sticky"), headline.is_some() && past_hero, 0.16);
    let Some((title, playable)) = headline.filter(|_| stuck > 0.0) else {
        return;
    };
    let overlap = ui.visuals().clip_rect_margin;
    let strip = Rect::from_min_size(
        pos2(area.left(), area.top() + TOPBAR_HEIGHT - overlap),
        vec2(area.width(), STICKY_HEIGHT + overlap),
    );
    let mut pane = ui.new_child(UiBuilder::new().id_salt("sticky").max_rect(strip));
    pane.set_clip_rect(strip);
    pane.set_opacity(stuck);
    pane.painter().rect_filled(strip, 0.0, theme::base());
    wash(pane.painter(), haze, glow, theme::base());
    if sticky(&pane, strip, &title, playable) {
        let songs = match (&route, app.pages.get(&route)) {
            (Route::Liked, _) => app.saved.liked.clone(),
            (Route::Recent, _) => app.saved.recent.clone(),
            (_, Some(Load::Ready(page))) => page.songs(),
            _ => Vec::new(),
        };
        out.push(Action::Play(songs, 0));
    }
}

struct FeaturedLayout {
    compact: bool,
    height: f32,
    art: f32,
    left: f32,
    text_width: f32,
    controls_right: f32,
}

struct FeaturedAreas {
    cover: Rect,
    text: Rect,
    controls: Rect,
}

impl FeaturedLayout {
    fn areas(&self, slot: Rect) -> FeaturedAreas {
        let cover = Rect::from_min_size(slot.min + vec2(20.0, 18.0), Vec2::splat(self.art));
        let text = Rect::from_min_max(
            pos2(slot.left() + self.left, cover.top() + 12.0),
            pos2(slot.left() + self.left + self.text_width, cover.top() + 72.0),
        );
        let controls = Rect::from_min_max(
            pos2(slot.left() + self.left + 2.0, slot.bottom() - 49.0),
            pos2(slot.left() + self.controls_right, slot.bottom() - 11.0),
        );
        FeaturedAreas { cover, text, controls }
    }
}

fn featured_layout(width: f32) -> FeaturedLayout {
    let compact = width < 640.0;
    let height = if compact { 148.0 } else { 182.0 };
    let art = height - 36.0;
    let left = 20.0 + art + 22.0;
    let right = (width - 20.0).max(left + 80.0);
    FeaturedLayout {
        compact,
        height,
        art,
        left,
        text_width: right - left,
        controls_right: left + 121.0 + 19.0,
    }
}

fn home_featured(app: &App, ui: &mut Ui, cx: &mut Cx, stage: Color32, _waves: Waves) {
    let width = ui.available_width();
    let layout = featured_layout(width);
    let (slot, _) = ui.allocate_exact_size(vec2(width, layout.height), Sense::hover());
    let fill = theme::raised().lerp_to_gamma(stage, 0.24);
    ui.painter().rect_filled(slot, expressive::RADIUS_XL, fill);
    let areas = layout.areas(slot);
    let art = areas.cover;
    let left = areas.text.left();
    let text_width = areas.text.width();
    let Some(item) = app.now_playing() else {
        ui.painter()
            .add(Glyph::Cookie12.shape(art, theme::secondary_container(), Stroke::NONE));
        ui.painter().text(
            art.center(),
            Align2::CENTER_CENTER,
            icon::MUSIC_NOTES,
            solid(38.0),
            theme::on_secondary_container(),
        );
        label(
            ui,
            pos2(left, art.top() + 38.0),
            Align2::LEFT_CENTER,
            "Nothing playing",
            bold(if layout.compact { 19.0 } else { 23.0 }),
            theme::text(),
            text_width,
        );
        label(
            ui,
            pos2(left, art.top() + 64.0),
            Align2::LEFT_CENTER,
            "Pick a song from your library to get started.",
            sans(13.0),
            theme::muted(),
            text_width,
        );
        let at = pos2(areas.controls.right() - 8.0, areas.controls.center().y);
        if text_button(ui, at, Id::new("home-featured-liked"), "Liked songs").clicked() {
            cx.out.push(Action::Go(Route::Liked));
        }
        if text_button(ui, at - vec2(110.0, 0.0), Id::new("home-featured-recent"), "Recent").clicked() {
            cx.out.push(Action::Go(Route::Recent));
        }
        return;
    };
    morph_cover(
        ui,
        cx.art,
        cx.covers.of(item),
        art,
        cx.cover_shape,
        Id::new(("home-featured", item.video_id.as_str())),
    );
    label(
        ui,
        pos2(left, art.top() + 30.0),
        Align2::LEFT_CENTER,
        &item.title,
        bold(if layout.compact { 19.0 } else { 24.0 }),
        theme::text(),
        text_width,
    );
    byline(
        ui,
        cx.out,
        item,
        Id::new("home-featured-artist"),
        pos2(left, art.top() + 58.0),
        medium(14.0),
        text_width,
    );
    let controls = areas.controls.center().y;
    let last_control = areas.controls.right() - 19.0;
    let (font, symbol) = if cx.paused {
        (solid(17.0), icon::PLAY)
    } else {
        (solid(17.0), icon::PAUSE)
    };
    if icon_button(
        ui,
        Rect::from_center_size(pos2(left + 21.0, controls), Vec2::splat(38.0)),
        Id::new("home-featured-toggle"),
        symbol,
        font,
        theme::text(),
        if cx.paused { "Play" } else { "Pause" },
    )
    .clicked()
    {
        cx.out.push(Action::Toggle);
    }
    let lyric_tone = if app.saved.lyrics_open { theme::accent() } else { theme::muted() };
    if icon_button(
        ui,
        Rect::from_center_size(pos2(last_control - 50.0, controls), Vec2::splat(38.0)),
        Id::new("home-featured-lyrics"),
        icon::SUBTITLES,
        glyph(18.0),
        lyric_tone,
        "Lyrics",
    )
    .clicked()
    {
        cx.out.push(Action::ShowLyrics(!app.saved.lyrics_open));
    }
    if icon_button(
        ui,
        Rect::from_center_size(pos2(last_control, controls), Vec2::splat(38.0)),
        Id::new("home-featured-expand"),
        icon::ARROWS_OUT_SIMPLE,
        glyph(18.0),
        theme::muted(),
        "Full screen player",
    )
    .clicked()
    {
        cx.out.push(Action::Expand(true));
    }
}

fn home_shelf(ui: &mut Ui, cx: &mut Cx, title: &str, items: &[Item], layout: Layout, limit: usize, all: Option<Route>) {
    if items.is_empty() {
        return;
    }
    let width = ui.available_width();
    let (row, _) = ui.allocate_exact_size(vec2(width, 34.0), Sense::hover());
    label(
        ui,
        row.left_center(),
        Align2::LEFT_CENTER,
        title,
        bold(expressive::typography::HEADLINE_MEDIUM),
        theme::text(),
        (width - 120.0).max(80.0),
    );
    if let Some(route) = all
        && text_button(ui, row.right_center(), Id::new(("home-shelf", title)), "See all").clicked()
    {
        cx.out.push(Action::Go(route));
    }
    ui.add_space(6.0);
    let shown = items.len().min(limit);
    match layout {
        Layout::Cards => {
            let (count, card_width) = columns(width, CARD_MIN, CARD_GAP);
            let count = count.max(1).min(shown);
            let cell = vec2(card_width, card_width + CARD_TEXT);
            grid(ui, shown, count, cell, vec2(CARD_GAP, 14.0), |ui, index, rect| {
                card(ui, cx, items, index, rect, Id::new(("home-shelf", title, index)))
            });
        }
        Layout::Compact => {
            let (count, cell_width) = columns(width, COMPACT_MIN, 12.0);
            let count = count.max(1).min(shown);
            grid(ui, shown, count, vec2(cell_width, 64.0), vec2(12.0, 2.0), |ui, index, rect| {
                compact(ui, cx, items, index, rect, Id::new(("home-compact", title, index)))
            });
        }
        Layout::Tracks | Layout::Top => {
            for index in 0..shown {
                track_row(ui, cx, items, index, None, None);
            }
        }
    }
    ui.add_space(10.0);
}

fn home_downloads(ui: &mut Ui) {
    let width = ui.available_width();
    let (slot, _) = ui.allocate_exact_size(vec2(width, 104.0), Sense::hover());
    ui.painter()
        .rect_filled(slot, expressive::RADIUS_XL, theme::raised().lerp_to_gamma(theme::panel(), 0.45));
    let badge = Rect::from_center_size(pos2(slot.left() + 54.0, slot.center().y), Vec2::splat(58.0));
    ui.painter()
        .add(Glyph::Puffy.shape(badge, theme::secondary_container(), Stroke::NONE));
    ui.painter().text(
        badge.center(),
        Align2::CENTER_CENTER,
        icon::DOWNLOAD_SIMPLE,
        solid(26.0),
        theme::on_secondary_container(),
    );
    label(
        ui,
        pos2(slot.left() + 96.0, slot.top() + 34.0),
        Align2::LEFT_CENTER,
        "Downloads",
        bold(expressive::typography::TITLE_LARGE),
        theme::text(),
        (width - 120.0).max(80.0),
    );
    label(
        ui,
        pos2(slot.left() + 96.0, slot.top() + 60.0),
        Align2::LEFT_CENTER,
        "Offline playback is not available yet.",
        sans(13.0),
        theme::muted(),
        (width - 120.0).max(80.0),
    );
    label(
        ui,
        pos2(slot.left() + 96.0, slot.top() + 80.0),
        Align2::LEFT_CENTER,
        "This space is ready for songs you own.",
        sans(12.5),
        theme::description_on(theme::base()),
        (width - 120.0).max(80.0),
    );
}

fn home_view(app: &App, ui: &mut Ui, cx: &mut Cx, stage: Color32, waves: Waves) {
    ui.add_space(4.0);
    home_featured(app, ui, cx, stage, waves);
    ui.add_space(18.0);
    let recent = recent_items(&app.saved.recent, "");
    home_shelf(ui, cx, "Recently played", &recent, Layout::Cards, 8, Some(Route::Recent));
    ui.add_space(4.0);
    home_downloads(ui);
    ui.add_space(18.0);
    let liked = liked_items(&app.saved.liked, "", app.local_sort);
    home_shelf(ui, cx, "Favourite songs", &liked, Layout::Cards, 8, Some(Route::Liked));
    if !app.saved.pinned.is_empty() {
        home_shelf(ui, cx, "Your playlists", &app.saved.pinned, Layout::Cards, 8, None);
    }
    match app.pages.get(&Route::Home) {
        Some(Load::Ready(page)) => {
            for (index, section) in page.sections.iter().enumerate() {
                if section.items.is_empty() {
                    continue;
                }
                ui.add_space(18.0);
                if section_view(ui, cx, section, ui.id().with(("home-remote", index)), false, true, false) {
                    cx.out.push(Action::ShowAll(index));
                }
            }
            if page.partial {
                ui.add_space(26.0);
                skeleton(ui);
            }
        }
        Some(Load::Failed(error)) => {
            ui.add_space(18.0);
            let rect = message(ui, icon::WARNING_CIRCLE, "Recommendations did not load", error);
            ui.add_space(12.0);
            let (row, _) = ui.allocate_exact_size(vec2(rect.width(), 42.0), Sense::hover());
            if pill(
                ui,
                pos2(row.center().x - 70.0, row.top()),
                ui.id().with("home-retry"),
                icon::ARROW_CLOCKWISE,
                "Try again",
                false,
            )
            .clicked()
            {
                cx.out.push(Action::Reload);
            }
        }
        _ => {
            ui.add_space(26.0);
            skeleton(ui);
        }
    }
    ui.add_space(24.0);
}

fn lyrics_panel(app: &App, ui: &mut Ui, out: &mut Vec<Action>, stage: Color32) {
    let area = ui.max_rect();
    let glow = theme::panel().lerp_to_gamma(stage, 0.5);
    wash(
        ui.painter(),
        Rect::from_min_size(area.min, vec2(area.width(), AMBIENT_HEIGHT.min(area.height()))),
        glow,
        theme::panel(),
    );
    ui.painter()
        .vline(area.left() + 0.5, area.y_range(), Stroke::new(1.0_f32, veil(0.06)));
    let close = Rect::from_center_size(pos2(area.right() - 32.0, area.top() + 26.0), Vec2::splat(30.0));
    if icon_button(
        ui,
        close,
        Id::new("lyrics-close"),
        icon::X,
        glyph(14.0),
        theme::muted(),
        "Close lyrics",
    )
    .clicked()
    {
        out.push(Action::ShowLyrics(false));
    }
    Frame::new()
        .inner_margin(Margin {
            left: 20,
            right: 20,
            top: 44,
            bottom: 20,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            eyebrow(ui, "Lyrics", 0.0);
            egui::ScrollArea::vertical()
                .id_salt("home-lyrics")
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    lyrics_view(app, ui, out, stage);
                });
        });
}

fn card_surface() -> Color32 {
    theme::base().lerp_to_gamma(theme::raised(), 0.45)
}

fn section(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) -> Rect {
    let full = ui.available_width();
    let width = full.min(SETTINGS_WIDTH);
    eyebrow(ui, title, (full - width) / 2.0 + 4.0);
    let top = ui.cursor().top();
    let left = ui.cursor().left() + (full - width) / 2.0;
    let background = ui.painter().add(Shape::Noop);
    let height_hint = ui.clip_rect().height().max(2.0 * CARD_PAD + 1.0);
    let region = Rect::from_min_size(pos2(left, top), vec2(width, height_hint));
    let mut inner = ui.new_child(UiBuilder::new().id_salt(title).max_rect(region.shrink(CARD_PAD)));
    inner.set_clip_rect(ui.clip_rect());
    body(&mut inner);
    let height = inner.min_rect().height() + 2.0 * CARD_PAD;
    let card = Rect::from_min_size(pos2(left, top), vec2(width, height));
    let _ = ui.allocate_exact_size(vec2(full, height), Sense::hover());
    ui.painter().set(background, Shape::rect_filled(card, CARD_RADIUS, card_surface()));
    ui.add_space(SECTION_GAP);
    card
}

fn keycaps(ui: &Ui, right_center: Pos2, parts: &[String], tint: Color32) -> f32 {
    let mut right = right_center.x;
    for part in parts.iter().rev() {
        let galley = ui.painter().layout_no_wrap(part.clone(), bold(12.0), tint);
        let size = vec2((galley.size().x + 18.0).max(30.0), 28.0);
        let cap = Rect::from_min_size(pos2(right - size.x, right_center.y - size.y / 2.0), size);
        let (fill, edge) = if tint == theme::accent() {
            (theme::accent().gamma_multiply(0.14), theme::accent().gamma_multiply(0.6))
        } else {
            (veil(0.09), veil(0.13))
        };
        ui.painter().rect(cap, 7.0, fill, Stroke::new(1.0_f32, edge), StrokeKind::Inside);
        ui.painter().galley(cap.center() - galley.size() / 2.0, galley, tint);
        right = cap.left() - 6.0;
    }
    right + 6.0
}

fn hotkey_text_width(width: f32) -> f32 {
    (width - 190.0).max(80.0)
}

fn hotkey_row_galleys(ui: &Ui, name: &str, note: &str, width: f32, state: RowState) -> (Arc<Galley>, Option<Arc<Galley>>) {
    setting_galleys(ui, name, Some(note), hotkey_text_width(width), state)
}

#[cfg(test)]
fn hotkey_row_height(ui: &Ui, scale: f32) -> f32 {
    let (title, note) = hotkey_row_galleys(ui, "X", "X", ui.available_width(), RowState::Active);
    settings_line_height(scale, title.size().y, note.expect("note galley").size().y, true)
}

fn hotkey_row(ui: &mut Ui, app: &App, command: Command, state: RowState, out: &mut Vec<Action>) {
    let portal = hotkeys::through_portal();
    let interactive = state.interactive();
    let sense = if interactive && !portal { Sense::click() } else { Sense::hover() };
    let recording = app.recording == Some(command);
    let taken = app.hotkey_taken.contains(&command);
    let scale = setting_scale(app);
    let note = match (recording, taken) {
        (true, _) => "Hold Ctrl, Alt or Shift with a key. Esc cancels, Backspace clears.",
        (false, true) => "In use by another app",
        (false, false) => "",
    };
    let measured = if note.is_empty() { "X" } else { note };
    let (title_galley, note_galley) = hotkey_row_galleys(ui, command.name(), measured, ui.available_width(), state);
    let row_h = settings_line_height(
        scale,
        title_galley.size().y,
        note_galley.as_ref().expect("note galley").size().y,
        true,
    );
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), sense);
    let hover = if interactive && !portal { hover_of(ui, &response) } else { 0.0 };
    let lit = animated_bool(ui.ctx(), response.id.with("recording"), recording, HOVER_TIME);
    ui.painter().rect_filled(rect, ROW_RADIUS, veil(0.06 * hover.max(lit)));
    let symbol = match command {
        Command::PlayPause => icon::PLAY_PAUSE,
        Command::Next => icon::SKIP_FORWARD,
        Command::Previous => icon::SKIP_BACK,
        Command::VolumeUp => icon::SPEAKER_HIGH,
        Command::VolumeDown => icon::SPEAKER_LOW,
        Command::Overlay => icon::PICTURE_IN_PICTURE,
    };
    let blocked = state.blocked();
    let surface = card_surface();
    let control_tone = |tone: Color32| if blocked { theme::dimmed_on(surface) } else { tone };
    let edge = pos2(rect.right() - 14.0, rect.center().y);
    let _caps_left = match (recording, app.saved.hotkey_combos[command as usize]) {
        _ if portal => match hotkeys::portal_trigger(command) {
            Some(trigger) => keycaps(
                ui,
                edge,
                &trigger.split('+').map(str::to_owned).collect::<Vec<_>>(),
                control_tone(theme::text()),
            ),
            None => label(
                ui,
                edge,
                Align2::RIGHT_CENTER,
                "Set in system settings",
                sans(12.5),
                control_tone(theme::description_on(card_surface())),
                160.0,
            )
            .left(),
        },
        (true, _) => keycaps(ui, edge, &["Press keys\u{2026}".to_owned()], control_tone(theme::accent())),
        (false, Some(combo)) => keycaps(ui, edge, &combo.parts(), control_tone(theme::text())),
        (false, None) => label(
            ui,
            edge,
            Align2::RIGHT_CENTER,
            "Not set",
            sans(12.5),
            control_tone(theme::description_on(card_surface())),
            120.0,
        )
        .left(),
    };
    let shown = animated_bool(ui.ctx(), response.id.with("note"), !note.is_empty(), HOVER_TIME);
    let reason = state.reason();
    let note_tone = if taken && !recording && !blocked {
        theme::accent()
    } else {
        theme::description_on(surface)
    };
    let visible_note = if reason.is_some() || (!note.is_empty() && shown > 0.0) {
        note_galley
    } else {
        None
    };
    let desc_tint = if reason.is_some() || note.is_empty() {
        note_tone
    } else {
        note_tone.gamma_multiply(shown)
    };
    let (_, _) = setting_text_block(
        ui,
        rect,
        SettingText {
            symbol,
            title: title_galley,
            description: visible_note,
            state,
            emphasis: hover,
            description_tint: desc_tint,
        },
    );
    if interactive {
        describe(&response, command.name());
        if response.clicked() {
            out.push(Action::Record((!recording).then_some(command)));
        }
    }
}

fn discord_section(ui: &mut Ui, app: &App, out: &mut Vec<Action>) {
    let open = animated_bool(ui.ctx(), Id::new("discord-open"), app.saved.discord, 0.16);
    section(ui, "Discord", |ui| {
        if toggle_row(
            ui,
            app,
            icon::DISCORD_LOGO,
            "Show on Discord",
            Some("Display your current song on Discord Rich Presence."),
            app.saved.discord,
            RowState::toggle(app.saved.discord),
        ) {
            out.push(Action::ShowOnDiscord(!app.saved.discord));
        }
        if open <= 0.0 {
            return;
        }
        let extra = STATUS_ROW + 4.0 * SETTING_ROW;
        let (slot, _) = ui.allocate_exact_size(vec2(ui.available_width(), extra * open), Sense::hover());
        let mut inner = ui.new_child(UiBuilder::new().max_rect(slot));
        inner.set_clip_rect(slot.intersect(ui.clip_rect()));
        inner.multiply_opacity(open);
        let size = vec2(inner.available_width(), SETTING_ROW);
        let status = match app.discord_linked {
            Some(true) if app.playing() => "Connected to Discord",
            Some(true) => "Shows while a song is playing",
            Some(false) => "Discord is not running",
            None => "",
        };
        let (line, response) = inner.allocate_exact_size(vec2(size.x, STATUS_ROW), Sense::hover());
        let at = pos2(line.left() + 46.0, line.center().y);
        label(&inner, at, Align2::LEFT_CENTER, status, sans(12.0), theme::muted(), size.x - 58.0);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, status));
        for (headline, text) in [
            (Headline::App, "Listening to Nimbo"),
            (Headline::Artist, "Listening to the artist"),
            (Headline::Song, "Listening to the song"),
        ] {
            let chosen = app.saved.discord_headline == headline;
            let symbol = if chosen { icon::CHECK } else { "" };
            let row = wide_row(
                &mut inner,
                size,
                symbol,
                glyph(15.0),
                setting_icon_color(card_surface(), RowState::Active, 0.0),
                text,
                None,
            );
            row.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, chosen, text));
            if row.clicked() {
                out.push(Action::DiscordHeadline(headline));
            }
        }
        let (row, _) = inner.allocate_exact_size(size, Sense::hover());
        if app.saved.discord_headline == Headline::Custom {
            let at = pos2(row.left() + 22.0, row.center().y);
            inner.painter().text(
                at,
                Align2::CENTER_CENTER,
                icon::CHECK,
                glyph(15.0),
                setting_icon_color(card_surface(), RowState::Active, 0.0),
            );
        }
        let field = Rect::from_min_max(
            pos2(row.left() + 38.0, row.top() + 5.0),
            pos2(row.right() - 8.0, row.bottom() - 5.0),
        );
        inner.painter().rect_filled(field, 7.0, veil(0.07));
        let mut name = app.saved.discord_name.clone();
        let edit = egui::TextEdit::singleline(&mut name)
            .id(Id::new("discord-name"))
            .frame(false)
            .margin(Margin::ZERO)
            .font(setting_title_font())
            .text_color(theme::text())
            .vertical_align(Align::Center)
            .hint_text(RichText::new("Your own text").color(theme::description_on(card_surface())));
        let typed = inner.put(field.shrink2(vec2(10.0, 0.0)), edit);
        typed.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, "Your own text"));
        if typed.changed() || typed.gained_focus() {
            out.push(Action::DiscordName(name));
        }
    });
}

fn notice_galley(ui: &Ui, reason: &str, width: f32) -> Arc<Galley> {
    fit(
        ui,
        reason,
        setting_title_font(),
        theme::description_on(card_surface()),
        width.max(1.0),
        SETTING_DESC_ROWS,
    )
}

fn notice_section(ui: &mut Ui, app: &App, title: &str, symbol: &str, reason: &str) {
    let scale = setting_scale(app);
    let text_width = ui.available_width().min(SETTINGS_WIDTH) - 2.0 * CARD_PAD - 58.0;
    let surface = card_surface();
    let tint = theme::description_on(surface);
    let icon_tone = setting_icon_color(surface, RowState::unavailable(), 0.0);
    let galley = notice_galley(ui, reason, text_width);
    let row_height = settings_line_height(scale, galley.size().y, 0.0, false);
    section(ui, title, |ui| {
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), row_height), Sense::hover());
        let at = pos2(row.left() + SETTING_ICON_X, row.center().y);
        ui.painter().text(at, Align2::CENTER_CENTER, symbol, setting_icon_font(), icon_tone);
        let at = pos2(row.left() + SETTING_TEXT_X, row.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley, tint);
    });
}

fn hotkey_section(ui: &mut Ui, app: &App, out: &mut Vec<Action>) {
    if let Some(reason) = hotkeys::unavailable() {
        notice_section(ui, app, "Global hotkeys", icon::KEYBOARD, reason);
        return;
    }
    let card = section(ui, "Global hotkeys", |ui| {
        if toggle_row(
            ui,
            app,
            icon::KEYBOARD,
            "Enable global hotkeys",
            Some("Control playback with keyboard shortcuts even when Nimbo is not focused."),
            app.saved.hotkeys,
            RowState::toggle(app.saved.hotkeys),
        ) {
            out.push(Action::GlobalHotkeys(!app.saved.hotkeys));
        }
        for command in hotkeys::listed() {
            hotkey_row(
                ui,
                app,
                command,
                RowState::value(Prerequisite::GlobalHotkeys, app.saved.hotkeys),
                out,
            );
        }
    });
    let reset_at = pos2(card.right() - 10.0, card.top() - 15.0);
    if !hotkeys::through_portal()
        && app.saved.hotkey_combos != hotkeys::standard_combos()
        && text_button(ui, reset_at, Id::new("hotkeys-reset"), "Reset to defaults").clicked()
    {
        out.push(Action::ResetHotkeys);
    }
    let text = if hotkeys::through_portal() {
        "The keys are chosen in your desktop's system settings, under Shortcuts. Hotkeys keep working while Nimbo is minimized."
    } else {
        "Hotkeys keep working while Nimbo is minimized. Each one needs Ctrl, Alt or Shift."
    };
    let at = pos2(card.left() + 4.0, card.bottom() + SECTION_GAP / 2.0);
    label_wrap(
        ui,
        at,
        Align2::LEFT_CENTER,
        text,
        sans(12.0),
        theme::description_on(theme::base()),
        card.width(),
    );
}

fn window_section(ui: &mut Ui, app: &App, out: &mut Vec<Action>) {
    section(ui, "Window", |ui| {
        if toggle_row(
            ui,
            app,
            icon::APP_WINDOW,
            "Minimize to tray on close",
            Some("Keep Nimbo running in the system tray when you close the window."),
            app.saved.hide_on_close,
            RowState::toggle(app.saved.hide_on_close),
        ) {
            out.push(Action::HideOnClose(!app.saved.hide_on_close));
        }
    });
}

#[cfg(test)]
fn slider_row_height(ui: &Ui, scale: f32, width: f32, text: &str, description: Option<&str>) -> f32 {
    setting_row_measure(
        ui,
        scale,
        width,
        text,
        description,
        &SettingControl::Slider {
            value: 1.0,
            state: RowState::Active,
        },
    )
}

fn slider_row(ui: &mut Ui, app: &App, symbol: &str, text: &str, value: f32, state: RowState, description: Option<&str>) -> Option<f32> {
    let scale = setting_scale(app);
    let row = setting_row(ui, scale, symbol, text, description, SettingControl::Slider { value, state });
    row.slider
}

fn overlay_unavailable() -> Option<&'static str> {
    (hotkeys::wayland_session() && !hotkeys::layer_overlay())
        .then_some("This desktop does not let apps stay on top of other windows on Wayland, so the overlay is not available here")
}

fn overlay_section(ui: &mut Ui, app: &App, out: &mut Vec<Action>) {
    if let Some(reason) = overlay_unavailable() {
        notice_section(ui, app, "Overlay", icon::PICTURE_IN_PICTURE, reason);
        return;
    }
    let card = section(ui, "Overlay", |ui| {
        if toggle_row(
            ui,
            app,
            icon::PICTURE_IN_PICTURE,
            "Enable overlay",
            Some("Show a small floating player on top of other windows."),
            app.saved.overlay,
            RowState::toggle(app.saved.overlay),
        ) {
            out.push(Action::OverlayEnabled(!app.saved.overlay));
        }
        if let Some(opacity) = slider_row(
            ui,
            app,
            icon::CIRCLE_HALF,
            "Opacity",
            usable_opacity(app.saved.overlay_opacity),
            RowState::value(Prerequisite::Overlay, app.saved.overlay),
            Some("Adjust the transparency of the floating player."),
        ) {
            out.push(Action::OverlayOpacity(opacity));
        }
        if toggle_row(
            ui,
            app,
            icon::PLAY_CIRCLE,
            "Show playback controls",
            Some("Display play, previous, and next buttons on the overlay."),
            app.saved.overlay_controls,
            RowState::dependent(Prerequisite::Overlay, app.saved.overlay, app.saved.overlay_controls),
        ) {
            out.push(Action::OverlayControls(!app.saved.overlay_controls));
        }
        if toggle_row(
            ui,
            app,
            icon::LIST_BULLETS,
            "Show next up",
            Some("Show the next song in the queue on the overlay."),
            app.saved.overlay_next_up,
            RowState::dependent(Prerequisite::Overlay, app.saved.overlay, app.saved.overlay_next_up),
        ) {
            out.push(Action::OverlayNextUp(!app.saved.overlay_next_up));
        }
        if toggle_row(
            ui,
            app,
            icon::PICTURE_IN_PICTURE,
            "Cover in floating player",
            Some("Mostra a capa no player flutuante."),
            app.saved.overlay_cover,
            RowState::dependent(Prerequisite::Overlay, app.saved.overlay, app.saved.overlay_cover),
        ) {
            out.push(Action::OverlayCover(!app.saved.overlay_cover));
        }
    });
    let reset_at = pos2(card.right() - 10.0, card.top() - 15.0);
    if app.saved.overlay_position.is_some() && text_button(ui, reset_at, Id::new("overlay-reset"), "Reset position").clicked() {
        out.push(Action::OverlayResetPosition);
    }
    let text = "Opens with the Show / hide overlay hotkey, which needs global hotkeys on. Drag it to move it.";
    let at = pos2(card.left() + 4.0, card.bottom() + SECTION_GAP / 2.0);
    label_wrap(
        ui,
        at,
        Align2::LEFT_CENTER,
        text,
        sans(12.0),
        theme::description_on(theme::base()),
        card.width(),
    );
}

fn appearance_section(ui: &mut Ui, app: &App, out: &mut Vec<Action>) {
    section(ui, "Appearance", |ui| {
        let row = setting_row(
            ui,
            setting_scale(app),
            icon::PENTAGON,
            "Cover shape",
            Some("Escolhe o formato da capa do álbum."),
            SettingControl::Value {
                text: expressive::cover_name(app.saved.cover_shape),
                state: RowState::Active,
            },
        );
        let preview = Rect::from_center_size(pos2(row.rect.right() - 158.0, row.rect.center().y), Vec2::splat(26.0));
        ui.painter()
            .add(expressive::cover_shape(app.saved.cover_shape).shape(preview, theme::primary_container(), Stroke::NONE));
        if row.response.clicked() {
            out.push(Action::CycleCoverShape);
        }
        let row = setting_row(
            ui,
            setting_scale(app),
            icon::EQUALIZER,
            "Visualizer position",
            Some("Define onde o visualizador aparece: em cima ou embaixo da fila."),
            SettingControl::Value {
                text: spectrum_position_name(app.saved.spectrum_position),
                state: RowState::Active,
            },
        );
        if row.response.clicked() {
            out.push(Action::SpectrumPosition(app.saved.spectrum_position.next()));
        }
        if toggle_row(
            ui,
            app,
            icon::PALETTE,
            "Dynamic Material You",
            Some("Adapta as cores do app ao seu sistema e à capa da música."),
            app.saved.dynamic_colors,
            RowState::toggle(app.saved.dynamic_colors),
        ) {
            out.push(Action::DynamicColors(!app.saved.dynamic_colors));
        }
        if toggle_row(
            ui,
            app,
            icon::WAVEFORM,
            "Spectrum visualizer",
            Some("Mostra barras animadas que reagem à música."),
            app.saved.spectrum_visible,
            RowState::toggle(app.saved.spectrum_visible),
        ) {
            out.push(Action::SpectrumVisible(!app.saved.spectrum_visible));
        }
        if toggle_row(
            ui,
            app,
            icon::VINYL_RECORD,
            "Vinyl record",
            Some("Mostra um disco de vinil atrás da capa no player."),
            app.saved.vinyl_visible,
            RowState::toggle(app.saved.vinyl_visible),
        ) {
            out.push(Action::VinylVisible(!app.saved.vinyl_visible));
        }
        if toggle_row(
            ui,
            app,
            icon::ARROWS_CLOCKWISE,
            "Vinyl rotation",
            Some("Gira o disco enquanto a música toca."),
            app.saved.vinyl_rotation,
            RowState::dependent(Prerequisite::VinylRecord, app.saved.vinyl_visible, app.saved.vinyl_rotation),
        ) {
            out.push(Action::VinylRotation(!app.saved.vinyl_rotation));
        }
        if toggle_row(
            ui,
            app,
            icon::IMAGE_SQUARE,
            "Album artwork",
            Some("Mostra a capa do álbum no player e na fila."),
            app.saved.album_artwork,
            RowState::toggle(app.saved.album_artwork),
        ) {
            out.push(Action::AlbumArtwork(!app.saved.album_artwork));
        }
        if toggle_row(
            ui,
            app,
            icon::SUBTITLES,
            "Minilyrics",
            Some("Mostra a linha atual da letra no player."),
            app.saved.mini_lyrics,
            RowState::toggle(app.saved.mini_lyrics),
        ) {
            out.push(Action::MiniLyrics(!app.saved.mini_lyrics));
        }
        let row = setting_row(
            ui,
            setting_scale(app),
            icon::TEXT_AA,
            "Minilyrics position",
            Some("Escolhe onde a miniletra aparece: no palco ou na fila."),
            SettingControl::Value {
                text: mini_lyrics_position_name(app.saved.mini_lyrics_position),
                state: RowState::value(Prerequisite::MiniLyrics, app.saved.mini_lyrics),
            },
        );
        if row.response.clicked() {
            out.push(Action::MiniLyricsPosition(app.saved.mini_lyrics_position.next()));
        }
        let label_txt = crate::scale::label(app.saved.ui_scale.unwrap_or(1.0));
        let row = setting_row(
            ui,
            setting_scale(app),
            icon::SCALES,
            "UI Scale",
            Some("Additional zoom on top of system scaling."),
            SettingControl::Value {
                text: &label_txt,
                state: RowState::Active,
            },
        );
        let system_reduced = motion::reduced();
        if toggle_row(
            ui,
            app,
            icon::LIGHTNING,
            "Fast mode",
            Some(if system_reduced {
                "System reduced-motion is on, so animations are already off."
            } else {
                "Turns off all animations for older hardware."
            }),
            app.saved.fast_mode,
            if system_reduced {
                RowState::unavailable()
            } else {
                RowState::toggle(app.saved.fast_mode)
            },
        ) {
            out.push(Action::FastMode(!app.saved.fast_mode));
        }
        if row.response.clicked() {
            let fit = app.relative_fit();
            let options: Vec<f32> = crate::scale::RELATIVE.into_iter().filter(|s| *s <= fit + 0.01).collect();
            let current = app.saved.ui_scale.unwrap_or(1.0);
            let at = options.iter().position(|s| (*s - current).abs() < 0.01).unwrap_or(0);
            let next = options.get((at + 1) % options.len().max(1)).copied().unwrap_or(1.0);
            out.push(Action::UiScale(Some(next)));
        }
    });
}

fn spectrum_position_name(position: SpectrumPosition) -> &'static str {
    match position {
        SpectrumPosition::Top => "Top",
        SpectrumPosition::Bottom => "Bottom",
    }
}

fn mini_lyrics_position_name(position: crate::app::MiniLyricsPosition) -> &'static str {
    match position {
        crate::app::MiniLyricsPosition::Stage => "Stage",
        crate::app::MiniLyricsPosition::Queue => "Queue",
    }
}

// ui scale uses crate::scale::label via app.saved.ui_scale (Option<f32>)

fn library_page(app: &mut App, ui: &mut Ui, out: &mut Vec<Action>) {
    let catalog = app.catalog();
    let filter = app.library_filter.clone();
    let active_tag = app.library_tag.clone();
    let mut playlists: Vec<&Item> = Vec::new();
    let mut albums: Vec<&Item> = Vec::new();
    let mut artists: Vec<&Item> = Vec::new();
    for item in catalog.iter() {
        if !app.saved.sidebar.matches_item(item, &filter, None, active_tag.as_deref()) {
            continue;
        }
        match ItemKind::of(item) {
            ItemKind::Playlist => playlists.push(item),
            ItemKind::Album => albums.push(item),
            ItemKind::Artist => artists.push(item),
        }
    }
    app.saved.sidebar.sort_items(&mut playlists);
    app.saved.sidebar.sort_items(&mut albums);
    app.saved.sidebar.sort_items(&mut artists);
    let total_playlists = catalog.iter().filter(|item| ItemKind::of(item) == ItemKind::Playlist).count();
    let total_albums = catalog.iter().filter(|item| ItemKind::of(item) == ItemKind::Album).count();
    let total_artists = catalog.iter().filter(|item| ItemKind::of(item) == ItemKind::Artist).count();

    ui.add_space(6.0);
    let stats = format!(
        "{total_playlists} playlists · {total_albums} albums · {total_artists} artists · {} liked",
        app.saved.liked.len()
    );
    let title_galley = fit(ui, "Library", display(44.0), theme::text(), 240.0, 1);
    let stats_galley = fit(ui, &stats, sans(13.5), theme::muted(), (ui.available_width() - 320.0).max(120.0), 1);
    let head_h = title_galley.size().y + HEADING_GAP + stats_galley.size().y;
    let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), head_h), Sense::hover());
    ui.painter().galley(head.left_top(), title_galley, theme::text());
    ui.painter().galley(
        pos2(head.left(), head.top() + display(44.0).size + HEADING_GAP),
        stats_galley,
        theme::muted(),
    );

    // View toggle
    let mut right = head.right();
    let toggle_rect = Rect::from_min_size(pos2(right - 72.0, head.center().y - 18.0), vec2(72.0, 36.0));
    ui.painter()
        .rect_filled(toggle_rect, 18.0, theme::translucent(theme::glass(), 0.35));
    for (view, symbol, hint, cxp) in [
        (LibraryView::Grid, icon::SQUARES_FOUR, "Grid view", toggle_rect.left() + 18.0),
        (LibraryView::List, icon::LIST_BULLETS, "List view", toggle_rect.right() - 18.0),
    ] {
        let active = app.saved.sidebar.library_view == view;
        let slot = Rect::from_center_size(pos2(cxp, toggle_rect.center().y), Vec2::splat(30.0));
        if active {
            ui.painter()
                .circle_filled(slot.center(), 14.0, theme::translucent(theme::glass(), 0.65));
        }
        let tone = if active { theme::text() } else { theme::muted() };
        if icon_button(ui, slot, Id::new(("lib-view", hint)), symbol, glyph(16.0), tone, hint).clicked() {
            out.push(Action::LibraryView(view));
        }
    }
    right = toggle_rect.left() - 10.0;

    // Sort
    let sort_label = app.saved.sidebar.library_sort.label();
    let sort_galley = fit(ui, sort_label, medium(13.0), theme::text(), 140.0, 1);
    let sort_w = sort_galley.size().x + 42.0;
    let sort_rect = Rect::from_min_size(pos2(right - sort_w, head.center().y - 18.0), vec2(sort_w, 36.0));
    let sort_btn = ui.interact(sort_rect, Id::new("lib-sort"), Sense::click());
    let sort_hover = hover_of(ui, &sort_btn);
    ui.painter()
        .rect_filled(sort_rect, 18.0, theme::translucent(theme::glass(), 0.25 + 0.2 * sort_hover));
    ui.painter().text(
        pos2(sort_rect.left() + 18.0, sort_rect.center().y),
        Align2::CENTER_CENTER,
        icon::ARROWS_DOWN_UP,
        glyph(14.0),
        theme::muted().lerp_to_gamma(theme::text(), sort_hover),
    );
    ui.painter().galley(
        pos2(sort_rect.left() + 30.0, sort_rect.center().y - sort_galley.size().y / 2.0),
        sort_galley,
        theme::text(),
    );
    describe(&sort_btn, "Sort library");
    egui::Popup::menu(&sort_btn).gap(4.0).align(egui::RectAlign::BOTTOM_END).show(|ui| {
        ui.set_width(MENU_WIDTH);
        for option in LibrarySort::EVERY {
            let active = app.saved.sidebar.library_sort == option;
            if menu_row(
                ui,
                if active { icon::CHECK } else { "" },
                glyph(15.0),
                theme::primary(),
                option.label(),
            )
            .clicked()
            {
                out.push(Action::LibrarySort(option));
                ui.close();
            }
        }
    });
    right = sort_rect.left() - 10.0;

    // New folder
    let nf_g = fit(ui, "New folder", medium(13.0), theme::text(), 110.0, 1);
    let nf_w = nf_g.size().x + 42.0;
    let nf_rect = Rect::from_min_size(pos2(right - nf_w, head.center().y - 18.0), vec2(nf_w, 36.0));
    let nf_btn = ui.interact(nf_rect, Id::new("lib-new-folder"), Sense::click());
    let nf_h = hover_of(ui, &nf_btn);
    ui.painter()
        .rect_filled(nf_rect, 18.0, theme::translucent(theme::glass(), 0.25 + 0.2 * nf_h));
    ui.painter().text(
        pos2(nf_rect.left() + 18.0, nf_rect.center().y),
        Align2::CENTER_CENTER,
        icon::FOLDER_SIMPLE_PLUS,
        glyph(15.0),
        theme::primary(),
    );
    ui.painter().galley(
        pos2(nf_rect.left() + 30.0, nf_rect.center().y - nf_g.size().y / 2.0),
        nf_g,
        theme::text(),
    );
    describe(&nf_btn, "New folder");
    if nf_btn.clicked() {
        out.push(Action::OpenFolderEditor(None));
    }

    ui.add_space(16.0);
    // Tabs
    let (tabs_row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
    let mut tx = tabs_row.left();
    let tabs: Vec<(LibraryTab, String)> = LibraryTab::EVERY
        .into_iter()
        .map(|k| {
            let badge = match k {
                LibraryTab::All => None,
                LibraryTab::Playlists => Some(total_playlists),
                LibraryTab::Albums => Some(total_albums),
                LibraryTab::Artists => Some(total_artists),
                LibraryTab::Liked => Some(app.saved.liked.len()),
                LibraryTab::Folders => Some(app.saved.sidebar.folders.len()),
            };
            let caption = match badge {
                Some(n) if n > 0 => format!("{}  {n}", k.label()),
                _ => k.label().to_owned(),
            };
            (k, caption)
        })
        .collect();
    let galleys: Vec<_> = tabs
        .iter()
        .map(|(_, c)| fit(ui, c, medium(13.5), theme::text(), 170.0, 1))
        .collect();
    for ((kind, caption), galley) in tabs.iter().zip(galleys) {
        let kind = *kind;
        let active = app.library_tab == kind;
        let pw = galley.size().x + 26.0;
        let rect = Rect::from_min_size(pos2(tx, tabs_row.center().y - 16.0), vec2(pw, 32.0));
        let resp = ui.interact(rect, Id::new(("lib-tab", caption)), Sense::click());
        let hover = hover_of(ui, &resp);
        let fill = if active {
            theme::primary_container()
        } else {
            theme::translucent(theme::glass(), 0.18 * hover)
        };
        let ink = if active {
            theme::on_primary_container()
        } else {
            theme::muted().lerp_to_gamma(theme::text(), hover)
        };
        ui.painter().rect_filled(rect, 16.0, fill);
        centered_galley(ui, rect, galley, ink);
        describe(&resp, caption);
        if resp.clicked() {
            out.push(Action::LibraryTab(kind));
        }
        tx += pw + 6.0;
    }

    // Filter field
    ui.add_space(10.0);
    let (frow, _) = ui.allocate_exact_size(vec2(ui.available_width().min(420.0), 36.0), Sense::hover());
    ui.painter().rect_filled(frow, 18.0, theme::translucent(theme::glass(), 0.25));
    ui.painter().text(
        pos2(frow.left() + 16.0, frow.center().y),
        Align2::CENTER_CENTER,
        icon::MAGNIFYING_GLASS,
        glyph(14.0),
        theme::faint(),
    );
    let input = Rect::from_min_max(pos2(frow.left() + 32.0, frow.top()), pos2(frow.right() - 28.0, frow.bottom()));
    ui.scope_builder(
        UiBuilder::new().max_rect(input).layout(egui::Layout::left_to_right(Align::Center)),
        |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut app.library_filter)
                    .id(Id::new("library-filter"))
                    .frame(false)
                    .margin(Margin::ZERO)
                    .desired_width(input.width())
                    .font(sans(13.5))
                    .text_color(theme::text())
                    .hint_text(RichText::new("Filter library...").color(theme::description_on(theme::base()))),
            );
        },
    );
    if !app.library_filter.is_empty() {
        let clear = Rect::from_center_size(pos2(frow.right() - 14.0, frow.center().y), Vec2::splat(24.0));
        if icon_button(
            ui,
            clear,
            Id::new("library-filter-clear"),
            icon::X,
            glyph(12.0),
            theme::muted(),
            "Clear filter",
        )
        .clicked()
        {
            app.library_filter.clear();
        }
    }

    // Tag chips
    let all_tags = app.saved.sidebar.all_tags();
    if !all_tags.is_empty() && app.library_tab != LibraryTab::Liked {
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            let all_active = app.library_tag.is_none();
            let (r, resp) = ui.allocate_exact_size(vec2(60.0, 26.0), Sense::click());
            let fill = if all_active {
                theme::primary_container()
            } else {
                theme::translucent(theme::glass(), 0.2)
            };
            ui.painter().rect_filled(r, 13.0, fill);
            centered_galley(
                ui,
                r,
                fit(
                    ui,
                    "All tags",
                    medium(12.0),
                    if all_active {
                        theme::on_primary_container()
                    } else {
                        theme::muted()
                    },
                    60.0,
                    1,
                ),
                if all_active {
                    theme::on_primary_container()
                } else {
                    theme::muted()
                },
            );
            if resp.clicked() {
                out.push(Action::LibraryTag(None));
            }
            for tag in &all_tags {
                let selected = app.library_tag.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(tag));
                let text = format!("#{tag}");
                let g = fit(ui, &text, medium(12.0), theme::text(), 120.0, 1);
                let w = g.size().x + 18.0;
                let (r, resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::click());
                let fill = if selected {
                    theme::primary_container()
                } else {
                    theme::translucent(theme::glass(), 0.18 + 0.15 * hover_of(ui, &resp))
                };
                ui.painter().rect_filled(r, 13.0, fill);
                centered_galley(ui, r, g, if selected { theme::on_primary_container() } else { theme::muted() });
                if resp.clicked() {
                    out.push(Action::LibraryTag(if selected { None } else { Some(tag.clone()) }));
                }
            }
        });
    }

    ui.add_space(16.0);
    match app.library_tab {
        LibraryTab::All => {
            let sections = [
                ("Playlists", &playlists, LibraryTab::Playlists, "playlists"),
                ("Albums", &albums, LibraryTab::Albums, "albums"),
                ("Artists", &artists, LibraryTab::Artists, "artists"),
            ];
            let mut any = false;
            for (title, items, target, salt) in sections {
                if items.is_empty() {
                    continue;
                }
                any = true;
                ui.add_space(20.0);
                let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
                label(ui, hr.left_center(), Align2::LEFT_CENTER, title, bold(20.0), theme::text(), 200.0);
                label(
                    ui,
                    pos2(
                        hr.left() + fit(ui, title, bold(20.0), theme::text(), 200.0, 1).size().x + 10.0,
                        hr.center().y + 1.0,
                    ),
                    Align2::LEFT_CENTER,
                    &items.len().to_string(),
                    sans(13.0),
                    theme::description_on(theme::base()),
                    40.0,
                );
                if items.len() > 12 && text_button(ui, hr.right_center(), Id::new(("lib-more", salt)), "See all").clicked() {
                    out.push(Action::LibraryTab(target));
                }
                ui.add_space(8.0);
                let preview = &items[..items.len().min(12)];
                library_items_view(ui, app, preview, salt, out);
            }
            if !any {
                let hint = if app.saved.account.is_some() {
                    "Bookmark playlists, albums, or artists to save them here."
                } else {
                    "Sign in to sync your library, or bookmark items locally."
                };
                message(ui, icon::BOOKS, "No saved collections yet", hint);
            }
        }
        LibraryTab::Playlists => library_items_or_empty(
            ui,
            app,
            &playlists,
            "tab-playlists",
            EmptyLibrary {
                symbol: icon::PLAYLIST,
                title: "No playlists here",
                hint: "Save playlists or adjust your filters.",
            },
            out,
        ),
        LibraryTab::Albums => library_items_or_empty(
            ui,
            app,
            &albums,
            "tab-albums",
            EmptyLibrary {
                symbol: icon::VINYL_RECORD,
                title: "No albums here",
                hint: "Save albums or adjust your filters.",
            },
            out,
        ),
        LibraryTab::Artists => library_items_or_empty(
            ui,
            app,
            &artists,
            "tab-artists",
            EmptyLibrary {
                symbol: icon::MICROPHONE_STAGE,
                title: "No artists here",
                hint: "Save artists or adjust your filters.",
            },
            out,
        ),
        LibraryTab::Liked => {
            let q = filter.trim().to_ascii_lowercase();
            let songs: Vec<Item> = app
                .saved
                .liked
                .iter()
                .filter(|s| q.is_empty() || s.title.to_ascii_lowercase().contains(&q) || s.subtitle.to_ascii_lowercase().contains(&q))
                .cloned()
                .collect();
            if songs.is_empty() {
                message(
                    ui,
                    icon::HEART,
                    if app.saved.liked.is_empty() {
                        "No liked songs yet"
                    } else {
                        "No matching liked songs"
                    },
                    if app.saved.liked.is_empty() {
                        "Tap the heart on any track to keep it here."
                    } else {
                        "Try another search word."
                    },
                );
            } else {
                let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
                if pill(ui, bar.min, Id::new("lib-liked-play"), icon::PLAY, "Play", true).clicked() {
                    out.push(Action::Play(songs.clone(), 0));
                }
                label(
                    ui,
                    pos2(bar.left() + 124.0, bar.center().y),
                    Align2::LEFT_CENTER,
                    &format!("{} songs", songs.len()),
                    sans(13.5),
                    theme::muted(),
                    160.0,
                );
                ui.add_space(12.0);
                let mut cx = Cx {
                    art: &app.art,
                    covers: &app.saved.covers,
                    playing: app.now_playing().map_or("", |i| i.video_id.as_str()),
                    paused: app.player.paused(),
                    liked: &app.saved.liked,
                    single: false,
                    cover_shape: app.saved.cover_shape,
                    loading_sections: Vec::new(),
                    out,
                };
                for index in 0..songs.len() {
                    track_row(ui, &mut cx, &songs, index, None, None);
                }
            }
        }
        LibraryTab::Folders => {
            library_folders_tab(app, ui, &catalog, &filter, active_tag.as_deref(), out);
        }
    }
}

struct EmptyLibrary<'a> {
    symbol: &'a str,
    title: &'a str,
    hint: &'a str,
}

fn library_items_or_empty(ui: &mut Ui, app: &App, items: &[&Item], salt: &str, empty: EmptyLibrary<'_>, out: &mut Vec<Action>) {
    if items.is_empty() {
        message(ui, empty.symbol, empty.title, empty.hint);
    } else {
        library_items_view(ui, app, items, salt, out);
    }
}

fn library_items_view(ui: &mut Ui, app: &App, items: &[&Item], salt: &str, out: &mut Vec<Action>) {
    match app.saved.sidebar.library_view {
        LibraryView::Grid => {
            let (cols, card_w) = columns(ui.available_width(), CARD_MIN, CARD_GAP);
            grid(
                ui,
                items.len(),
                cols,
                vec2(card_w, card_w + CARD_TEXT),
                vec2(CARD_GAP, 26.0),
                |ui, index, cell| {
                    library_card(
                        ui,
                        app,
                        items[index],
                        cell,
                        Id::new(("lib-card", salt, index, &items[index].browse_id)),
                        out,
                    );
                },
            );
        }
        LibraryView::List => {
            for (index, item) in items.iter().copied().enumerate() {
                library_row(ui, app, item, Id::new(("lib-row", salt, index, &item.browse_id)), out);
            }
        }
    }
}

fn library_card(ui: &Ui, app: &App, item: &Item, rect: Rect, id: Id, out: &mut Vec<Action>) {
    let response = ui.interact(rect, id, Sense::click());
    let hover = hover_of(ui, &response);
    let art = Rect::from_min_size(rect.min, Vec2::splat(rect.width()));
    cover(ui, &app.art, &item.thumb, art, app.saved.cover_shape, item.is_artist);
    if hover > 0.01 {
        ui.painter().rect_stroke(
            art,
            if item.is_artist { art.width() / 2.0 } else { expressive::RADIUS_LG },
            Stroke::new(2.0_f32, theme::accent().gamma_multiply(0.45 * hover)),
            StrokeKind::Inside,
        );
    }
    let title_top = art.bottom() + 10.0;
    let title_g = fit(ui, &item.title, medium(14.0), theme::text(), rect.width(), 1);
    ui.painter().galley(pos2(rect.left(), title_top), title_g, theme::text());
    let sub = if item.subtitle.is_empty() {
        ItemKind::of(item).label().to_owned()
    } else {
        item.subtitle.clone()
    };
    label(
        ui,
        pos2(rect.left(), title_top + 22.0),
        Align2::LEFT_TOP,
        &sub,
        sans(12.5),
        theme::muted(),
        rect.width(),
    );
    describe(&response, &item.title);
    if response.clicked() {
        out.push(Action::Go(Route::Browse(item.browse_id.clone())));
    }
    response.context_menu(|ui| {
        library_item_menu(ui, app, item, out);
    });
}

fn library_row(ui: &mut Ui, app: &App, item: &Item, id: Id, out: &mut Vec<Action>) {
    let (slot, response) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::click());
    let rect = slot.shrink2(vec2(4.0, 2.0));
    let hover = hover_of(ui, &response);
    ui.painter()
        .rect_filled(rect, ROW_RADIUS, theme::translucent(theme::glass(), 0.28 * hover));
    let art = Rect::from_min_size(pos2(rect.left() + 8.0, rect.center().y - 22.0), Vec2::splat(44.0));
    cover(ui, &app.art, &item.thumb, art, app.saved.cover_shape, item.is_artist);
    let left = art.right() + 14.0;
    let right_bound = rect.right() - 44.0;
    let kind = ItemKind::of(item).label();
    let sub = if item.subtitle.is_empty() || item.subtitle.eq_ignore_ascii_case(kind) {
        kind.to_owned()
    } else {
        format!("{kind} · {}", item.subtitle)
    };
    label(
        ui,
        pos2(left, rect.center().y - 9.0),
        Align2::LEFT_CENTER,
        &item.title,
        medium(14.0),
        theme::text(),
        (right_bound - left).max(40.0),
    );
    label(
        ui,
        pos2(left, rect.center().y + 10.0),
        Align2::LEFT_CENTER,
        &sub,
        sans(12.5),
        theme::muted(),
        (right_bound - left).max(40.0),
    );
    let pinned = app.saved.sidebar.is_in_sidebar(&item.browse_id);
    let pin_slot = Rect::from_center_size(pos2(rect.right() - 22.0, rect.center().y), Vec2::splat(30.0));
    let over_pin = ui.ctx().pointer_interact_pos().is_some_and(|pos| pin_slot.contains(pos));
    if hover > 0.05 || pinned || over_pin {
        let (sym, tone, hint) = if pinned {
            (icon::PUSH_PIN, theme::primary(), "Remove from sidebar")
        } else {
            (icon::PUSH_PIN_SLASH, theme::muted(), "Add to sidebar")
        };
        if icon_button(ui, pin_slot, id.with("pin"), sym, glyph(14.0), tone, hint).clicked() {
            out.push(Action::ToggleSidebarPin(item.clone()));
        }
    }
    describe(&response, &item.title);
    if response.clicked() {
        out.push(Action::Go(Route::Browse(item.browse_id.clone())));
    }
    response.context_menu(|ui| {
        library_item_menu(ui, app, item, out);
    });
}

fn library_item_menu(ui: &mut Ui, app: &App, item: &Item, out: &mut Vec<Action>) {
    ui.set_width(MENU_WIDTH);
    if menu_row(ui, icon::ARROW_UP_RIGHT, glyph(15.0), theme::muted(), "Open").clicked() {
        out.push(Action::Go(Route::Browse(item.browse_id.clone())));
        ui.close();
    }
    if menu_row(ui, icon::PLAY, glyph(15.0), theme::muted(), "Play").clicked() {
        out.push(Action::Go(Route::Browse(item.browse_id.clone())));
        ui.close();
    }
    let in_sidebar = app.saved.sidebar.is_in_sidebar(&item.browse_id);
    if menu_row(
        ui,
        if in_sidebar { icon::PUSH_PIN_SLASH } else { icon::PUSH_PIN },
        glyph(15.0),
        theme::muted(),
        if in_sidebar { "Remove from sidebar" } else { "Add to sidebar" },
    )
    .clicked()
    {
        out.push(Action::ToggleSidebarPin(item.clone()));
        ui.close();
    }
    if !item.is_song() {
        let in_library = app.saved.pinned.iter().any(|saved| saved.browse_id == item.browse_id);
        let (lib_icon, lib_tint, lib_label) = if in_library {
            (icon::BOOKMARK_SIMPLE, theme::primary(), "Remove from library")
        } else {
            (icon::BOOKMARK_SIMPLE, theme::muted(), "Save to library")
        };
        if menu_row(ui, lib_icon, glyph(15.0), lib_tint, lib_label).clicked() {
            out.push(Action::Pin(item.clone()));
            ui.close();
        }
    }
    menu_divider(ui);
    let current_folder = app.saved.sidebar.folder_of(&item.browse_id);
    for folder in &app.saved.sidebar.folders {
        let inside = current_folder == Some(folder.id.as_str());
        let sym = if inside { icon::CHECK } else { icon::FOLDER_SIMPLE };
        let tint = if inside {
            theme::primary()
        } else {
            resolve_folder_color(&folder.color)
        };
        let label = format!("Add to {}", folder.name);
        if menu_row(ui, sym, glyph(15.0), tint, &label).clicked() && !inside {
            out.push(Action::AddToFolder(folder.id.clone(), item.clone()));
            ui.close();
        }
    }
    if let Some(folder_id) = current_folder
        && menu_row(ui, icon::FOLDER_SIMPLE_MINUS, glyph(15.0), theme::muted(), "Remove from folder").clicked()
    {
        out.push(Action::RemoveFromFolder(folder_id.to_owned(), item.browse_id.clone()));
        ui.close();
    }
    menu_divider(ui);
    if menu_row(ui, icon::TAG, glyph(15.0), theme::muted(), "Edit tags").clicked() {
        out.push(Action::OpenTagEditor(item.clone()));
        ui.close();
    }
    if menu_row(ui, icon::SHARE_NETWORK, glyph(15.0), theme::muted(), "Share").clicked() {
        out.push(Action::Share(item.clone()));
        ui.close();
    }
}

fn library_folders_tab(app: &App, ui: &mut Ui, catalog: &Arc<Catalog>, filter: &str, active_tag: Option<&str>, out: &mut Vec<Action>) {
    if let Some(folder_id) = app.library_folder.clone()
        && let Some(folder) = app.saved.sidebar.folder(&folder_id).cloned()
    {
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
        if text_button(ui, pos2(bar.left() + 90.0, bar.center().y), Id::new("folder-back"), "All folders").clicked() {
            out.push(Action::LibraryFolder(None));
        }
        ui.add_space(8.0);
        let (fhead, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
        let tint = resolve_folder_color(&folder.color);
        let badge = Rect::from_min_size(pos2(fhead.left(), fhead.center().y - 24.0), Vec2::splat(48.0));
        ui.painter().rect_filled(badge, expressive::RADIUS_SM, tint.gamma_multiply(0.16));
        ui.painter()
            .text(badge.center(), Align2::CENTER_CENTER, icon::FOLDER_OPEN, solid(24.0), tint);
        label(
            ui,
            pos2(badge.right() + 14.0, fhead.center().y - 8.0),
            Align2::LEFT_CENTER,
            &folder.name,
            bold(22.0),
            theme::text(),
            (fhead.width() - 280.0).max(120.0),
        );
        label(
            ui,
            pos2(badge.right() + 14.0, fhead.center().y + 13.0),
            Align2::LEFT_CENTER,
            &format!("{} items", folder.items.len()),
            sans(13.0),
            theme::muted(),
            180.0,
        );
        let del = Rect::from_center_size(pos2(fhead.right() - 18.0, fhead.center().y), Vec2::splat(34.0));
        if icon_button(
            ui,
            del,
            Id::new("folder-del"),
            icon::TRASH,
            glyph(16.0),
            theme::muted(),
            "Delete folder",
        )
        .clicked()
        {
            out.push(Action::DeleteFolder(folder.id.clone()));
        }
        let edit = Rect::from_center_size(pos2(del.left() - 20.0, fhead.center().y), Vec2::splat(34.0));
        if icon_button(
            ui,
            edit,
            Id::new("folder-edit"),
            icon::PENCIL_SIMPLE,
            glyph(16.0),
            theme::muted(),
            "Rename / color",
        )
        .clicked()
        {
            out.push(Action::OpenFolderEditor(Some(folder.id.clone())));
        }
        ui.add_space(12.0);
        let mut items: Vec<&Item> = folder
            .items
            .iter()
            .filter_map(|id| app.saved.sidebar.resolve(id, catalog.as_ref()))
            .filter(|item| app.saved.sidebar.matches_item(item, filter, None, active_tag))
            .collect();
        app.saved.sidebar.sort_items(&mut items);
        if items.is_empty() {
            message(
                ui,
                icon::FOLDER_SIMPLE,
                "This folder is empty",
                "Add items from Library or sidebar context menu.",
            );
        } else {
            library_items_view(ui, app, &items, &folder.id, out);
        }
        return;
    }
    if app.saved.sidebar.folders.is_empty() {
        message(
            ui,
            icon::FOLDER_SIMPLE_PLUS,
            "No folders yet",
            "Create folders to organize playlists, albums and artists.",
        );
        return;
    }
    let folders = app.saved.sidebar.folders.clone();
    let (cols, tile_w) = columns(ui.available_width(), 240.0, 16.0);
    grid(ui, folders.len(), cols, vec2(tile_w, 72.0), vec2(16.0, 14.0), |ui, index, cell| {
        let folder = &folders[index];
        let resp = quick_tile(
            ui,
            cell,
            Id::new(("folder-tile", &folder.id)),
            icon::FOLDER_SIMPLE,
            resolve_folder_color(&folder.color),
            &folder.name,
            &format!("{} items", folder.items.len()),
        );
        if resp.clicked() {
            out.push(Action::LibraryFolder(Some(folder.id.clone())));
        }
        resp.context_menu(|ui| {
            folder_menu(ui, folder, out);
        });
    });
}

fn quick_tile(ui: &Ui, rect: Rect, id: Id, symbol: &str, tint: Color32, title: &str, subtitle: &str) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    let hover = hover_of(ui, &response);
    ui.painter()
        .rect_filled(rect, expressive::RADIUS_MD, theme::translucent(theme::glass(), 0.22 + 0.18 * hover));
    ui.painter().rect_stroke(
        rect,
        expressive::RADIUS_MD,
        Stroke::new(1.0_f32, theme::translucent(theme::glass_stroke(), 0.4 + 0.3 * hover)),
        StrokeKind::Inside,
    );
    let badge = Rect::from_min_size(pos2(rect.left() + 12.0, rect.center().y - 20.0), Vec2::splat(40.0));
    ui.painter().rect_filled(badge, expressive::RADIUS_SM, tint.gamma_multiply(0.16));
    ui.painter().text(badge.center(), Align2::CENTER_CENTER, symbol, solid(19.0), tint);
    let left = badge.right() + 12.0;
    let width = (rect.right() - left - 14.0).max(40.0);
    label(
        ui,
        pos2(left, rect.center().y - 9.0),
        Align2::LEFT_CENTER,
        title,
        medium(14.0),
        theme::text(),
        width,
    );
    label(
        ui,
        pos2(left, rect.center().y + 9.0),
        Align2::LEFT_CENTER,
        subtitle,
        sans(12.5),
        theme::muted(),
        width,
    );
    describe(&response, title);
    response
}

fn folder_menu(ui: &mut Ui, folder: &crate::library::Folder, out: &mut Vec<Action>) {
    ui.set_width(MENU_WIDTH);
    if menu_row(ui, icon::FOLDER_OPEN, glyph(15.0), theme::muted(), "Open in Library").clicked() {
        out.push(Action::LibraryFolder(Some(folder.id.clone())));
        out.push(Action::Go(Route::Library));
        ui.close();
    }
    if menu_row(ui, icon::PENCIL_SIMPLE, glyph(15.0), theme::muted(), "Rename / color").clicked() {
        out.push(Action::OpenFolderEditor(Some(folder.id.clone())));
        ui.close();
    }
    menu_divider(ui);
    if menu_row(ui, icon::TRASH, glyph(15.0), theme::muted(), "Delete folder").clicked() {
        out.push(Action::DeleteFolder(folder.id.clone()));
        ui.close();
    }
}

fn swatch_color(ui: &mut Ui, center: Pos2, color: Color32, selected: bool, id: Id) -> bool {
    let rect = Rect::from_center_size(center, Vec2::splat(28.0));
    let resp = ui.interact(rect, id, Sense::click());
    let hover = hover_of(ui, &resp);
    let radius = 11.0 + 1.0 * hover;
    ui.painter().circle_filled(center, radius, color);
    if selected {
        ui.painter().circle_stroke(center, 14.0, Stroke::new(2.0_f32, theme::text()));
    } else if hover > 0.01 {
        ui.painter().circle_stroke(
            center,
            14.0,
            Stroke::new(1.5_f32, theme::translucent(theme::glass_stroke(), 0.7 * hover)),
        );
    }
    resp.clicked()
}

fn folder_dialog(app: &mut App, ctx: &egui::Context, out: &mut Vec<Action>) {
    let album_candidates = album_color_candidates(app, ctx);
    let Some(editor) = &mut app.folder_editor else { return };
    let frame = Frame::new()
        .fill(theme::panel())
        .stroke(Stroke::new(1.0_f32, theme::translucent(theme::glass_stroke(), 0.5)))
        .corner_radius(expressive::RADIUS_XL)
        .inner_margin(Margin::same(24));
    let title = if editor.id.is_some() { "Edit folder" } else { "New folder" };
    let modal = egui::Modal::new(Id::new("folder-dialog"))
        .frame(frame)
        .backdrop_color(shade(0.55))
        .show(ctx, |ui| {
            ui.set_width(400.0);
            let width = ui.available_width();
            let (head, _) = ui.allocate_exact_size(vec2(width, 34.0), Sense::hover());
            label(
                ui,
                head.left_center(),
                Align2::LEFT_CENTER,
                title,
                bold(20.0),
                theme::text(),
                width - 40.0,
            );
            let closed = icon_button(
                ui,
                Rect::from_center_size(pos2(head.right() - 14.0, head.center().y), Vec2::splat(30.0)),
                Id::new("folder-close"),
                icon::X,
                glyph(15.0),
                theme::muted(),
                "Close",
            )
            .clicked();
            ui.add_space(12.0);
            let (field, _) = ui.allocate_exact_size(vec2(width, 40.0), Sense::hover());
            ui.painter().rect_filled(field, 10.0, theme::translucent(theme::glass(), 0.25));
            let resp = ui
                .scope_builder(
                    UiBuilder::new()
                        .max_rect(field.shrink2(vec2(12.0, 0.0)))
                        .layout(egui::Layout::left_to_right(Align::Center)),
                    |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut editor.name)
                                .id(Id::new("folder-name-input"))
                                .frame(false)
                                .margin(Margin::ZERO)
                                .desired_width(field.width() - 24.0)
                                .font(sans(14.0))
                                .text_color(theme::text())
                                .hint_text(RichText::new("Folder name").color(theme::description_on(theme::panel()))),
                        )
                    },
                )
                .inner;
            if std::mem::take(&mut editor.focus) {
                resp.request_focus();
            }
            let submitted = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));

            // -- Color section --
            ui.add_space(14.0);
            eyebrow(ui, "Color", 0.0);
            ui.add_space(6.0);

            let selected_color = resolve_folder_color(&editor.color);

            // Preset colors
            label(
                ui,
                pos2(ui.cursor().left(), ui.cursor().top() + 7.0),
                Align2::LEFT_CENTER,
                "Presets",
                sans(11.5),
                theme::description_on(theme::panel()),
                width,
            );
            ui.add_space(16.0);
            let preset_row_h = 34.0;
            let (preset_row, _) = ui.allocate_exact_size(vec2(width, preset_row_h), Sense::hover());
            let presets = folder_preset_colors();
            for (i, (_name, color)) in presets.iter().enumerate() {
                let cx = preset_row.left() + 16.0 + i as f32 * 36.0;
                let center = pos2(cx, preset_row.center().y);
                let is_selected = match &editor.color {
                    crate::library::FolderColor::Hex(hex) => crate::library::parse_hex_color(hex)
                        .map(|(r, g, b)| Color32::from_rgb(r, g, b) == *color)
                        .unwrap_or(false),
                    crate::library::FolderColor::Legacy(_) => selected_color == *color,
                };
                if swatch_color(ui, center, *color, is_selected, Id::new("folder-preset").with(i)) {
                    editor.color = crate::library::FolderColor::Hex(crate::library::rgb_to_hex(color.r(), color.g(), color.b()));
                    editor.hex_draft = crate::library::rgb_to_hex(color.r(), color.g(), color.b());
                }
            }

            // Album colors (only when available)
            if !album_candidates.is_empty() {
                ui.add_space(8.0);
                label(
                    ui,
                    pos2(ui.cursor().left(), ui.cursor().top() + 7.0),
                    Align2::LEFT_CENTER,
                    "From album art",
                    sans(11.5),
                    theme::description_on(theme::panel()),
                    width,
                );
                ui.add_space(16.0);
                let (album_row, _) = ui.allocate_exact_size(vec2(width, preset_row_h), Sense::hover());
                for (i, color) in album_candidates.iter().enumerate() {
                    let cx = album_row.left() + 16.0 + i as f32 * 36.0;
                    let center = pos2(cx, album_row.center().y);
                    let is_selected = selected_color == *color;
                    if swatch_color(ui, center, *color, is_selected, Id::new("folder-album").with(i)) {
                        editor.color = crate::library::FolderColor::Hex(crate::library::rgb_to_hex(color.r(), color.g(), color.b()));
                        editor.hex_draft = crate::library::rgb_to_hex(color.r(), color.g(), color.b());
                    }
                }
            }

            // HEX input
            ui.add_space(10.0);
            label(
                ui,
                pos2(ui.cursor().left(), ui.cursor().top() + 7.0),
                Align2::LEFT_CENTER,
                "Custom HEX",
                sans(11.5),
                theme::description_on(theme::panel()),
                width,
            );
            ui.add_space(16.0);
            let (hex_row, _) = ui.allocate_exact_size(vec2(width, 38.0), Sense::hover());
            let preview_rect = Rect::from_min_size(pos2(hex_row.left(), hex_row.center().y - 14.0), Vec2::splat(28.0));
            ui.painter().rect_filled(preview_rect, 8.0, selected_color);
            ui.painter().rect_stroke(
                preview_rect,
                8.0,
                Stroke::new(1.0_f32, theme::translucent(theme::glass_stroke(), 0.6)),
                StrokeKind::Inside,
            );

            let hex_field = Rect::from_min_max(
                pos2(preview_rect.right() + 10.0, hex_row.top()),
                pos2(hex_row.left() + 170.0, hex_row.bottom()),
            );
            ui.painter().rect_filled(hex_field, 8.0, theme::translucent(theme::glass(), 0.25));
            let hex_resp = ui
                .scope_builder(
                    UiBuilder::new()
                        .max_rect(hex_field.shrink2(vec2(10.0, 0.0)))
                        .layout(egui::Layout::left_to_right(Align::Center)),
                    |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut editor.hex_draft)
                                .id(Id::new("folder-hex-input"))
                                .frame(false)
                                .margin(Margin::ZERO)
                                .desired_width(hex_field.width() - 20.0)
                                .font(sans(13.5))
                                .text_color(theme::text())
                                .hint_text(RichText::new("#RRGGBB").color(theme::description_on(theme::panel()))),
                        )
                    },
                )
                .inner;
            let hex_trimmed = editor.hex_draft.trim().to_owned();
            let parsed_hex = crate::library::normalize_hex(&hex_trimmed);
            let hex_invalid = !hex_trimmed.is_empty() && parsed_hex.is_none();
            if hex_invalid {
                label(
                    ui,
                    pos2(hex_field.right() + 10.0, hex_row.center().y),
                    Align2::LEFT_CENTER,
                    "Invalid HEX",
                    sans(11.5),
                    theme::accent().lerp_to_gamma(theme::text(), 0.2),
                    width - (hex_field.right() - hex_row.left()) - 14.0,
                );
            } else if let Some(hex) = &parsed_hex {
                // Auto-apply valid hex as user types (or on enter/focus loss)
                if hex_resp.changed() || (hex_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))) {
                    editor.color = crate::library::FolderColor::Hex(hex.clone());
                }
                if hex_resp.lost_focus()
                    && !hex_resp.changed()
                    && let Some(h) = crate::library::normalize_hex(&editor.hex_draft)
                {
                    editor.color = crate::library::FolderColor::Hex(h.clone());
                    editor.hex_draft = h;
                }
            }

            ui.add_space(16.0);
            let (actions, _) = ui.allocate_exact_size(vec2(width, 40.0), Sense::hover());
            let save = pill(ui, actions.min, Id::new("folder-save"), icon::CHECK, "Save", true);
            let cancel = pill(
                ui,
                pos2(save.rect.right() + 10.0, actions.top()),
                Id::new("folder-cancel"),
                icon::X,
                "Cancel",
                false,
            );
            (closed || cancel.clicked(), save.clicked() || submitted)
        });
    let (closed, saved) = modal.inner;
    if saved {
        // If user typed a valid hex but didn't blur, apply it on save
        let mut color = editor.color.clone();
        if let Some(hex) = crate::library::normalize_hex(&editor.hex_draft) {
            // If draft is a valid hex and differs from current hex representation, prefer draft
            let current_hex = color.as_hex().map(|s| s.to_owned());
            if current_hex.as_deref() != Some(hex.as_str()) && !matches!(color, crate::library::FolderColor::Legacy(_)) {
                // only override if draft looks intentional; keep legacy if not touched
            }
            if (matches!(color, crate::library::FolderColor::Hex(_)) || !editor.hex_draft.trim().is_empty())
                && crate::library::normalize_hex(&editor.hex_draft).is_some()
            {
                color = crate::library::FolderColor::Hex(hex);
            }
        }
        out.push(Action::SaveFolder {
            id: editor.id.clone(),
            name: editor.name.clone(),
            color,
        });
    } else if closed || modal.should_close() {
        out.push(Action::CloseFolderEditor);
    }
}

fn tag_dialog(app: &mut App, ctx: &egui::Context, out: &mut Vec<Action>) {
    let Some(editor) = &mut app.tag_editor else { return };
    let browse_id = editor.item.browse_id.clone();
    let title = editor.item.title.clone();
    let current_tags = app.saved.sidebar.tags_of(&browse_id).to_vec();
    let suggestions: Vec<String> = app
        .saved
        .sidebar
        .all_tags()
        .into_iter()
        .filter(|t| !current_tags.iter().any(|e| e.eq_ignore_ascii_case(t)))
        .collect();
    let frame = Frame::new()
        .fill(theme::panel())
        .stroke(Stroke::new(1.0_f32, theme::translucent(theme::glass_stroke(), 0.5)))
        .corner_radius(expressive::RADIUS_XL)
        .inner_margin(Margin::same(24));
    let modal = egui::Modal::new(Id::new("tag-dialog"))
        .frame(frame)
        .backdrop_color(shade(0.55))
        .show(ctx, |ui| {
            ui.set_width(380.0);
            let width = ui.available_width();
            let (head, _) = ui.allocate_exact_size(vec2(width, 34.0), Sense::hover());
            label(
                ui,
                head.left_center(),
                Align2::LEFT_CENTER,
                "Tags",
                bold(20.0),
                theme::text(),
                width - 40.0,
            );
            let closed = icon_button(
                ui,
                Rect::from_center_size(pos2(head.right() - 14.0, head.center().y), Vec2::splat(30.0)),
                Id::new("tag-close"),
                icon::X,
                glyph(15.0),
                theme::muted(),
                "Close",
            )
            .clicked();
            paragraph(ui, &title, sans(13.0), theme::muted(), 1);
            ui.add_space(12.0);
            let (row, _) = ui.allocate_exact_size(vec2(width, 38.0), Sense::hover());
            let field = Rect::from_min_max(row.min, pos2(row.right() - 74.0, row.bottom()));
            ui.painter().rect_filled(field, 10.0, theme::translucent(theme::glass(), 0.25));
            let resp = ui
                .scope_builder(
                    UiBuilder::new()
                        .max_rect(field.shrink2(vec2(12.0, 0.0)))
                        .layout(egui::Layout::left_to_right(Align::Center)),
                    |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut editor.draft)
                                .id(Id::new("tag-input"))
                                .frame(false)
                                .margin(Margin::ZERO)
                                .desired_width(field.width() - 24.0)
                                .font(sans(13.5))
                                .text_color(theme::text())
                                .hint_text(RichText::new("Add a tag").color(theme::description_on(theme::panel()))),
                        )
                    },
                )
                .inner;
            if std::mem::take(&mut editor.focus) {
                resp.request_focus();
            }
            let add_rect = Rect::from_min_max(pos2(field.right() + 8.0, row.top()), row.max);
            let add = ui.interact(add_rect, Id::new("tag-add"), Sense::click());
            ui.painter().rect_filled(add_rect, 10.0, theme::primary_container());
            centered_galley(
                ui,
                add_rect,
                fit(ui, "Add", medium(13.0), theme::on_primary_container(), 60.0, 1),
                theme::on_primary_container(),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let has = !editor.draft.trim().is_empty();
            if (add.clicked() || enter) && has {
                out.push(Action::AddTag(browse_id.clone(), editor.draft.clone()));
            }
            if !current_tags.is_empty() {
                ui.add_space(12.0);
                eyebrow(ui, "Applied tags", 0.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    for tag in &current_tags {
                        let text = format!("#{tag}  ×");
                        let g = fit(ui, &text, medium(12.0), theme::on_primary_container(), 140.0, 1);
                        let (r, rr) = ui.allocate_exact_size(vec2(g.size().x + 18.0, 26.0), Sense::click());
                        ui.painter().rect_filled(r, 13.0, theme::primary_container());
                        centered_galley(ui, r, g, theme::on_primary_container());
                        if rr.clicked() {
                            out.push(Action::RemoveTag(browse_id.clone(), tag.clone()));
                        }
                    }
                });
            }
            if !suggestions.is_empty() {
                ui.add_space(10.0);
                eyebrow(ui, "Quick add", 0.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    for tag in suggestions.iter().take(12) {
                        let text = format!("+ #{tag}");
                        let g = fit(ui, &text, sans(12.0), theme::muted(), 130.0, 1);
                        let (r, rr) = ui.allocate_exact_size(vec2(g.size().x + 16.0, 24.0), Sense::click());
                        ui.painter()
                            .rect_filled(r, 12.0, theme::translucent(theme::glass(), 0.25 + 0.15 * hover_of(ui, &rr)));
                        centered_galley(ui, r, g, theme::muted());
                        if rr.clicked() {
                            out.push(Action::AddTag(browse_id.clone(), tag.clone()));
                        }
                    }
                });
            }
            closed
        });
    if modal.inner || modal.should_close() {
        out.push(Action::CloseTagEditor);
    }
}

fn settings(ui: &mut Ui, app: &App, out: &mut Vec<Action>) {
    let full = ui.available_width();
    let width = full.min(SETTINGS_WIDTH);
    ui.add_space(8.0);
    let (title, _) = ui.allocate_exact_size(vec2(full, 76.0), Sense::hover());
    let at = pos2(title.left() + (full - width) / 2.0, title.bottom() - 12.0);
    label(ui, at, Align2::LEFT_BOTTOM, "Settings", display(40.0), theme::text(), width);
    appearance_section(ui, app, out);
    discord_section(ui, app, out);
    hotkey_section(ui, app, out);
    window_section(ui, app, out);
    overlay_section(ui, app, out);
    lyrics_translation_section(ui, app, out);
}

fn lyrics_translation_section(ui: &mut Ui, app: &App, out: &mut Vec<Action>) {
    let card = section(ui, "Lyrics translation", |ui| {
        let scale = setting_scale(app);
        let size = vec2(ui.available_width(), 56.0 * scale);
        let (row, _) = ui.allocate_exact_size(size, Sense::hover());
        let field_id = Id::new("deepl-key");
        let lit = animated_bool(ui.ctx(), field_id.with("lit"), ui.rect_contains_pointer(row), HOVER_TIME);
        ui.painter().rect_filled(row, 7.0, veil(0.08 * lit));
        // The 56px row itself is the field surface, matching the search/filter
        // fields elsewhere: an elevated fill behind the TextEdit. The rest/
        // focus stroke is painted after the widget from its actual Response
        // (typed.has_focus()), so it cannot leak in from an anticipated
        // memory read. This only paints the existing row; text edit geometry
        // is unchanged.
        let field_surface = theme::floating();
        let field_fill = ui.painter().add(Shape::Noop);
        ui.painter().text(
            pos2(row.left() + SETTING_ICON_X * scale, row.center().y),
            Align2::CENTER_CENTER,
            icon::KEY,
            glyph(17.0 * scale),
            setting_icon_color(card_surface(), RowState::Active, 0.0),
        );
        let field = Rect::from_min_max(
            pos2(row.left() + SETTING_TEXT_X * scale, row.top()),
            pos2(row.right() - 12.0 * scale, row.bottom()),
        );
        let mut key = app.translation_draft.clone();
        let edit = egui::TextEdit::singleline(&mut key)
            .id(field_id)
            .password(true)
            .frame(false)
            .margin(Margin::ZERO)
            .font(setting_title_font())
            .text_color(theme::text())
            .vertical_align(Align::Center)
            .hint_text(RichText::new("DeepL API key").color(theme::description_on(field_surface)));
        let typed = ui.put(field, edit);
        ui.painter().set(
            field_fill,
            Shape::rect_filled(row, 7.0, deepl_field_surface(typed.has_focus(), lit)),
        );
        // Inside stroke on the existing row: drawn after the TextEdit (so the
        // text/cursor stay above it) and driven solely by the widget's own
        // Response, not by hover or an anticipated memory lookup.
        ui.painter()
            .rect_stroke(row, 7.0, deepl_field_stroke(typed.has_focus(), lit), StrokeKind::Inside);
        typed.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, "DeepL API key"));
        if typed.changed() {
            out.push(Action::TranslationKeyTyped(key));
        }
        if typed.lost_focus() {
            out.push(Action::TranslationKeyKept);
        }
        let chosen = app.saved.translation_language.as_str();
        let name = format!("Translate to {}", crate::translate::language_name(chosen));
        let picker = wide_row(
            ui,
            size,
            icon::TRANSLATE,
            glyph(17.0 * scale),
            setting_icon_color(card_surface(), RowState::Active, 0.0),
            &name,
            None,
        );
        let caret_engaged = picker.hovered() || egui::Popup::menu(&picker).is_open();
        ui.painter().text(
            pos2(picker.rect.right() - 22.0 * scale, picker.rect.center().y),
            Align2::CENTER_CENTER,
            icon::CARET_DOWN,
            glyph(14.0 * scale),
            deepl_caret_color(caret_engaged),
        );
        egui::Popup::menu(&picker).gap(4.0).show(|ui| {
            ui.set_width(MENU_WIDTH);
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for (code, language) in crate::translate::LANGUAGES {
                    let selected = code == chosen;
                    let symbol = if selected { icon::CHECK } else { "" };
                    let row = menu_row(ui, symbol, glyph(15.0), theme::accent(), language);
                    row.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, selected, language));
                    if row.clicked() && !selected {
                        out.push(Action::TranslationLanguage(code.to_owned()));
                    }
                }
            });
        });
    });
    let text = "Your own DeepL key. Lyrics go to DeepL only while Show translation is on in the lyrics panel.";
    let at = pos2(card.left() + 4.0, card.bottom() + SECTION_GAP / 2.0);
    label_wrap(
        ui,
        at,
        Align2::LEFT_CENTER,
        text,
        sans(12.0),
        theme::description_on(theme::base()),
        card.width(),
    );
}

fn nav_indicator_radius(height: f32, selected: f32) -> f32 {
    egui::lerp(expressive::RADIUS_LG..=height * 0.5, selected.clamp(0.0, 1.0))
}

fn nav_item(ui: &mut Ui, symbol: &str, text: &str, active: bool, trailing: &str) -> Response {
    let (slot, response) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
    let rect = slot.shrink2(vec2(12.0, 1.0));
    let hover = hover_of(ui, &response);
    let chosen = if active { 1.0 } else { 0.0 };
    let selected = expressive::spring(ui.ctx(), response.id.with("nav-shape"), chosen, expressive::EMPHASIZED_SPATIAL);
    let indicator = rect.shrink2(vec2(0.0, 3.0));
    let fill = theme::primary_container().lerp_to_gamma(theme::surface_high(), 1.0 - selected + hover * 0.2);
    ui.painter()
        .rect_filled(indicator, nav_indicator_radius(indicator.height(), selected), fill);
    let tone = if active {
        theme::on_primary_container()
    } else {
        theme::muted().lerp_to_gamma(theme::text(), hover)
    };
    let (font, color) = if active {
        (solid(19.0), theme::on_primary_container())
    } else {
        (glyph(19.0), tone)
    };
    ui.painter().text(
        pos2(rect.left() + 24.0, rect.center().y),
        Align2::CENTER_CENTER,
        symbol,
        font,
        color,
    );
    label(
        ui,
        pos2(rect.left() + 48.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        medium(14.0),
        tone,
        rect.width() - 96.0,
    );
    label(
        ui,
        pos2(rect.right() - 14.0, rect.center().y),
        Align2::RIGHT_CENTER,
        trailing,
        sans(12.5),
        theme::description_on(theme::panel()),
        40.0,
    );
    describe(&response, text);
    response
}

fn mark(ui: &Ui, center: Pos2, mut radius: f32) {
    // Nimbo cloud: outline sampled from the brand icon, filled with the theme accent.
    // The silhouette is 2.0 wide x ~1.34 tall, so the radius argument is scaled up to
    // keep the visible cloud the size of the old circular mark (and a bit larger).
    radius *= 1.45;
    const CLOUD: [(f32, f32); 49] = [
        (-0.5094, 0.6698),
        (-0.6118, 0.6609),
        (-0.7055, 0.635),
        (-0.789, 0.5938),
        (-0.8608, 0.5387),
        (-0.9194, 0.4712),
        (-0.9631, 0.3928),
        (-0.9905, 0.3051),
        (-1.0, 0.2094),
        (-0.9917, 0.1189),
        (-0.9678, 0.03508),
        (-0.9296, -0.04071),
        (-0.8783, -0.1071),
        (-0.8154, -0.1627),
        (-0.7421, -0.2061),
        (-0.6598, -0.236),
        (-0.5698, -0.2509),
        (-0.5328, -0.3394),
        (-0.4844, -0.4199),
        (-0.4255, -0.4913),
        (-0.3566, -0.5524),
        (-0.2785, -0.602),
        (-0.192, -0.6389),
        (-0.09764, -0.6619),
        (0.003774, -0.6698),
        (0.1217, -0.6592),
        (0.2309, -0.6287),
        (0.3299, -0.5803),
        (0.417, -0.516),
        (0.4907, -0.438),
        (0.5493, -0.3482),
        (0.5913, -0.2487),
        (0.6151, -0.1415),
        (0.6966, -0.1295),
        (0.7708, -0.1052),
        (0.8364, -0.0696),
        (0.8925, -0.02358),
        (0.9379, 0.03199),
        (0.9717, 0.09623),
        (0.9927, 0.1682),
        (1.0, 0.2472),
        (0.9917, 0.3347),
        (0.9677, 0.4151),
        (0.9292, 0.487),
        (0.8774, 0.5491),
        (0.8135, 0.5998),
        (0.7389, 0.6377),
        (0.6547, 0.6616),
        (0.5623, 0.6698),
    ];
    let rect = Rect::from_center_size(center, Vec2::splat(radius * 2.0));
    let half = rect.size() * 0.5;
    let points: Vec<Pos2> = CLOUD.iter().map(|&(x, y)| center + vec2(x * half.x, y * half.y)).collect();
    ui.painter().add(Shape::Path(PathShape {
        points,
        closed: true,
        fill: theme::accent(),
        stroke: PathStroke::NONE,
    }));
    let eye = |dx: f32| {
        let eye_rect = Rect::from_center_size(center + vec2(dx * radius, radius * 0.10), vec2(radius * 0.155, radius * 0.34));
        let segments = 12;
        let eye_points: Vec<Pos2> = (0..segments)
            .map(|index| {
                let angle = std::f32::consts::TAU * index as f32 / segments as f32;
                eye_rect.center() + vec2(angle.cos() * eye_rect.width() * 0.5, angle.sin() * eye_rect.height() * 0.5)
            })
            .collect();
        ui.painter().add(Shape::Path(PathShape {
            points: eye_points,
            closed: true,
            fill: theme::panel(),
            stroke: PathStroke::NONE,
        }));
    };
    eye(-0.245);
    eye(0.283);
}

fn sidebar(app: &App, ui: &mut Ui, out: &mut Vec<Action>) {
    let area = ui.max_rect();
    ui.painter()
        .vline(area.right() - 0.5, area.y_range(), Stroke::new(1.0_f32, veil(0.06)));

    // Pick the layout from the animated width (stored by the frame loop before this
    // panel runs): full layout until the rail takes over past the midpoint.
    let animating = ui
        .ctx()
        .data(|data| data.get_temp::<f32>(Id::new("sidebar-width-t")))
        .unwrap_or(if app.saved.sidebar.collapsed { 0.0 } else { 1.0 });
    if animating < 0.5 {
        sidebar_collapsed(app, ui, area, out);
        return;
    }

    // resize handle on right edge
    let edge = Rect::from_min_max(pos2(area.right() - 4.0, area.top()), pos2(area.right() + 2.0, area.bottom()));
    let edge_resp = ui.interact(edge, Id::new("sidebar-resize"), Sense::drag());
    if edge_resp.dragged()
        && let Some(pos) = ui.ctx().pointer_interact_pos()
    {
        let new_w = (pos.x - area.left()).clamp(SIDEBAR_WIDTH_MIN, SIDEBAR_WIDTH_MAX);
        out.push(Action::SidebarWidth(new_w));
    }
    if edge_resp.hovered() || edge_resp.dragged() {
        ui.painter().vline(
            area.right() - 0.5,
            area.y_range(),
            Stroke::new(2.0_f32, theme::accent().gamma_multiply(0.5)),
        );
    }

    let (brand, _) = ui.allocate_exact_size(vec2(area.width(), 64.0), Sense::hover());
    let center = pos2(brand.left() + 28.0, brand.center().y + 2.0);
    let home_rect = Rect::from_min_max(brand.min, pos2(brand.right() - 44.0, brand.bottom()));
    let home_response = ui.interact(home_rect, Id::new("brand-home"), Sense::click());
    if home_response.clicked() {
        out.push(Action::Go(Route::Home));
    }
    describe(&home_response, APP_NAME);
    let brand_hover = hover_of(ui, &home_response);
    if brand_hover > 0.0 {
        ui.painter().rect_filled(home_rect.shrink(6.0), 10.0, veil(0.06 * brand_hover));
    }
    mark(ui, center, 11.0);
    ui.painter().text(
        pos2(center.x + 26.0, center.y),
        Align2::LEFT_CENTER,
        APP_NAME,
        display(26.0),
        theme::text(),
    );
    let collapse_rect = Rect::from_center_size(pos2(brand.right() - 22.0, brand.center().y), Vec2::splat(30.0));
    if icon_button(
        ui,
        collapse_rect,
        Id::new("sidebar-collapse"),
        icon::SIDEBAR_SIMPLE,
        glyph(16.0),
        theme::muted(),
        "Collapse sidebar (Ctrl+B)",
    )
    .clicked()
    {
        out.push(Action::SidebarCollapsed(true));
    }

    let foot = Rect::from_min_max(pos2(area.left(), area.bottom() - ACCOUNT_HEIGHT), area.max);
    account(app, ui, foot, out);
    let lift = if app.update.is_some() { UPDATE_HEIGHT } else { 0.0 };
    let offer = Rect::from_min_max(pos2(area.left(), foot.top() - lift), foot.right_top());
    update_offer(app, ui, offer, out);
    let content_bottom = offer.top();
    let height = (content_bottom - ui.cursor().top()).max(0.0);

    egui::ScrollArea::vertical().max_height(height).auto_shrink(false).show(ui, |ui| {
        let count = |items: &[Item]| if items.is_empty() { String::new() } else { items.len().to_string() };
        let links = [
            (icon::HOUSE, "Home", Route::Home, String::new()),
            (icon::HEART, "Liked songs", Route::Liked, count(&app.saved.liked)),
            (
                icon::CLOCK_COUNTER_CLOCKWISE,
                "Recently played",
                Route::Recent,
                count(&app.saved.recent),
            ),
            (icon::BOOKS, "Library", Route::Library, String::new()),
        ];
        for (symbol, text, route, trailing) in links {
            if nav_item(ui, symbol, text, *app.route() == route, &trailing).clicked() {
                out.push(Action::Go(route));
            }
        }
        if nav_item(ui, icon::MAGNIFYING_GLASS, "Search", matches!(app.route(), Route::Search(_)), "").clicked() {
            out.push(Action::FocusSearch);
        }

        ui.add_space(12.0);
        sidebar_library_section(app, ui, out);
        ui.add_space(12.0);
    });
}

fn nav_rail_item(ui: &mut Ui, symbol: &str, text: &str, route: Route, app: &App) -> Response {
    let (slot, response) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
    let rect = Rect::from_center_size(slot.center(), Vec2::splat(40.0));
    let active = *app.route() == route;
    let hover = hover_of(ui, &response);
    // Same springy selection morph as the expanded sidebar's nav_item: the pill eases
    // between the resting and selected radii when the active route changes.
    let chosen = if active { 1.0 } else { 0.0 };
    let selected = expressive::spring(ui.ctx(), response.id.with("rail-nav-shape"), chosen, expressive::EMPHASIZED_SPATIAL);
    let fill = theme::primary_container().lerp_to_gamma(theme::surface_high(), 1.0 - selected + hover * 0.2);
    let radius = egui::lerp(expressive::RADIUS_LG_INCREASED..=rect.height() * 0.5, selected.clamp(0.0, 1.0));
    ui.painter().rect_filled(rect, radius, fill);
    let (tone, font) = if active {
        (theme::on_primary_container(), solid(20.0))
    } else {
        (theme::muted().lerp_to_gamma(theme::text(), hover), glyph(20.0))
    };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, symbol, font, tone);
    describe(&response, text);
    response.on_hover_text(text)
}

fn sidebar_collapsed(app: &App, ui: &mut Ui, area: Rect, out: &mut Vec<Action>) {
    let (brand, _) = ui.allocate_exact_size(vec2(area.width(), RAIL_BRAND_HEIGHT), Sense::hover());
    let mark_center = pos2(brand.center().x, brand.top() + RAIL_TOGGLE_TOP);
    let mark_rect = Rect::from_center_size(mark_center, Vec2::splat(36.0));
    let mark_response = ui.interact(mark_rect, Id::new("rail-brand-home"), Sense::click());
    if mark_response.clicked() {
        out.push(Action::Go(Route::Home));
    }
    point_at(&mark_response);
    let mark_hover = hover_of(ui, &mark_response);
    if mark_hover > 0.0 {
        ui.painter().circle_filled(mark_center, 18.0, veil(0.06 * mark_hover));
    }
    mark(ui, mark_center, 13.0);
    let _ = mark_response.on_hover_text("Home");
    if nav_rail_item(ui, icon::SIDEBAR_SIMPLE, "Expand sidebar (Ctrl+B)", Route::Home, app).clicked() {
        out.push(Action::SidebarCollapsed(false));
    }
    ui.add_space(RAIL_GROUP_GAP);

    let mut links = vec![(icon::HOUSE, "Home", Route::Home), (icon::BOOKS, "Library", Route::Library)];
    if app.saved.sidebar.show_liked {
        links.push((icon::HEART, "Liked songs", Route::Liked));
    }
    if app.saved.sidebar.show_recent {
        links.push((icon::CLOCK_COUNTER_CLOCKWISE, "Recently played", Route::Recent));
    }
    for (symbol, text, route) in links {
        if nav_rail_item(ui, symbol, text, route.clone(), app).clicked() {
            out.push(Action::Go(route));
        }
    }

    let (sep, _) = ui.allocate_exact_size(vec2(area.width(), 14.0), Sense::hover());
    ui.painter().hline(
        (sep.left() + 18.0)..=(sep.right() - 18.0),
        sep.center().y,
        Stroke::new(1.0_f32, veil(0.08)),
    );

    let foot = Rect::from_min_max(pos2(area.left(), area.bottom() - RAIL_FOOT_HEIGHT), area.max);
    ui.painter().hline(foot.x_range(), foot.top(), Stroke::new(1.0_f32, veil(0.06)));
    let avatar_slot = Rect::from_center_size(pos2(foot.center().x, foot.top() + 26.0), Vec2::splat(36.0));
    match &app.saved.account {
        Some(account) => {
            let response = ui.interact(avatar_slot, Id::new("rail-account"), Sense::click());
            artwork(
                ui,
                &app.art,
                &account.photo,
                Rect::from_center_size(avatar_slot.center(), Vec2::splat(30.0)),
                Glyph::Circle,
            );
            describe(&response, &account.name);
            let response = response.on_hover_text(&account.name);
            egui::Popup::menu(&response).gap(4.0).align(egui::RectAlign::TOP_START).show(|ui| {
                ui.set_width(MENU_WIDTH);
                if app.accounts.len() > 1 {
                    for channel in &app.accounts {
                        let chosen = channel.page == account.page;
                        let symbol = if chosen { icon::CHECK } else { "" };
                        let row = menu_row(ui, symbol, glyph(15.0), theme::accent(), &channel.name);
                        row.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, chosen, &channel.name));
                        if row.clicked() && !chosen {
                            out.push(Action::SwitchAccount(channel.clone()));
                            ui.close();
                        }
                    }
                    menu_divider(ui);
                }
                if menu_row(ui, icon::SIGN_OUT, glyph(16.0), theme::muted(), "Sign out").clicked() {
                    out.push(Action::SignOut);
                    ui.close();
                }
            });
        }
        None => {
            if icon_button(
                ui,
                avatar_slot,
                Id::new("rail-sign-in"),
                icon::USER_CIRCLE,
                glyph(24.0),
                theme::muted(),
                "Sign in",
            )
            .clicked()
            {
                out.push(Action::OpenSignIn);
            }
        }
    }
    let settings_slot = Rect::from_center_size(pos2(foot.center().x, foot.bottom() - 26.0), Vec2::splat(36.0));
    let settings_active = *app.route() == Route::Settings;
    let settings_tone = if settings_active { theme::accent() } else { theme::muted() };
    // soft pill behind the gear (like the expanded sidebar), so it reads as a button too
    let settings_hover = hover_of(ui, &ui.interact(settings_slot, Id::new("rail-settings-veil"), Sense::hover()));
    if settings_active || settings_hover > 0.0 {
        let alpha = if settings_active { 0.10 } else { 0.06 * settings_hover };
        ui.painter().rect_filled(settings_slot, ROW_RADIUS, veil(alpha));
    }
    if icon_button(
        ui,
        settings_slot,
        Id::new("rail-settings"),
        icon::GEAR_SIX,
        glyph(18.0),
        settings_tone,
        "Settings",
    )
    .clicked()
    {
        out.push(Action::Go(Route::Settings));
    }

    let lift = if app.update.is_some() { 42.0 } else { 0.0 };
    if let Some(version) = &app.update {
        let slot = Rect::from_center_size(pos2(area.center().x, foot.top() - 21.0), Vec2::splat(34.0));
        if icon_button(
            ui,
            slot,
            Id::new("rail-update"),
            icon::ARROW_CIRCLE_UP,
            solid(20.0),
            theme::accent(),
            &format!("Update to {version}"),
        )
        .clicked()
        {
            out.push(Action::GetUpdate);
        }
    }

    let catalog = app.catalog();
    let slots = app.saved.sidebar.visible_slots(catalog.as_ref(), "", None);
    let height = (foot.top() - lift - ui.cursor().top()).max(0.0);
    egui::ScrollArea::vertical()
        .id_salt("sidebar-rail")
        .max_height(height)
        .auto_shrink(false)
        .show(ui, |ui| {
            for slot in &slots {
                match slot {
                    SidebarSlot::Folder { folder_id, .. } => {
                        let Some(folder) = app.saved.sidebar.folder(folder_id) else {
                            continue;
                        };
                        let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), RAIL_ROW), Sense::click());
                        let box_rect = Rect::from_center_size(row.center(), Vec2::splat(38.0));
                        let hover = hover_of(ui, &response);
                        let tint = resolve_folder_color(&folder.color);
                        ui.painter()
                            .rect_filled(box_rect, ROW_RADIUS, tint.gamma_multiply(0.14 + 0.08 * hover));
                        ui.painter()
                            .text(box_rect.center(), Align2::CENTER_CENTER, icon::FOLDER_SIMPLE, solid(19.0), tint);
                        describe(&response, &folder.name);
                        let response = response.on_hover_text(format!("{} ({})", folder.name, folder.items.len()));
                        if response.clicked() {
                            out.push(Action::LibraryFolder(Some(folder.id.clone())));
                            out.push(Action::Go(Route::Library));
                        }
                        response.context_menu(|ui| sidebar_folder_menu(ui, folder, slot, out));
                    }
                    SidebarSlot::RootItem { browse_id, .. } | SidebarSlot::FolderItem { browse_id, .. } => {
                        let Some(item) = app.saved.sidebar.resolve(browse_id, catalog.as_ref()) else {
                            continue;
                        };
                        let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), RAIL_ROW), Sense::click());
                        let active = matches!(app.route(), Route::Browse(id) if *id == item.browse_id);
                        let hover = hover_of(ui, &response);
                        let art = Rect::from_center_size(row.center(), Vec2::splat(38.0));
                        let radius = if item.is_artist { 19.0 } else { ROW_RADIUS };
                        if active || hover > 0.0 {
                            let stroke = if active { theme::accent() } else { veil(0.25 * hover) };
                            ui.painter()
                                .rect_stroke(art.expand(2.5), radius + 2.0, Stroke::new(1.5_f32, stroke), StrokeKind::Outside);
                        }
                        cover(ui, &app.art, &item.thumb, art, app.saved.cover_shape, item.is_artist);
                        describe(&response, &item.title);
                        let hint = if item.subtitle.is_empty() {
                            item.title.clone()
                        } else {
                            format!("{}\n{}", item.title, item.subtitle)
                        };
                        let response = response.on_hover_text(hint);
                        if response.clicked() {
                            out.push(Action::Go(Route::Browse(item.browse_id.clone())));
                        }
                        response.context_menu(|ui| sidebar_item_menu_full(ui, app, item, slot, out));
                    }
                }
            }
            ui.add_space(10.0);
        });
}

fn sidebar_drop_target(
    slots: &[SidebarSlot],
    rects: &[Rect],
    from: usize,
    pointer_y: f32,
) -> (crate::library::DropTarget, Option<(f32, bool)>, Option<usize>) {
    let dragging_folder = slots[from].is_folder();
    if !dragging_folder {
        for (index, slot) in slots.iter().enumerate() {
            if let SidebarSlot::Folder { folder_id, .. } = slot {
                let rect = rects[index];
                let pad = rect.height() * 0.22;
                if pointer_y >= rect.top() + pad && pointer_y <= rect.bottom() - pad {
                    return (crate::library::DropTarget::IntoFolder(folder_id.clone()), None, Some(index));
                }
            }
        }
    }
    let gap = rects.iter().position(|rect| pointer_y < rect.center().y).unwrap_or(slots.len());
    let line_y = if gap == 0 {
        rects[0].top()
    } else if gap == slots.len() {
        rects[slots.len() - 1].bottom()
    } else {
        (rects[gap - 1].bottom() + rects[gap].top()) / 2.0
    };
    if !dragging_folder {
        if let Some(SidebarSlot::FolderItem { folder_id, item_index, .. }) = slots.get(gap) {
            return (
                crate::library::DropTarget::InFolder(folder_id.clone(), *item_index),
                Some((line_y, true)),
                None,
            );
        }
        if gap > 0
            && let SidebarSlot::FolderItem { folder_id, item_index, .. } = &slots[gap - 1]
            && pointer_y <= rects[gap - 1].bottom() - 2.0
        {
            return (
                crate::library::DropTarget::InFolder(folder_id.clone(), item_index + 1),
                Some((line_y, true)),
                None,
            );
        }
    }
    let next_root = slots[gap..].iter().enumerate().find_map(|(offset, slot)| match slot {
        SidebarSlot::Folder { root_index, .. } | SidebarSlot::RootItem { root_index, .. } => Some((gap + offset, *root_index)),
        SidebarSlot::FolderItem { .. } => None,
    });
    let dest = next_root.map(|(_, root)| root).unwrap_or_else(|| {
        slots[..gap]
            .iter()
            .rev()
            .find_map(|slot| match slot {
                SidebarSlot::Folder { root_index, .. } | SidebarSlot::RootItem { root_index, .. } => Some(*root_index + 1),
                SidebarSlot::FolderItem { .. } => None,
            })
            .unwrap_or(0)
    });
    let root_line_y = if dragging_folder && matches!(slots.get(gap), Some(SidebarSlot::FolderItem { .. })) {
        match next_root {
            Some((slot_idx, _)) => (rects[slot_idx - 1].bottom() + rects[slot_idx].top()) / 2.0,
            None => rects[slots.len() - 1].bottom(),
        }
    } else {
        line_y
    };
    (crate::library::DropTarget::Root(dest), Some((root_line_y, false)), None)
}

fn sidebar_library_section(app: &App, ui: &mut Ui, out: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.add_space(18.0);
        ui.label(
            RichText::new("Library")
                .font(sans(12.0))
                .color(theme::description_on(theme::panel())),
        );
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(10.0);
            let search = icon_button(
                ui,
                Rect::from_center_size(ui.cursor().min + vec2(-10.0, 8.0), Vec2::splat(28.0)),
                Id::new("sb-search"),
                icon::MAGNIFYING_GLASS,
                glyph(14.0),
                if app.sidebar_search_open {
                    theme::primary()
                } else {
                    theme::muted()
                },
                "Search library",
            );
            if search.clicked() {
                out.push(Action::SidebarToggleSearch);
            }
            let add = icon_button(
                ui,
                Rect::from_center_size(ui.cursor().min + vec2(-42.0, 8.0), Vec2::splat(28.0)),
                Id::new("sb-add-folder"),
                icon::FOLDER_PLUS,
                glyph(14.0),
                theme::muted(),
                "New folder",
            );
            if add.clicked() {
                out.push(Action::OpenFolderEditor(None));
            }
            let customize = icon_button(
                ui,
                Rect::from_center_size(ui.cursor().min + vec2(-74.0, 8.0), Vec2::splat(28.0)),
                Id::new("sb-customize"),
                icon::SLIDERS_HORIZONTAL,
                glyph(14.0),
                theme::muted(),
                "Customize sidebar",
            );
            egui::Popup::menu(&customize)
                .gap(4.0)
                .align(egui::RectAlign::BOTTOM_END)
                .show(|ui| {
                    ui.set_width(MENU_WIDTH);
                    let pinned_mode = app.saved.sidebar.mode == SidebarMode::Pinned;
                    if menu_row(
                        ui,
                        if pinned_mode { icon::CHECK } else { "" },
                        glyph(15.0),
                        theme::primary(),
                        "Pinned only",
                    )
                    .clicked()
                    {
                        out.push(Action::SidebarMode(SidebarMode::Pinned));
                        ui.close();
                    }
                    if menu_row(
                        ui,
                        if !pinned_mode { icon::CHECK } else { "" },
                        glyph(15.0),
                        theme::primary(),
                        "All library items",
                    )
                    .clicked()
                    {
                        out.push(Action::SidebarMode(SidebarMode::All));
                        ui.close();
                    }
                    menu_divider(ui);
                    if switch_row(
                        ui,
                        app,
                        MENU_WIDTH,
                        icon::LIST_BULLETS,
                        "Compact rows",
                        None,
                        app.saved.sidebar.compact,
                    ) {
                        out.push(Action::SidebarCompact(!app.saved.sidebar.compact));
                    }
                    if switch_row(
                        ui,
                        app,
                        MENU_WIDTH,
                        icon::FUNNEL_SIMPLE,
                        "Type filter bar",
                        None,
                        app.saved.sidebar.show_filters,
                    ) {
                        out.push(Action::SidebarShowFilters(!app.saved.sidebar.show_filters));
                    }
                    if switch_row(
                        ui,
                        app,
                        MENU_WIDTH,
                        icon::SIDEBAR_SIMPLE,
                        "Collapse to rail",
                        None,
                        app.saved.sidebar.collapsed,
                    ) {
                        out.push(Action::SidebarCollapsed(!app.saved.sidebar.collapsed));
                        ui.close();
                    }
                    menu_divider(ui);
                    if switch_row(
                        ui,
                        app,
                        MENU_WIDTH,
                        icon::HEART,
                        "Show Liked songs",
                        None,
                        app.saved.sidebar.show_liked,
                    ) {
                        out.push(Action::SidebarShowLiked(!app.saved.sidebar.show_liked));
                    }
                    if switch_row(
                        ui,
                        app,
                        MENU_WIDTH,
                        icon::CLOCK_COUNTER_CLOCKWISE,
                        "Show Recently played",
                        None,
                        app.saved.sidebar.show_recent,
                    ) {
                        out.push(Action::SidebarShowRecent(!app.saved.sidebar.show_recent));
                    }
                    menu_divider(ui);
                    if menu_row(ui, icon::BOOKS, glyph(15.0), theme::muted(), "Manage library").clicked() {
                        out.push(Action::Go(Route::Library));
                        ui.close();
                    }
                    if menu_row(ui, icon::ARROWS_COUNTER_CLOCKWISE, glyph(15.0), theme::muted(), "Reset sidebar").clicked() {
                        out.push(Action::SidebarReset);
                        ui.close();
                    }
                });
        });
    });
    ui.add_space(4.0);

    if app.sidebar_search_open {
        Frame::new().inner_margin(Margin::symmetric(12, 2)).show(ui, |ui| {
            let mut filter = app.sidebar_filter.clone();
            let resp = ui.add(
                egui::TextEdit::singleline(&mut filter)
                    .frame(false)
                    .desired_width(ui.available_width())
                    .font(sans(13.0))
                    .hint_text(RichText::new("Filter library").color(theme::description_on(theme::panel())))
                    .text_color(theme::text()),
            );
            if resp.changed() {
                out.push(Action::SidebarFilterChanged(filter.clone()));
            }
            if app.sidebar_search_focus {
                resp.request_focus();
            }
            ui.painter().hline(
                ui.max_rect().x_range(),
                ui.min_rect().bottom() + 2.0,
                Stroke::new(1.0_f32, veil(0.08)),
            );
        });
        ui.add_space(6.0);
    }

    if app.saved.sidebar.show_filters {
        Frame::new().inner_margin(Margin::symmetric(12, 0)).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (label_txt, kind) in [
                    ("All", None),
                    ("Playlists", Some(ItemKind::Playlist)),
                    ("Albums", Some(ItemKind::Album)),
                    ("Artists", Some(ItemKind::Artist)),
                ] {
                    let active = app.sidebar_kind == kind;
                    let (r, resp) = ui.allocate_exact_size(vec2(0.0, 24.0), Sense::click());
                    let text_g = fit(
                        ui,
                        label_txt,
                        sans(11.5),
                        if active { theme::on_primary_container() } else { theme::muted() },
                        80.0,
                        1,
                    );
                    let w = text_g.size().x + 16.0;
                    let rect = Rect::from_min_size(r.min, vec2(w, 24.0));
                    let resp = ui.interact(rect, resp.id, Sense::click());
                    ui.painter().rect_filled(
                        rect,
                        12.0,
                        if active {
                            theme::primary_container()
                        } else {
                            theme::translucent(theme::glass(), 0.2 + 0.2 * hover_of(ui, &resp))
                        },
                    );
                    ui.painter().galley(
                        pos2(rect.center().x - text_g.size().x / 2.0, rect.center().y - text_g.size().y / 2.0),
                        text_g,
                        if active { theme::on_primary_container() } else { theme::muted() },
                    );
                    if resp.clicked() {
                        out.push(Action::SidebarKindFilter(kind));
                    }
                    ui.add_space(w + 4.0);
                }
            });
        });
        ui.add_space(6.0);
    }

    let catalog = app.catalog();
    let slots = app
        .saved
        .sidebar
        .visible_slots(catalog.as_ref(), &app.sidebar_filter, app.sidebar_kind);
    let filtering = !app.sidebar_filter.trim().is_empty() || app.sidebar_kind.is_some();
    if slots.is_empty() {
        Frame::new().inner_margin(Margin::symmetric(20, 8)).show(ui, |ui| {
            paragraph(
                ui,
                "Save an album, playlist or artist and it stays here.",
                sans(13.0),
                theme::description_on(theme::panel()),
                3,
            );
        });
        return;
    }

    let can_drag = !filtering;
    let grab_id = Id::new("sidebar-drag-grab");
    let rows: Vec<(Rect, Response, SidebarSlot)> = slots
        .iter()
        .map(|slot| {
            let (r, resp) = ui.allocate_exact_size(
                vec2(ui.available_width(), ROW_HEIGHT),
                if can_drag { Sense::click_and_drag() } else { Sense::click() },
            );
            (r, resp, slot.clone())
        })
        .collect();
    let rects: Vec<Rect> = rows.iter().map(|(r, _, _)| *r).collect();
    let pointer = ui.ctx().pointer_interact_pos();

    let carried = if can_drag {
        rows.iter().position(|(_, resp, _)| resp.dragged() || resp.drag_stopped())
    } else {
        None
    };
    if let (Some((rect, resp, _)), Some(pointer)) = (rows.iter().find(|(_, r, _)| r.drag_started()), pointer) {
        ui.data_mut(|d| d.insert_temp(grab_id, pointer.y - rect.top()));
        let _ = resp;
    }
    let held = ui.data(|d| d.get_temp::<f32>(grab_id)).unwrap_or(ROW_HEIGHT / 2.0);
    let drag = carried.zip(pointer).map(|(from, pointer)| {
        let lifted_top = pointer.y - held;
        let lifted_mid = lifted_top + rects[from].height() / 2.0;
        let (target, line, folder_hit) = sidebar_drop_target(&slots, &rects, from, lifted_mid);
        (from, lifted_top, target, line, folder_hit)
    });

    let drop_folder = drag.as_ref().and_then(|(_, _, _, _, hit)| *hit);
    for (index, (slot_rect, response, slot)) in rows.iter().enumerate() {
        let is_dragged = drag.as_ref().is_some_and(|(from, ..)| *from == index);
        let rect = slot_rect.shrink2(vec2(12.0, 1.0));
        let hover = if drag.is_some() { 0.0 } else { hover_of(ui, response) };
        if is_dragged {
            ui.painter().rect_filled(rect, ROW_RADIUS, theme::translucent(theme::glass(), 0.12));
        } else {
            match slot {
                SidebarSlot::Folder { folder_id, .. } => {
                    if let Some(folder) = app.saved.sidebar.folder(folder_id) {
                        let highlight = drop_folder == Some(index);
                        sidebar_folder_row_paint(ui, rect, folder, hover, highlight);
                        describe(response, &folder.name);
                        if response.clicked() {
                            out.push(Action::ToggleFolder(folder.id.clone()));
                        }
                        response.context_menu(|ui| {
                            sidebar_folder_menu(ui, folder, slot, out);
                        });
                    }
                }
                SidebarSlot::RootItem { browse_id, .. } | SidebarSlot::FolderItem { browse_id, .. } => {
                    if let Some(item) = app.saved.sidebar.resolve(browse_id, catalog.as_ref()) {
                        let active = matches!(app.route(), Route::Browse(id) if id == browse_id);
                        let indented = matches!(slot, SidebarSlot::FolderItem { .. });
                        let draw_rect = if indented {
                            Rect::from_min_max(pos2(rect.left() + 14.0, rect.top()), rect.max)
                        } else {
                            rect
                        };
                        sidebar_item_paint(ui, app, draw_rect, item, active, hover, indented);
                        describe(response, &item.title);
                        if response.clicked() {
                            out.push(Action::Go(Route::Browse(item.browse_id.clone())));
                        }
                        response.context_menu(|ui| {
                            sidebar_item_menu_full(ui, app, item, slot, out);
                        });
                    }
                }
            }
        }
    }

    if let Some((from, lifted_top, target, line, _)) = drag {
        if let Some((y, inside)) = line {
            let x0 = rects[0].left() + 18.0;
            let x1 = rects[0].right() - 18.0;
            ui.painter().hline(x0..=x1, y, Stroke::new(2.0_f32, theme::primary()));
            ui.painter().circle_filled(pos2(x0, y), 3.5, theme::primary());
            if inside {
                ui.painter().text(
                    pos2(x1, y - 10.0),
                    Align2::RIGHT_BOTTOM,
                    "into folder",
                    sans(10.5),
                    theme::primary(),
                );
            }
        }
        let ghost_rect = Rect::from_min_size(pos2(rects[from].left(), lifted_top), rects[from].size()).shrink2(vec2(12.0, 1.0));
        ui.painter().rect_filled(
            ghost_rect,
            ROW_RADIUS,
            theme::panel().lerp_to_gamma(theme::primary_container(), 0.35),
        );
        ui.painter().rect_stroke(
            ghost_rect,
            ROW_RADIUS,
            Stroke::new(1.0_f32, theme::primary().gamma_multiply(0.5)),
            StrokeKind::Inside,
        );
        // ghost content
        match &slots[from] {
            SidebarSlot::Folder { folder_id, .. } => {
                if let Some(folder) = app.saved.sidebar.folder(folder_id) {
                    sidebar_folder_row_paint(ui, ghost_rect, folder, 0.0, false);
                }
            }
            SidebarSlot::RootItem { browse_id, .. } | SidebarSlot::FolderItem { browse_id, .. } => {
                if let Some(item) = app.saved.sidebar.resolve(browse_id, catalog.as_ref()) {
                    let indented = matches!(slots[from], SidebarSlot::FolderItem { .. });
                    let draw_rect = if indented {
                        Rect::from_min_max(pos2(ghost_rect.left() + 14.0, ghost_rect.top()), ghost_rect.max)
                    } else {
                        ghost_rect
                    };
                    sidebar_item_paint(ui, app, draw_rect, item, false, 0.0, indented);
                }
            }
        }
        if ui.input(|i| i.pointer.any_released()) {
            let slot = slots[from].clone();
            out.push(Action::SidebarReorder(slot, target));
            ui.data_mut(|d| d.remove::<f32>(grab_id));
        }
    } else if ui.input(|i| i.pointer.any_released()) {
        ui.data_mut(|d| d.remove::<f32>(grab_id));
    }
}

fn sidebar_folder_row_paint(ui: &Ui, rect: Rect, folder: &crate::library::Folder, hover: f32, highlight: bool) {
    let fill = if highlight {
        theme::primary_container().gamma_multiply(0.6)
    } else {
        theme::translucent(theme::glass(), 0.25 * hover)
    };
    ui.painter().rect_filled(rect, ROW_RADIUS, fill);
    let icon_rect = Rect::from_min_size(pos2(rect.left() + 8.0, rect.center().y - 20.0), Vec2::splat(40.0));
    let fc = resolve_folder_color(&folder.color);
    ui.painter().rect_filled(icon_rect, expressive::RADIUS_SM, fc.gamma_multiply(0.18));
    ui.painter().text(
        icon_rect.center(),
        Align2::CENTER_CENTER,
        if folder.open { icon::FOLDER_OPEN } else { icon::FOLDER },
        glyph(20.0),
        fc,
    );
    let left = icon_rect.right() + 12.0;
    label(
        ui,
        pos2(left, rect.center().y - 9.0),
        Align2::LEFT_CENTER,
        &folder.name,
        medium(13.5),
        theme::text(),
        rect.right() - left - 30.0,
    );
    label(
        ui,
        pos2(left, rect.center().y + 9.0),
        Align2::LEFT_CENTER,
        &format!("{} items", folder.items.len()),
        sans(12.0),
        theme::muted(),
        rect.right() - left - 30.0,
    );
    let chevron = if folder.open { icon::CARET_DOWN } else { icon::CARET_RIGHT };
    ui.painter().text(
        pos2(rect.right() - 18.0, rect.center().y),
        Align2::CENTER_CENTER,
        chevron,
        glyph(14.0),
        theme::muted(),
    );
}

fn sidebar_item_paint(ui: &Ui, app: &App, rect: Rect, item: &Item, active: bool, hover: f32, _indented: bool) {
    let fill = if active {
        theme::secondary_container()
    } else {
        theme::translucent(theme::glass(), 0.35 * hover)
    };
    ui.painter().rect_filled(rect, ROW_RADIUS, fill);
    let art = Rect::from_min_size(pos2(rect.left() + 8.0, rect.center().y - 20.0), Vec2::splat(40.0));
    cover(ui, &app.art, &item.thumb, art, app.saved.cover_shape, item.is_artist);
    let left = art.right() + 12.0;
    let width = (rect.right() - left - 14.0).max(20.0);
    let kind = if item.is_artist {
        "Artist".to_owned()
    } else {
        item.subtitle.clone()
    };
    label(
        ui,
        pos2(left, rect.center().y - 9.0),
        Align2::LEFT_CENTER,
        &item.title,
        medium(13.5),
        theme::text(),
        width,
    );
    label(
        ui,
        pos2(left, rect.center().y + 9.0),
        Align2::LEFT_CENTER,
        &kind,
        sans(12.5),
        theme::muted(),
        width,
    );
}

fn sidebar_item_menu_full(ui: &mut Ui, app: &App, item: &Item, slot: &SidebarSlot, out: &mut Vec<Action>) {
    ui.set_width(MENU_WIDTH);
    if menu_row(ui, icon::ARROW_UP_RIGHT, glyph(15.0), theme::muted(), "Open").clicked() {
        out.push(Action::Go(Route::Browse(item.browse_id.clone())));
        ui.close();
    }
    if menu_row(ui, icon::PLAY, glyph(15.0), theme::muted(), "Play").clicked() {
        out.push(Action::Go(Route::Browse(item.browse_id.clone())));
        ui.close();
    }
    menu_divider(ui);
    let in_sidebar = app.saved.sidebar.is_in_sidebar(&item.browse_id);
    let pin_label = if in_sidebar { "Remove from sidebar" } else { "Add to sidebar" };
    if menu_row(
        ui,
        if in_sidebar { icon::PUSH_PIN_SLASH } else { icon::PUSH_PIN },
        glyph(15.0),
        theme::muted(),
        pin_label,
    )
    .clicked()
    {
        out.push(Action::ToggleSidebarPin(item.clone()));
        ui.close();
    }
    if !item.is_song() {
        let in_library = app.saved.pinned.iter().any(|saved| saved.browse_id == item.browse_id);
        let (lib_icon, lib_tint, lib_label) = if in_library {
            (icon::BOOKMARK_SIMPLE, theme::primary(), "Remove from library")
        } else {
            (icon::BOOKMARK_SIMPLE, theme::muted(), "Save to library")
        };
        if menu_row(ui, lib_icon, glyph(15.0), lib_tint, lib_label).clicked() {
            out.push(Action::Pin(item.clone()));
            ui.close();
        }
    }
    if menu_row(ui, icon::ARROW_UP, glyph(15.0), theme::muted(), "Move up").clicked() {
        out.push(Action::SidebarMoveStep(slot.clone(), -1));
        ui.close();
    }
    if menu_row(ui, icon::ARROW_DOWN, glyph(15.0), theme::muted(), "Move down").clicked() {
        out.push(Action::SidebarMoveStep(slot.clone(), 1));
        ui.close();
    }
    menu_divider(ui);
    let current_folder = app.saved.sidebar.folder_of(&item.browse_id);
    for folder in &app.saved.sidebar.folders {
        let inside = current_folder == Some(folder.id.as_str());
        let sym = if inside { icon::CHECK } else { icon::FOLDER_SIMPLE };
        let tint = if inside {
            theme::primary()
        } else {
            resolve_folder_color(&folder.color)
        };
        if menu_row(ui, sym, glyph(15.0), tint, &format!("Add to {}", folder.name)).clicked() && !inside {
            out.push(Action::AddToFolder(folder.id.clone(), item.clone()));
            ui.close();
        }
    }
    if let Some(folder_id) = current_folder
        && menu_row(ui, icon::FOLDER_SIMPLE_MINUS, glyph(15.0), theme::muted(), "Remove from folder").clicked()
    {
        out.push(Action::RemoveFromFolder(folder_id.to_owned(), item.browse_id.clone()));
        ui.close();
    }
    menu_divider(ui);
    if menu_row(ui, icon::TAG, glyph(15.0), theme::muted(), "Edit tags").clicked() {
        out.push(Action::OpenTagEditor(item.clone()));
        ui.close();
    }
    if menu_row(ui, icon::SHARE_NETWORK, glyph(15.0), theme::muted(), "Share").clicked() {
        out.push(Action::Share(item.clone()));
        ui.close();
    }
}

fn sidebar_folder_menu(ui: &mut Ui, folder: &crate::library::Folder, slot: &SidebarSlot, out: &mut Vec<Action>) {
    ui.set_width(MENU_WIDTH);
    let toggle_text = if folder.open { "Collapse folder" } else { "Expand folder" };
    let toggle_icon = if folder.open { icon::CARET_UP } else { icon::CARET_DOWN };
    if menu_row(ui, toggle_icon, glyph(15.0), theme::muted(), toggle_text).clicked() {
        out.push(Action::ToggleFolder(folder.id.clone()));
        ui.close();
    }
    if menu_row(
        ui,
        icon::FOLDER_OPEN,
        glyph(15.0),
        resolve_folder_color(&folder.color),
        "Open in Library",
    )
    .clicked()
    {
        out.push(Action::LibraryFolder(Some(folder.id.clone())));
        out.push(Action::Go(Route::Library));
        ui.close();
    }
    if menu_row(ui, icon::PENCIL_SIMPLE, glyph(15.0), theme::muted(), "Rename / color").clicked() {
        out.push(Action::OpenFolderEditor(Some(folder.id.clone())));
        ui.close();
    }
    if menu_row(ui, icon::ARROW_UP, glyph(15.0), theme::muted(), "Move up").clicked() {
        out.push(Action::SidebarMoveStep(slot.clone(), -1));
        ui.close();
    }
    if menu_row(ui, icon::ARROW_DOWN, glyph(15.0), theme::muted(), "Move down").clicked() {
        out.push(Action::SidebarMoveStep(slot.clone(), 1));
        ui.close();
    }
    menu_divider(ui);
    if menu_row(ui, icon::TRASH, glyph(15.0), theme::muted(), "Delete folder").clicked() {
        out.push(Action::DeleteFolder(folder.id.clone()));
        ui.close();
    }
}
fn legacy_folder_color(index: u8) -> Color32 {
    match index % FOLDER_COLORS as u8 {
        0 => theme::primary(),
        1 => theme::tertiary(),
        2 => theme::accent(),
        3 => theme::secondary_container().lerp_to_gamma(theme::primary(), 0.5),
        4 => theme::muted().lerp_to_gamma(theme::primary(), 0.4),
        _ => theme::primary(),
    }
}

fn resolve_folder_color(color: &crate::library::FolderColor) -> Color32 {
    match color {
        crate::library::FolderColor::Legacy(index) => legacy_folder_color(*index),
        crate::library::FolderColor::Hex(hex) => crate::library::parse_hex_color(hex)
            .map(|(r, g, b)| Color32::from_rgb(r, g, b))
            .unwrap_or_else(|| legacy_folder_color(0)),
    }
}

fn folder_preset_colors() -> &'static [(&'static str, Color32)] {
    const PRESETS: [(&str, Color32); 8] = [
        ("Blue", Color32::from_rgb(0x5B, 0x9B, 0xF5)),
        ("Green", Color32::from_rgb(0x4C, 0xB8, 0x7A)),
        ("Cyan", Color32::from_rgb(0x45, 0xC4, 0xC4)),
        ("Purple", Color32::from_rgb(0xA7, 0x8B, 0xFA)),
        ("Pink", Color32::from_rgb(0xE8, 0x7A, 0xB0)),
        ("Orange", Color32::from_rgb(0xF0, 0x9A, 0x5A)),
        ("Red", Color32::from_rgb(0xE8, 0x6B, 0x6B)),
        ("Gray", Color32::from_rgb(0x9A, 0xA0, 0xA6)),
    ];
    &PRESETS
}

fn adapt_album_color(color: Color32) -> Color32 {
    // Adapt extracted cover colors for dark-theme folder accents:
    // keep hue, ensure enough saturation and a readable lightness range.
    let mut hsva = eframe::egui::ecolor::Hsva::from(color);
    hsva.s = hsva.s.clamp(0.35, 0.85);
    hsva.v = hsva.v.clamp(0.55, 0.90);
    Color32::from(hsva)
}

fn album_color_candidates(app: &App, ctx: &egui::Context) -> Vec<Color32> {
    let mut candidates: Vec<Color32> = Vec::new();
    let mut push = |c: Color32| {
        let c = adapt_album_color(c);
        let dominated = candidates.iter().any(|existing| {
            let dr = existing.r() as i16 - c.r() as i16;
            let dg = existing.g() as i16 - c.g() as i16;
            let db = existing.b() as i16 - c.b() as i16;
            (dr * dr + dg * dg + db * db) < 18 * 18
        });
        if !dominated {
            candidates.push(c);
        }
    };

    // Prefer currently playing cover tint; also try header/browse context covers.
    let mut urls: Vec<String> = Vec::new();
    if let Some(item) = app.now_playing()
        && !item.thumb.is_empty()
    {
        urls.push(item.thumb.clone());
    }
    // Current route browse item may have a thumb in header state; fall back to any
    // recent/liked cover already known through saved state isn't directly available,
    // but the art cache can resolve by URL if loaded. We only probe loaded pictures.
    for url in &urls {
        if let Some(picture) = app.art.get(ctx, url, BAR_ART) {
            let base = picture.tint;
            push(base);
            // Derive harmonized variants from the extracted tint.
            let hsva = eframe::egui::ecolor::Hsva::from(base);
            let variant = |h_off: f32, s_mul: f32, v_mul: f32| {
                let mut v = hsva;
                v.h = (v.h + h_off).rem_euclid(1.0);
                v.s = (v.s * s_mul).clamp(0.30, 0.90);
                v.v = (v.v * v_mul).clamp(0.50, 0.92);
                Color32::from(v)
            };
            push(variant(0.0, 1.0, 1.15));
            push(variant(0.0, 0.85, 0.80));
            push(variant(0.08, 1.0, 1.0));
            push(variant(-0.08, 1.0, 1.0));
        }
    }

    candidates.truncate(6);
    candidates
}

fn update_offer(app: &App, ui: &Ui, slot: Rect, out: &mut Vec<Action>) {
    let Some(version) = &app.update else { return };
    let row = slot.shrink2(vec2(12.0, 4.0));
    let response = ui.interact(row, Id::new("update-offer"), Sense::click());
    let hover = hover_of(ui, &response);
    ui.painter()
        .rect_filled(row, ROW_RADIUS, theme::accent().gamma_multiply(0.14 + 0.08 * hover));
    let mark = pos2(row.left() + 24.0, row.center().y);
    if app.updating {
        egui::Spinner::new()
            .color(theme::accent())
            .paint_at(ui, Rect::from_center_size(mark, Vec2::splat(16.0)));
    } else {
        ui.painter()
            .text(mark, Align2::CENTER_CENTER, icon::ARROW_CIRCLE_UP, solid(19.0), theme::accent());
    }
    let text = if app.updating {
        "Updating".to_owned()
    } else {
        format!("Update to {version}")
    };
    label(
        ui,
        pos2(row.left() + 48.0, row.center().y),
        Align2::LEFT_CENTER,
        &text,
        medium(13.5),
        theme::text(),
        row.width() - 60.0,
    );
    describe(&response, &text);
    if response.clicked() {
        out.push(Action::GetUpdate);
    }
}

fn account(app: &App, ui: &Ui, foot: Rect, out: &mut Vec<Action>) {
    ui.painter().hline(foot.x_range(), foot.top(), Stroke::new(1.0_f32, veil(0.06)));
    let mut row = foot.shrink2(vec2(12.0, 10.0));
    let slot = Rect::from_center_size(pos2(row.right() - 20.0, row.center().y), Vec2::splat(34.0));
    let tone = if *app.route() == Route::Settings {
        theme::accent()
    } else {
        theme::muted()
    };
    if icon_button(ui, slot, Id::new("settings"), icon::GEAR_SIX, glyph(17.0), tone, "Settings").clicked() {
        out.push(Action::Go(Route::Settings));
    }
    row.max.x -= 36.0;
    let avatar = Rect::from_center_size(pos2(row.left() + 24.0, row.center().y), Vec2::splat(32.0));
    let (left, mid) = (avatar.right() + 12.0, row.center().y);
    match &app.saved.account {
        Some(account) => {
            let width = row.right() - left - 44.0;
            let switchable = app.accounts.len() > 1;
            if switchable {
                let area = Rect::from_min_max(row.min, pos2(row.right() - 40.0, row.bottom()));
                let response = ui.interact(area, Id::new("switch-account"), Sense::click());
                let hover = hover_of(ui, &response);
                ui.painter().rect_filled(area, ROW_RADIUS, veil(0.05 * hover));
                describe(&response, "Switch channel");
                egui::Popup::menu(&response).gap(4.0).align(egui::RectAlign::TOP_START).show(|ui| {
                    ui.set_width(MENU_WIDTH);
                    for channel in &app.accounts {
                        let chosen = channel.page == account.page;
                        let symbol = if chosen { icon::CHECK } else { "" };
                        let row = menu_row(ui, symbol, glyph(15.0), theme::accent(), &channel.name);
                        row.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, chosen, &channel.name));
                        if row.clicked() && !chosen {
                            out.push(Action::SwitchAccount(channel.clone()));
                        }
                    }
                });
            }
            artwork(ui, &app.art, &account.photo, avatar, Glyph::Circle);
            label(
                ui,
                pos2(left, mid - 9.0),
                Align2::LEFT_CENTER,
                &account.name,
                medium(13.5),
                theme::text(),
                width,
            );
            label(
                ui,
                pos2(left, mid + 9.0),
                Align2::LEFT_CENTER,
                if switchable { "Switch channel" } else { "Signed in" },
                sans(12.0),
                theme::muted(),
                width,
            );
            let slot = Rect::from_center_size(pos2(row.right() - 20.0, mid), Vec2::splat(34.0));
            if icon_button(
                ui,
                slot,
                Id::new("sign-out"),
                icon::SIGN_OUT,
                glyph(17.0),
                theme::muted(),
                "Sign out",
            )
            .clicked()
            {
                out.push(Action::SignOut);
            }
        }
        None => {
            let response = ui.interact(row, Id::new("sign-in"), Sense::click());
            let hover = hover_of(ui, &response);
            let width = row.right() - left - 8.0;
            ui.painter().rect_filled(row, ROW_RADIUS, veil(0.05 * hover));
            ui.painter().text(
                avatar.center(),
                Align2::CENTER_CENTER,
                icon::USER_CIRCLE,
                glyph(27.0),
                theme::muted().lerp_to_gamma(theme::text(), hover),
            );
            label(
                ui,
                pos2(left, mid - 9.0),
                Align2::LEFT_CENTER,
                "Sign in",
                medium(13.5),
                theme::text(),
                width,
            );
            label(
                ui,
                pos2(left, mid + 9.0),
                Align2::LEFT_CENTER,
                "Mixes and playlists",
                sans(12.0),
                theme::muted(),
                width,
            );
            describe(&response, "Sign in");
            if response.clicked() {
                out.push(Action::OpenSignIn);
            }
        }
    }
}

fn sign_in_dialog(app: &mut App, ctx: &egui::Context, out: &mut Vec<Action>) {
    let Some(sign_in) = &mut app.sign_in else { return };
    let frame = Frame::new()
        .fill(rgb(0x15161A))
        .stroke(Stroke::new(1.0_f32, veil(0.08)))
        .corner_radius(18)
        .inner_margin(Margin::same(30));
    let modal = egui::Modal::new(Id::new("sign-in-dialog"))
        .frame(frame)
        .backdrop_color(shade(0.6))
        .show(ctx, |ui| {
            ui.set_width(430.0);
            let width = ui.available_width();
            let (head, _) = ui.allocate_exact_size(vec2(width, 44.0), Sense::hover());
            ui.painter()
                .text(head.left_center(), Align2::LEFT_CENTER, "Sign in", display(38.0), theme::text());
            let slot = Rect::from_center_size(pos2(head.right() - 16.0, head.center().y), Vec2::splat(34.0));
            let closed = icon_button(ui, slot, Id::new("sign-in-close"), icon::X, glyph(16.0), theme::muted(), "Close").clicked();
            ui.add_space(8.0);
            paragraph(ui, "Your own home feed and playlists from YouTube Music.", sans(14.0), theme::muted(), 2);
            ui.add_space(24.0);

            let (row, _) = ui.allocate_exact_size(vec2(width, 42.0), Sense::hover());
            if pill(ui, row.min, Id::new("sign-in-browser"), icon::GLOBE, "Continue in browser", true).clicked() && !sign_in.busy {
                out.push(Action::BrowserSignIn);
            }
            ui.add_space(12.0);
            paragraph(
                ui,
                "Opens a separate Chrome, Edge, Brave, Firefox or a similar browser window. Sign in to Google there; the app continues when that window closes.",
                sans(13.0),
                theme::muted(),
                3,
            );
            ui.add_space(22.0);

            eyebrow(ui, "Or paste your cookie (harder)", 0.0);
            let steps = [
                "1.  Open a private window, go to music.youtube.com and sign in.",
                "2.  Press F12, open Network and click a request to music.youtube.com.",
                "3.  Copy the whole cookie value under Request Headers, paste it here, then close that window without signing out.",
            ];
            for step in steps {
                paragraph(ui, step, sans(13.0), theme::muted(), 2);
                ui.add_space(5.0);
            }
            ui.add_space(7.0);
            let background = ui.painter().add(Shape::Noop);
            let field = egui::ScrollArea::vertical().max_height(74.0).auto_shrink(false).show(ui, |ui| {
                let edit = egui::TextEdit::multiline(&mut sign_in.cookie)
                    .frame(false)
                    .margin(Margin::same(10))
                    .desired_width(f32::INFINITY)
                    .desired_rows(3)
                    .font(FontId::monospace(11.5))
                    .text_color(theme::text())
                    .hint_text(RichText::new("SID=...; SAPISID=...; LOGIN_INFO=...").color(theme::description_on(theme::panel())));
                ui.add(edit);
            });
            ui.painter().set(
                background,
                RectShape::new(field.inner_rect, 10.0, veil(0.06), Stroke::new(1.0_f32, veil(0.08)), StrokeKind::Inside),
            );
            ui.add_space(14.0);
            let (row, _) = ui.allocate_exact_size(vec2(width, 42.0), Sense::hover());
            if pill(
                ui,
                row.min,
                Id::new("sign-in-cookie"),
                icon::CLIPBOARD_TEXT,
                "Use this cookie",
                false,
            )
            .clicked()
                && !sign_in.busy
            {
                out.push(Action::CookieSignIn);
            }

            if !sign_in.status.is_empty() {
                ui.add_space(18.0);
                let indent = if sign_in.busy { 26.0 } else { 0.0 };
                let status = fit(ui, &sign_in.status, medium(13.0), theme::text(), width - indent, 3);
                let (row, _) = ui.allocate_exact_size(vec2(width, status.size().y.max(18.0)), Sense::hover());
                if sign_in.busy {
                    egui::Spinner::new()
                        .color(theme::accent())
                        .paint_at(ui, Rect::from_min_size(row.min + vec2(0.0, 1.0), Vec2::splat(16.0)));
                }
                ui.painter().galley(row.min + vec2(indent, 0.0), status, theme::text());
            }
            ui.add_space(20.0);
            paragraph(ui, crate::auth::SESSION_KEPT, sans(12.0), theme::description_on(theme::panel()), 2);
            closed
        });
    if modal.inner || modal.should_close() {
        out.push(Action::CloseSignIn);
    }
    browser_picker(app, ctx, out);
    close_window_warning(app, ctx, out);
}

fn close_window_warning(app: &App, ctx: &egui::Context, out: &mut Vec<Action>) {
    let Some(sign_in) = app.sign_in.as_ref().filter(|sign_in| sign_in.confirm) else {
        return;
    };
    let name = sign_in.browsers.get(sign_in.chosen).map_or("Firefox", |browser| browser.name);
    let frame = Frame::new()
        .fill(rgb(0x15161A))
        .stroke(Stroke::new(1.0_f32, veil(0.08)))
        .corner_radius(18)
        .inner_margin(Margin::same(28));
    let modal = egui::Modal::new(Id::new("close-window-warning"))
        .frame(frame)
        .backdrop_color(shade(0.5))
        .show(ctx, |ui| {
            ui.set_width(380.0);
            let width = ui.available_width();
            let (head, _) = ui.allocate_exact_size(vec2(width, 40.0), Sense::hover());
            ui.painter().text(
                head.left_center(),
                Align2::LEFT_CENTER,
                "Before you continue",
                display(30.0),
                theme::text(),
            );
            ui.add_space(14.0);
            paragraph(ui, "1.  Sign in to your Google account as usual.", sans(13.5), theme::muted(), 3);
            ui.add_space(6.0);
            paragraph(
                ui,
                &format!("2.  When you finish, close the entire {name} window."),
                sans(13.5),
                theme::muted(),
                3,
            );
            ui.add_space(6.0);
            paragraph(ui, "3.  Wait while Nimbo reads your session.", sans(13.5), theme::muted(), 3);
            ui.add_space(14.0);
            paragraph(
                ui,
                "Keep Nimbo open until it finishes.",
                sans(13.0),
                theme::description_on(theme::panel()),
                3,
            );
            ui.add_space(20.0);
            let (actions, _) = ui.allocate_exact_size(vec2(width, 42.0), Sense::hover());
            let cancel = pill(ui, actions.min, Id::new("close-window-cancel"), icon::X, "Cancel", false);
            let proceed = pill(
                ui,
                pos2(cancel.rect.right() + 10.0, actions.top()),
                Id::new("close-window-continue"),
                icon::CHECK,
                "Continue",
                true,
            );
            (cancel.clicked(), proceed.clicked())
        });
    if modal.inner.1 {
        out.push(Action::ConfirmBrowserSignIn);
    } else if modal.inner.0 || modal.should_close() {
        out.push(Action::CancelBrowserSignIn);
    }
}

fn sidebar_hint_dialog(app: &App, ctx: &egui::Context, out: &mut Vec<Action>) {
    if !app.sidebar_hint_open || app.notes_open {
        return;
    }
    let frame = Frame::new()
        .fill(theme::panel())
        .stroke(Stroke::new(1.0_f32, theme::translucent(theme::glass_stroke(), 0.45)))
        .corner_radius(expressive::RADIUS_XL)
        .inner_margin(Margin::same(32));
    let modal = egui::Modal::new(Id::new("sidebar-hint-dialog"))
        .frame(frame)
        .backdrop_color(shade(0.55))
        .show(ctx, |ui| {
            let width = 460.0_f32.min(ui.available_width().max(320.0));
            ui.set_width(width);
            let (hero, _) = ui.allocate_exact_size(vec2(width, 76.0), Sense::hover());
            ui.painter().circle_filled(hero.center(), 38.0, theme::primary_container());
            ui.painter().circle_stroke(
                hero.center(),
                38.0,
                Stroke::new(1.5_f32, theme::translucent(theme::glass_stroke(), 0.6)),
            );
            ui.painter().text(
                hero.center(),
                Align2::CENTER_CENTER,
                icon::PUSH_PIN,
                glyph(30.0),
                theme::on_primary_container(),
            );
            ui.add_space(18.0);
            let (head, _) = ui.allocate_exact_size(vec2(width, 40.0), Sense::hover());
            ui.painter().text(
                head.center(),
                Align2::CENTER_CENTER,
                "Make your sidebar yours",
                display(30.0),
                theme::text(),
            );
            ui.add_space(10.0);
            let (sub, _) = ui.allocate_exact_size(vec2(width, 42.0), Sense::hover());
            label_wrap(
                ui,
                sub.center(),
                Align2::CENTER_CENTER,
                "Your music is ready! Pin your favorite songs to keep them close whenever you use Nimbo.",
                sans(13.5),
                theme::muted(),
                width - 96.0,
            );
            ui.add_space(20.0);
            for (step, text) in [
                ("1", "Open Library"),
                ("2", "Find your favorite song"),
                ("3", "Click the pin icon to pin it to the sidebar"),
            ] {
                let (row, _) = ui.allocate_exact_size(vec2(width, 36.0), Sense::hover());
                let badge = pos2(row.left() + 44.0, row.center().y);
                ui.painter().circle_filled(badge, 13.0, theme::primary_container());
                ui.painter()
                    .text(badge, Align2::CENTER_CENTER, step, bold(13.0), theme::on_primary_container());
                let placed = label(
                    ui,
                    pos2(row.left() + 68.0, row.center().y),
                    Align2::LEFT_CENTER,
                    text,
                    sans(14.0),
                    theme::text(),
                    width - 96.0,
                );
                if step == "3" {
                    ui.painter().text(
                        pos2(placed.right() + 12.0, placed.center().y),
                        Align2::LEFT_CENTER,
                        icon::PUSH_PIN,
                        glyph(15.0),
                        theme::primary(),
                    );
                }
                ui.add_space(4.0);
            }
            ui.add_space(18.0);
            let later_w = fit(ui, "Remind me later", bold(14.0), theme::text(), 240.0, 1).size().x + 62.0;
            let show_w = fit(ui, "Show me how", bold(14.0), theme::text(), 240.0, 1).size().x + 62.0;
            let (actions, _) = ui.allocate_exact_size(vec2(width, 42.0), Sense::hover());
            let later = pill(
                ui,
                pos2(actions.right() - later_w - show_w - 10.0, actions.top()),
                Id::new("sidebar-hint-later"),
                icon::CLOCK_COUNTER_CLOCKWISE,
                "Remind me later",
                false,
            );
            let show = pill(
                ui,
                pos2(later.rect.right() + 10.0, actions.top()),
                Id::new("sidebar-hint-show"),
                icon::PUSH_PIN,
                "Show me how",
                true,
            );
            (later.clicked(), show.clicked())
        });
    if modal.inner.1 {
        out.push(Action::CompleteSidebarHint);
    } else if modal.inner.0 || modal.should_close() {
        out.push(Action::DeferSidebarHint);
    }
}

fn browser_picker(app: &App, ctx: &egui::Context, out: &mut Vec<Action>) {
    let Some(sign_in) = app.sign_in.as_ref().filter(|sign_in| sign_in.picking) else {
        return;
    };
    let frame = Frame::new()
        .fill(rgb(0x15161A))
        .stroke(Stroke::new(1.0_f32, veil(0.08)))
        .corner_radius(18)
        .inner_margin(Margin::same(26));
    let modal = egui::Modal::new(Id::new("browser-picker"))
        .frame(frame)
        .backdrop_color(shade(0.5))
        .show(ctx, |ui| {
            ui.set_width(340.0);
            let width = ui.available_width();
            let (head, _) = ui.allocate_exact_size(vec2(width, 40.0), Sense::hover());
            ui.painter().text(
                head.left_center(),
                Align2::LEFT_CENTER,
                "Choose a browser",
                display(30.0),
                theme::text(),
            );
            let slot = Rect::from_center_size(pos2(head.right() - 16.0, head.center().y), Vec2::splat(34.0));
            let closed = icon_button(
                ui,
                slot,
                Id::new("browser-picker-close"),
                icon::X,
                glyph(16.0),
                theme::muted(),
                "Close",
            )
            .clicked();
            ui.add_space(16.0);
            for (index, browser) in sign_in.browsers.iter().enumerate() {
                let (row, _) = ui.allocate_exact_size(vec2(width, 56.0), Sense::hover());
                let last_used = browser.name == app.saved.browser;
                if browser_tile(ui, row.min, width, browser.name, last_used).clicked() {
                    out.push(Action::PickBrowser(index));
                }
                ui.add_space(8.0);
            }
            closed
        });
    if modal.inner || modal.should_close() {
        out.push(Action::ClosePicker);
    }
}

fn browser_tile(ui: &Ui, at: Pos2, width: f32, name: &str, last_used: bool) -> Response {
    let rect = Rect::from_min_size(at, vec2(width, 56.0));
    let response = ui.interact(rect, Id::new(("browser-tile", name)), Sense::click());
    let hover = hover_of(ui, &response);
    let body = if response.is_pointer_button_down_on() {
        rect.shrink(1.0)
    } else {
        rect
    };
    ui.painter().rect_filled(body, 14.0, veil(0.06 + 0.06 * hover));
    let logo = Rect::from_center_size(pos2(rect.left() + 32.0, rect.center().y), Vec2::splat(28.0));
    browser_logo(ui, name, logo, theme::text());
    label(
        ui,
        pos2(rect.left() + 62.0, rect.center().y),
        Align2::LEFT_CENTER,
        name,
        medium(14.5),
        theme::text(),
        width - 170.0,
    );
    if last_used {
        label(
            ui,
            pos2(rect.right() - 18.0, rect.center().y),
            Align2::RIGHT_CENTER,
            "Last used",
            sans(12.0),
            theme::muted(),
            90.0,
        );
    }
    describe(&response, name);
    response
}

fn logo_bytes(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "Chrome" => include_bytes!("../assets/browsers/chrome.png"),
        "Chromium" => include_bytes!("../assets/browsers/chromium.png"),
        "Edge" => include_bytes!("../assets/browsers/edge.png"),
        "Helium" => include_bytes!("../assets/browsers/helium.png"),
        "Brave" | "Brave Origin" => include_bytes!("../assets/browsers/brave.png"),
        "Opera GX" => include_bytes!("../assets/browsers/operagx.png"),
        "Firefox" => include_bytes!("../assets/browsers/firefox.png"),
        "Waterfox" => include_bytes!("../assets/browsers/waterfox.png"),
        "LibreWolf" => include_bytes!("../assets/browsers/librewolf.png"),
        "Zen" => include_bytes!("../assets/browsers/zen.png"),
        "Floorp" => include_bytes!("../assets/browsers/floorp.png"),
        _ => return None,
    })
}

fn browser_logo(ui: &Ui, name: &str, rect: Rect, ink: Color32) {
    let key = Id::new(("browser-logo", name));
    let cached = ui.ctx().data(|data| data.get_temp::<egui::TextureHandle>(key));
    let texture = cached.or_else(|| {
        let decoded = image::load_from_memory(logo_bytes(name)?).ok()?.to_rgba8();
        let size = [decoded.width() as usize, decoded.height() as usize];
        let handle = ui.ctx().load_texture(
            name,
            egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw()),
            egui::TextureOptions::LINEAR,
        );
        ui.ctx().data_mut(|data| data.insert_temp(key, handle.clone()));
        Some(handle)
    });
    match texture {
        Some(texture) => egui::Image::from_texture((texture.id(), rect.size())).tint(ink).paint_at(ui, rect),
        None => drop(
            ui.painter()
                .text(rect.center(), Align2::CENTER_CENTER, icon::GLOBE, solid(24.0), ink),
        ),
    }
}

fn queue_panel(app: &App, ui: &mut Ui, out: &mut Vec<Action>, stage: Color32, waves: Waves) {
    let area = ui.max_rect();
    let glow = theme::panel().lerp_to_gamma(stage, QUEUE_MOOD_MIX);
    let haze = Rect::from_min_size(area.min, vec2(area.width(), AMBIENT_HEIGHT.min(area.height())));
    wash(ui.painter(), haze, glow, theme::panel());
    let seam = Rect::from_min_max(pos2(area.left(), area.top()), pos2(area.right(), area.top() + WAVE_HEIGHT));
    wave_seam(ui, seam, translucent(glow, 0.18), waves.queue, waves.phase, waves.level);
    ui.painter()
        .vline(area.left() + 0.5, seam.bottom()..=area.bottom(), Stroke::new(1.0_f32, veil(0.06)));

    // Resize handle on left edge
    let edge = Rect::from_min_max(pos2(area.left() - 2.0, area.top()), pos2(area.left() + 4.0, area.bottom()));
    let edge_resp = ui.interact(edge, Id::new("queue-resize"), Sense::drag());
    if edge_resp.dragged()
        && let Some(pos) = ui.ctx().pointer_interact_pos()
    {
        let new_w = (area.right() - pos.x).clamp(QUEUE_WIDTH_MIN, QUEUE_WIDTH_MAX);
        out.push(Action::QueueWidth(new_w));
    }
    if edge_resp.hovered() || edge_resp.dragged() {
        ui.painter().vline(
            area.left() + 0.5,
            area.y_range(),
            Stroke::new(2.0_f32, theme::accent().gamma_multiply(0.5)),
        );
    }
    let Some(item) = app.now_playing() else {
        Frame::new().inner_margin(Margin::same(20)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            message(
                ui,
                icon::VINYL_RECORD,
                "Nothing playing",
                "Pick a song and the queue lines up here.",
            );
        });
        return;
    };
    let header = Margin {
        left: 20,
        right: 20,
        top: 20,
        bottom: 0,
    };
    Frame::new().inner_margin(header).show(ui, |ui| {
        ui.set_width(ui.available_width());
        eyebrow(ui, "Now playing", 0.0);
        let (head, cover) = ui.allocate_exact_size(vec2(ui.available_width(), QUEUE_ART), Sense::click());
        let art = Rect::from_min_size(head.min, Vec2::splat(QUEUE_ART));
        morph_cover(
            ui,
            &app.art,
            app.saved.covers.of(item),
            art,
            app.saved.cover_shape,
            Id::new(("playing-cover", "queue-header")),
        );
        let lift = hover_of(ui, &cover);
        ui.painter().rect_filled(art, ART_RADIUS, shade(0.4 * lift));
        ui.painter().text(
            art.center(),
            Align2::CENTER_CENTER,
            icon::ARROWS_OUT_SIMPLE,
            glyph(22.0),
            theme::text().gamma_multiply(lift),
        );
        describe(&cover, "Now playing");
        if cover.clicked() {
            out.push(Action::Expand(true));
        }
        let left = art.right() + 14.0;
        let title = fit(ui, &item.title, bold(15.5), theme::text(), head.right() - left, 2);
        let top = head.center().y - (title.size().y + 22.0) / 2.0;
        let below = pos2(left, top + title.size().y + 12.0);
        ui.painter().galley(pos2(left, top), title, theme::text());
        byline(ui, out, item, Id::new("queue-artist"), below, sans(13.0), head.right() - left);
        if app.expanded && app.saved.mini_lyrics && app.saved.mini_lyrics_position == MiniLyricsPosition::Queue {
            let lyric_top = head.bottom() + 14.0;
            let lyric_area = Rect::from_min_max(pos2(head.left() + 8.0, lyric_top), pos2(head.right(), lyric_top + 44.0));
            stage_lyric_excerpt(app, ui, lyric_area, false);
            ui.add_space(58.0);
        }
    });
    ui.add_space(14.0);
    let filter = Frame::new()
        .inner_margin(Margin {
            left: 20,
            right: 20,
            top: 0,
            bottom: 0,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            queue_toolbar(ui, app.saved.queue.len(), glow)
        })
        .inner;
    ui.add_space(12.0);
    let rows = Margin {
        left: 20,
        right: 20,
        top: 0,
        bottom: 20,
    };
    egui::ScrollArea::vertical()
        .id_salt("queue-rows")
        .auto_shrink(false)
        .show(ui, |ui| {
            Frame::new().inner_margin(rows).show(ui, |ui| {
                ui.set_width(ui.available_width());
                if !queue_rows(app, ui, true, out, &filter, glow) {
                    if filter.is_empty() {
                        message(ui, icon::QUEUE, "Nothing queued", "Songs you add line up here.");
                    } else {
                        message(ui, icon::MAGNIFYING_GLASS, "No matching songs", "Try a different filter.");
                    }
                }
            });
        });
}

fn queue_toolbar(ui: &mut Ui, count: usize, tint: Color32) -> String {
    let key = Id::new("queue-filter");
    let mut filter = ui.ctx().data(|data| data.get_temp::<String>(key).unwrap_or_default());
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
    let total = if count == 1 {
        "1 song".to_owned()
    } else {
        format!("{count} songs")
    };
    let summary = fit(ui, &total, sans(12.5), theme::muted(), 76.0, 1);
    let field = Rect::from_min_max(row.min, pos2(row.right() - summary.size().x - 14.0, row.bottom()));
    let background = ui.painter().add(Shape::Noop);
    ui.painter().text(
        pos2(field.left() + 18.0, field.center().y),
        Align2::CENTER_CENTER,
        icon::MAGNIFYING_GLASS,
        glyph(16.0),
        theme::muted(),
    );
    let input = Rect::from_min_max(pos2(field.left() + 34.0, field.top()), pos2(field.right() - 32.0, field.bottom()));
    let response = ui
        .scope_builder(
            UiBuilder::new().max_rect(input).layout(egui::Layout::left_to_right(Align::Center)),
            |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut filter)
                        .id(key.with("input"))
                        .frame(false)
                        .margin(Margin::ZERO)
                        .desired_width(input.width())
                        .font(sans(13.5))
                        .text_color(theme::text())
                        .hint_text(RichText::new("Filter queue").color(theme::description_on(theme::panel()))),
                )
            },
        )
        .inner;
    let focus = animated_bool(ui.ctx(), key.with("focus"), response.has_focus(), 0.12);
    let stroke = Stroke::new(1.0 + focus, theme::outline().lerp_to_gamma(theme::primary(), focus));
    ui.painter().set(
        background,
        RectShape::new(
            field,
            field.height() / 2.0,
            theme::floating().lerp_to_gamma(tint, 0.06),
            stroke,
            StrokeKind::Inside,
        ),
    );
    if !filter.is_empty()
        && icon_button(
            ui,
            Rect::from_center_size(pos2(field.right() - 18.0, field.center().y), Vec2::splat(28.0)),
            key.with("clear"),
            icon::X,
            glyph(13.0),
            theme::muted(),
            "Clear filter",
        )
        .clicked()
    {
        filter.clear();
        response.request_focus();
    }
    ui.painter().galley(
        pos2(row.right() - summary.size().x, row.center().y - summary.size().y / 2.0),
        summary,
        theme::muted(),
    );
    ui.allocate_rect(row, Sense::hover());
    ui.ctx().data_mut(|data| data.insert_temp(key, filter.clone()));
    filter
}

fn tab(ui: &Ui, at: Pos2, text: &str, active: bool) -> Response {
    let galley = fit(ui, text, medium(13.5), theme::text(), 160.0, 1);
    let rect = Rect::from_min_size(at, vec2(galley.size().x + 28.0, 32.0));
    let response = ui.interact(rect, Id::new(("tab", text)), Sense::click());
    let hover = hover_of(ui, &response);
    ui.painter().rect_filled(
        rect,
        rect.height() / 2.0,
        if active {
            theme::secondary_container()
        } else {
            theme::translucent(theme::glass(), hover)
        },
    );
    let ink = if active {
        theme::on_secondary_container()
    } else {
        theme::muted().lerp_to_gamma(theme::text(), hover)
    };
    ui.painter()
        .galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, ink);
    describe(&response, text);
    response
}

fn lyric_index(lyrics: &Lyrics, position: u64) -> Option<usize> {
    lyrics
        .synced
        .then(|| lyrics.lines.iter().rposition(|(start, _)| *start <= position))
        .flatten()
}

fn lyrics_view(app: &App, ui: &mut Ui, out: &mut Vec<Action>, tint: Color32) {
    let lyrics = match app.lyrics.as_ref().map(|(_, words)| words) {
        Some(Words::Ready(lyrics)) => lyrics,
        Some(Words::Missing) => {
            message(
                ui,
                icon::SUBTITLES,
                "No lyrics for this song",
                "YouTube Music and lrclib do not have them yet.",
            );
            return;
        }
        Some(Words::Failed) => {
            message(ui, icon::WARNING_CIRCLE, "Lyrics did not load", "Open this tab again to retry.");
            return;
        }
        Some(Words::Loading) | None => {
            let pulse = if motion::suppressed() {
                veil(0.06)
            } else {
                veil(0.05 + 0.025 * (ui.input(|input| input.time) * 3.2).sin() as f32)
            };
            if !motion::suppressed() {
                ui.ctx().request_repaint_after(Duration::from_millis(60));
            }
            for share in [0.7, 0.9, 0.55, 0.8, 0.65, 0.4] {
                let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
                let bar = Rect::from_min_size(row.min + vec2(0.0, 10.0), vec2(row.width() * share, 20.0));
                ui.painter().rect_filled(bar, 6.0, pulse);
            }
            return;
        }
    };
    let position = app.player.position_ms();
    let sung = lyric_index(lyrics, position);
    let follow = Id::new("lyrics-follow");
    let moved = ui.data(|data| data.get_temp::<Option<usize>>(follow)) != Some(sung);
    ui.data_mut(|data| data.insert_temp(follow, sung));
    let width = ui.available_width();
    let romanized = app.saved.lyrics_romanized;
    if lyrics.romanized.iter().any(Option::is_some) && switch_row(ui, app, width, icon::TRANSLATE, "Show romanization", None, romanized) {
        out.push(Action::RomanizeLyrics(!romanized));
    }
    let translated = app.saved.lyrics_translated;
    if !app.translation_key.is_empty() {
        if switch_row(ui, app, width, icon::GLOBE, "Show translation", None, translated) {
            out.push(Action::TranslateLyrics(!translated));
        }
        let status = match &app.translation {
            Some((_, _, Translation::Loading)) if translated => Some("Translating…".to_owned()),
            Some((_, _, Translation::Failed(failure))) if translated => Some(failure.message()),
            _ => None,
        };
        if let Some(status) = status {
            ui.add_space(2.0);
            paragraph(ui, &status, sans(12.0), theme::muted(), 3);
            ui.add_space(6.0);
        }
    }
    let translations = match &app.translation {
        Some((_, _, Translation::Ready(lines))) if translated && !app.translation_key.is_empty() => Some(lines),
        _ => None,
    };
    let sense = if lyrics.synced { Sense::click() } else { Sense::hover() };
    for (index, (start, line)) in lyrics.lines.iter().enumerate() {
        if line.is_empty() {
            ui.add_space(18.0);
            continue;
        }
        let galley = fit(ui, line, bold(21.0), theme::text(), width, 4);
        let reading = lyrics
            .romanized
            .get(index)
            .and_then(Option::as_deref)
            .filter(|_| romanized)
            .map(|reading| fit(ui, reading, sans(15.0), theme::muted(), width, 3));
        let meaning = translations
            .and_then(|lines| lines.get(index))
            .and_then(Option::as_deref)
            .map(|meaning| fit(ui, meaning, sans(15.0), theme::muted(), width, 3));
        let meaning_height = meaning.as_ref().map_or(0.0, |meaning| meaning.size().y + 2.0);
        let reading_height = reading.as_ref().map_or(0.0, |reading| reading.size().y + 2.0);
        let line_height = galley.size().y;
        let (rect, response) = ui.allocate_exact_size(vec2(width, line_height + reading_height + meaning_height + 14.0), sense);
        let current = sung == Some(index);
        if current && moved {
            ui.scroll_to_rect(rect, Some(Align::Center));
        }
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let lit = animated_bool(ui.ctx(), response.id.with("lit"), current || !lyrics.synced, 0.25);
        let hover = hover_of(ui, &response);
        if current {
            let pill = rect.expand2(vec2(10.0, 3.0));
            let wash = theme::accent().lerp_to_gamma(tint, 0.18);
            ui.painter()
                .rect_filled(pill, expressive::RADIUS_MD, translucent(wash, 0.2 * lit.max(0.6 * hover)));
            ui.painter().rect_filled(
                Rect::from_min_size(pos2(pill.left() + 2.0, pill.top()), vec2(3.0, pill.height())),
                2.0,
                theme::accent(),
            );
        }
        let ink = theme::text().lerp_to_gamma(theme::accent(), if current { 0.28 } else { 0.0 });
        ui.painter().galley_with_override_text_color(rect.min + vec2(0.0, 7.0), galley, ink);
        if let Some(reading) = reading {
            ui.painter()
                .galley_with_override_text_color(rect.min + vec2(0.0, 9.0 + line_height), reading, theme::muted());
        }
        if let Some(meaning) = meaning {
            let below = 9.0 + line_height + reading_height;
            ui.painter()
                .galley_with_override_text_color(rect.min + vec2(0.0, below), meaning, theme::muted());
        }
        if lyrics.synced {
            point_at(&response);
        }
        if response.clicked() {
            out.push(Action::Seek(*start));
        }
    }
    ui.add_space(12.0);
    paragraph(ui, &lyrics.source, sans(12.0), theme::description_on(theme::base()), 2);
    let next = sung.map_or(0, |index| index + 1);
    if let (true, Some((start, _))) = (lyrics.synced && app.playing(), lyrics.lines.get(next)) {
        let wait = start.saturating_sub(position).max(30);
        ui.ctx().request_repaint_after(Duration::from_millis(wait));
    }
}

struct QueueRowStyle {
    hover: f32,
    ink: Color32,
    shape: usize,
    current: bool,
    cover_visible: bool,
}

fn queue_row_text(cover_visible: bool, slot: Rect, frame: Rect) -> (f32, f32) {
    if cover_visible {
        (frame.right() + 12.0, slot.right() - frame.right() - 44.0)
    } else {
        (slot.left(), slot.width() - 44.0)
    }
}

fn queue_row(ui: &Ui, art: &Art, cover: &str, title: &str, slot: Rect, style: QueueRowStyle) -> (Pos2, f32) {
    ui.painter()
        .rect_filled(slot.expand2(vec2(8.0, 0.0)), ROW_RADIUS, veil(0.06 * style.hover));
    let frame = Rect::from_min_size(pos2(slot.left(), slot.center().y - 20.0), Vec2::splat(40.0));
    let (left, width) = queue_row_text(style.cover_visible, slot, frame);
    if style.cover_visible {
        if style.current {
            morph_cover(ui, art, cover, frame, style.shape, Id::new(("playing-cover", "queue-current")));
        } else {
            self::cover(ui, art, cover, frame, style.shape, false);
        }
    }
    label(
        ui,
        pos2(left, slot.center().y - 9.0),
        Align2::LEFT_CENTER,
        title,
        medium(13.5),
        style.ink,
        width,
    );
    (pos2(left, slot.center().y + 9.0), width)
}

fn queue_matches(item: &Item, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty() || item.title.to_lowercase().contains(&query) || item.subtitle.to_lowercase().contains(&query)
}

fn queue_rows(app: &App, ui: &mut Ui, heading: bool, out: &mut Vec<Action>, filter: &str, tint: Color32) -> bool {
    let queue = &app.saved.queue;
    if queue.is_empty() {
        return false;
    }
    let query = filter.trim().to_lowercase();
    let visible: Vec<usize> = (0..queue.len()).filter(|&index| queue_matches(&queue[index], &query)).collect();
    if visible.is_empty() {
        return false;
    }
    let current = app.saved.current.filter(|current| *current < queue.len());
    let upcoming = current.map_or(0, |current| current + 1);
    let drag = query.is_empty();
    if heading {
        eyebrow(ui, "Queue", 0.0);
    }
    let pointer = ui.ctx().pointer_interact_pos();
    let grab = Id::new("queue-grab");
    let rows: Vec<(Rect, Response)> = visible
        .iter()
        .map(|&index| {
            let sense = if drag && index >= upcoming {
                Sense::click_and_drag()
            } else {
                Sense::click()
            };
            ui.allocate_exact_size(vec2(ui.available_width(), QUEUE_ROW), sense)
        })
        .collect();
    if let Some(current) = current
        && let Some(at) = visible.iter().position(|&index| index == current)
    {
        let seen = Id::new(("queue-scrolled", heading));
        let playing = &queue[current].video_id;
        if ui.data(|data| data.get_temp::<String>(seen)).as_ref() != Some(playing) {
            ui.data_mut(|data| data.insert_temp(seen, playing.clone()));
            ui.scroll_to_rect(rows[at].0, Some(Align::TOP));
        }
    }
    let carried = rows.iter().position(|(_, row)| row.dragged() || row.drag_stopped());
    if let (Some((slot, _)), Some(pointer)) = (rows.iter().find(|(_, row)| row.drag_started()), pointer) {
        ui.data_mut(|data| data.insert_temp(grab, pointer.y - slot.top()));
    }
    let held = ui.data(|data| data.get_temp::<f32>(grab)).unwrap_or(QUEUE_ROW / 2.0);
    let moving = carried
        .zip(pointer)
        .filter(|_| drag && upcoming < queue.len() && rows.len() > upcoming)
        .map(|(from, pointer)| {
            let lifted = pointer.y - held;
            let first = rows[upcoming].0.top();
            let over = ((lifted + QUEUE_ROW / 2.0 - first) / QUEUE_ROW).floor().max(0.0) as usize;
            (from, (upcoming + over).min(rows.len() - 1), lifted)
        });
    let glide = if moving.is_some() { 0.12 } else { 0.0 };
    for (row_at, (slot, response)) in rows.iter().enumerate() {
        let index = visible[row_at];
        let item = &queue[index];
        let aside = match moving {
            Some((from, to, _)) if from < row_at && row_at <= to => -QUEUE_ROW,
            Some((from, to, _)) if to <= row_at && row_at < from => QUEUE_ROW,
            _ => 0.0,
        };
        let aside = if motion::suppressed() {
            aside
        } else {
            ui.ctx().animate_value_with_time(response.id.with("aside"), aside, glide)
        };
        let slot = slot.translate(vec2(0.0, aside));
        if moving.is_some_and(|(from, ..)| from == row_at) || !ui.is_rect_visible(slot) {
            continue;
        }
        let hover = hover_of(ui, response);
        let is_current = current == Some(index);
        let mut row = ui.new_child(UiBuilder::new().id_salt(index).max_rect(slot));
        if index < upcoming && !is_current {
            row.set_opacity(0.55);
        }
        if is_current {
            let fill = theme::accent().lerp_to_gamma(tint, 0.28);
            ui.painter()
                .rect_filled(slot.expand2(vec2(8.0, 0.0)), ROW_RADIUS, fill.gamma_multiply(0.14 + 0.08 * hover));
        }
        let ink = if is_current { theme::accent() } else { theme::text() };
        let (below, width) = queue_row(
            &row,
            &app.art,
            app.saved.covers.of(item),
            &item.title,
            slot,
            QueueRowStyle {
                hover,
                ink,
                shape: app.saved.cover_shape,
                current: is_current,
                cover_visible: true,
            },
        );
        byline(&row, out, item, response.id.with("artist"), below, sans(12.5), width);
        describe(response, &item.title);
        if hover > 0.0 && !is_current {
            let close = Rect::from_center_size(pos2(slot.right() - 12.0, slot.center().y), Vec2::splat(28.0));
            let tone = theme::muted().gamma_multiply(hover);
            if icon_button(
                ui,
                close,
                response.id.with("remove"),
                icon::X,
                glyph(13.0),
                tone,
                "Remove from queue",
            )
            .clicked()
            {
                out.push(Action::Remove(index));
            }
        }
        if response.clicked() && !is_current {
            out.push(Action::Jump(index));
        }
    }

    let Some((from, to, lifted)) = moving else { return true };
    let (slot, response) = &rows[from];
    if response.drag_stopped() {
        let gap = if to > from { to + 1 } else { to };
        out.push(Action::Move(from, gap));
        return true;
    }
    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    let lifted = slot.translate(vec2(0.0, lifted - slot.top()));
    let plate = lifted.expand2(vec2(8.0, 0.0));
    let layer = egui::LayerId::new(egui::Order::Tooltip, grab);
    let ghost = ui.new_child(UiBuilder::new().layer_id(layer).max_rect(lifted));
    let shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: shade(0.5),
    };
    ghost.painter().add(shadow.as_shape(plate, ROW_RADIUS));
    ghost.painter().rect_filled(plate, ROW_RADIUS, theme::floating());
    let item = &queue[from];
    let (below, width) = queue_row(
        &ghost,
        &app.art,
        app.saved.covers.of(item),
        &item.title,
        lifted,
        QueueRowStyle {
            hover: 0.0,
            ink: theme::text(),
            shape: app.saved.cover_shape,
            current: false,
            cover_visible: true,
        },
    );
    label(
        &ghost,
        below,
        Align2::LEFT_CENTER,
        &item.subtitle,
        sans(12.5),
        theme::muted(),
        width,
    );
    true
}

#[derive(Clone, Copy, Debug)]
struct StageGeometry {
    record: Rect,
    art: Rect,
    below: f32,
}

fn stage_fit(stage: Rect) -> f32 {
    (stage.width() - 96.0).min(stage.height() - 230.0)
}

fn stage_art_side(stage: Rect, vinyl_visible: bool, album_artwork: bool) -> f32 {
    if !vinyl_visible && !album_artwork {
        return 0.0;
    }
    let fit = stage_fit(stage);
    if vinyl_visible {
        let wanted = (fit * VINYL_RING_RATIO).clamp(0.0, VINYL_RING_MAX);
        (fit - 2.0 * wanted).clamp(120.0, STAGE_ART)
    } else {
        fit.clamp(120.0, STAGE_ART)
    }
}

fn stage_halo(art: Rect, stage: Rect) -> Rect {
    Rect::from_min_max(
        (art.min - vec2(STAGE_HALO_X, STAGE_HALO_Y)).max(stage.min),
        (art.max + vec2(STAGE_HALO_X, STAGE_HALO_Y)).min(stage.max),
    )
}

fn stage_lyric_area(stage: Rect, art: Rect) -> Option<(Rect, bool)> {
    if art.width() <= 0.0 {
        return None;
    }
    let left = art.right() + 32.0;
    let right = stage.right() - 32.0;
    if right - left >= 140.0 {
        let outside = Rect::from_min_max(pos2(left, art.top() + 24.0), pos2(right, art.top() + 112.0));
        return Some((outside, false));
    }
    let width = art.width() - 32.0;
    if width < 200.0 {
        return None;
    }
    let bottom = art.bottom() - 16.0;
    let over = Rect::from_min_max(pos2(art.left() + 16.0, bottom - 88.0), pos2(art.right() - 16.0, bottom));
    Some((over, true))
}

fn stage_lyric_excerpt(app: &App, ui: &Ui, area: Rect, over_cover: bool) {
    let position = app.player.position_ms();
    let Some(Words::Ready(lyrics)) = app.lyrics.as_ref().map(|(_, words)| words) else {
        return;
    };
    let Some(index) = lyric_index(lyrics, position) else {
        return;
    };
    let Some((_, text)) = lyrics.lines.get(index) else {
        return;
    };
    if text.is_empty() {
        return;
    }
    if over_cover {
        ui.painter()
            .rect_filled(area.expand2(vec2(10.0, 6.0)), expressive::RADIUS_MD, shade(0.62));
    }
    let galley = fit(ui, text, bold(expressive::typography::TITLE_LARGE), theme::text(), area.width(), 2);
    ui.painter().galley(area.min, galley, theme::text());
    ui.painter().rect_filled(
        Rect::from_min_size(area.min - vec2(12.0, 4.0), vec2(3.0, area.height())),
        2.0,
        theme::accent(),
    );
}

fn stage_geometry(stage: Rect, title_height: f32, artist_height: f32, vinyl_visible: bool, album_artwork: bool) -> StageGeometry {
    let art_side = stage_art_side(stage, vinyl_visible, album_artwork);
    if art_side <= 0.0 {
        let block = title_height + 8.0 + artist_height;
        let top = (stage.center().y - block / 2.0).max(stage.top() + 56.0);
        return StageGeometry {
            record: Rect::NOTHING,
            art: Rect::NOTHING,
            below: top,
        };
    }
    let fit = stage_fit(stage);
    let record_side = if vinyl_visible {
        let ring = ((fit - art_side) * 0.5).clamp(0.0, VINYL_RING_MAX);
        art_side + 2.0 * ring
    } else {
        0.0
    };
    let block = art_side.max(record_side) + 30.0 + title_height + 8.0 + artist_height;
    let top = (stage.center().y - block / 2.0).max(stage.top() + 56.0);
    if vinyl_visible {
        let record = Rect::from_min_size(pos2(stage.center().x - record_side / 2.0, top), Vec2::splat(record_side));
        StageGeometry {
            record,
            art: record.shrink((record_side - art_side) * 0.5),
            below: record.bottom() + 30.0,
        }
    } else {
        let art = Rect::from_min_size(pos2(stage.center().x - art_side / 2.0, top), Vec2::splat(art_side));
        StageGeometry {
            record: Rect::NOTHING,
            art,
            below: art.bottom() + 30.0,
        }
    }
}

fn now_playing(app: &App, ui: &mut Ui, out: &mut Vec<Action>, stage_tint: Color32, waves: Waves) -> Color32 {
    let area = ui.max_rect();
    let Some(item) = app.now_playing() else { return theme::panel() };
    let shown = entrance(ui, Id::new("now-playing"));
    ui.set_opacity(shown);
    let cover = app.saved.covers.of(item);
    let focus = Id::new("stage-focus");
    let focused = ui.ctx().data(|data| data.get_temp::<bool>(focus).unwrap_or(false));
    let column = (area.width() * 0.32).clamp(320.0, 420.0);
    let stage = if focused {
        area.shrink2(vec2(24.0, 24.0))
    } else {
        Rect::from_min_max(area.min, pos2(area.right() - column - 24.0, area.bottom()))
    };
    let spectrum = spectrum_layout(stage, area, focused, app.saved.spectrum_visible, app.saved.spectrum_position);
    let mut glow = dimmed(stage_tint, STAGE_LUMINANCE);
    match app.art.get(ui.ctx(), cover, 1.0) {
        Some(blur) => {
            let fill = Rect::from_center_size(area.center(), Vec2::splat(area.width().max(area.height())));
            let dark = Color32::from_gray(STAGE_BLUR);
            egui::Image::from_texture((blur.id, fill.size())).tint(dark).paint_at(ui, fill);
            wash(ui.painter(), area, Color32::TRANSPARENT, theme::panel());
            if app.saved.dynamic_colors {
                let scale = |channel: u8| (channel as u16 * STAGE_BLUR as u16 / 255) as u8;
                glow = Color32::from_rgb(scale(blur.tint.r()), scale(blur.tint.g()), scale(blur.tint.b()));
            }
        }
        None => wash(ui.painter(), area, glow, theme::panel()),
    }
    let top_seam = Rect::from_min_max(pos2(area.left(), area.top()), pos2(area.right(), area.top() + WAVE_HEIGHT));
    wave_seam(ui, top_seam, translucent(glow, 0.16), waves.stage, waves.phase, waves.level);

    let close = Rect::from_center_size(area.min + vec2(44.0, 42.0), Vec2::splat(38.0));
    if icon_button(
        ui,
        close,
        Id::new("stage-close"),
        icon::CARET_DOWN,
        glyph(19.0),
        theme::muted(),
        "Collapse",
    )
    .clicked()
    {
        out.push(Action::Expand(false));
    }
    let focus_slot = Rect::from_center_size(area.min + vec2(90.0, 42.0), Vec2::splat(38.0));
    if icon_button(
        ui,
        focus_slot,
        focus,
        icon::ARROWS_OUT_SIMPLE,
        glyph(19.0),
        theme::muted(),
        if focused { "Show the side panel" } else { "Focus on the song" },
    )
    .clicked()
    {
        ui.ctx().data_mut(|data| data.insert_temp(focus, !focused));
    }

    let centered = |text: &str, font: FontId, color: Color32, rows: usize| {
        let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
        job.halign = Align::Center;
        job.wrap = TextWrapping {
            max_width: (stage.width() - 64.0).min(stage_fit(stage).clamp(120.0, STAGE_ART).max(440.0)),
            max_rows: rows,
            break_anywhere: false,
            overflow_character: Some('…'),
        };
        ui.painter().layout_job(job)
    };
    let size = match item.title.chars().count() {
        0..=18 => 54.0,
        19..=40 => 42.0,
        _ => 34.0,
    };
    let title = centered(&item.title, display(size), theme::text(), 2);
    let artist = centered(&item.subtitle, sans(16.0), theme::muted(), 1);
    let geometry = stage_geometry(
        stage,
        title.size().y,
        artist.size().y,
        app.saved.vinyl_visible,
        app.saved.album_artwork,
    );
    if geometry.art.width() > 0.0 {
        let halo = stage_halo(geometry.art, stage);
        let strength = waves.stage.clamp(0.0, 1.0) * (0.72 + 0.28 * waves.level.clamp(0.0, 1.0));
        let painter = ui.painter().with_clip_rect(stage);
        painter.rect_filled(
            halo.expand(STAGE_HALO_SPREAD),
            expressive::RADIUS_XXL,
            translucent(glow, 0.05 * strength),
        );
        painter.rect_filled(halo, expressive::RADIUS_XXL, translucent(glow, 0.12 * strength));
    }
    if app.saved.vinyl_visible {
        let shadow = Shadow {
            offset: [0, 22],
            blur: 56,
            spread: 0,
            color: shade(0.45),
        };
        ui.painter().add(shadow.as_shape(geometry.record, geometry.record.width() * 0.5));
        let phase = app.vinyl_phase();
        draw_vinyl(ui.painter(), geometry.record, phase, glow);
        vinyl_label(ui, &app.art, cover, geometry.art, phase);
    } else if app.saved.album_artwork {
        self::cover(ui, &app.art, cover, geometry.art, app.saved.cover_shape, false);
    }
    if app.saved.mini_lyrics
        && app.saved.mini_lyrics_position == MiniLyricsPosition::Stage
        && !app.saved.lyrics_open
        && let Some((area, over_cover)) = stage_lyric_area(stage, geometry.art)
    {
        stage_lyric_excerpt(app, ui, area, over_cover);
    }
    let below = geometry.below;
    let lower = below + title.size().y + 8.0;
    ui.painter().galley(pos2(stage.center().x, below), title, theme::text());
    let origin = pos2(stage.center().x, lower);
    ui.painter().galley(origin, artist.clone(), theme::muted());
    artist_links(ui, out, item, Id::new("stage-artist"), origin, &artist, &item.subtitle);

    if let Some(card) = spectrum.card {
        ui.painter().rect_filled(card, 18.0, shade(0.24));
        wash(ui.painter(), card, translucent(glow, 0.1), Color32::TRANSPARENT);
        let lyrics = app.saved.lyrics_open;
        let mut at = card.min + vec2(14.0, 14.0);
        for (text, shows_lyrics) in [("Queue", false), ("Lyrics", true)] {
            let tab = tab(ui, at, text, lyrics == shows_lyrics);
            if tab.clicked() {
                out.push(Action::ShowLyrics(shows_lyrics));
            }
            at.x = tab.rect.right() + 6.0;
        }
        let body = Rect::from_min_max(pos2(card.left(), card.top() + 56.0), card.max);
        let card_seam = Rect::from_min_max(pos2(card.left(), body.top()), pos2(card.right(), body.top() + WAVE_HEIGHT));
        wave_seam(ui, card_seam, translucent(glow, 0.2), waves.card, waves.phase, waves.level);
        let margin = Margin {
            left: 20,
            right: 20,
            top: 6,
            bottom: 14,
        };
        let mut list = ui.new_child(UiBuilder::new().id_salt("stage-card").max_rect(body));
        egui::ScrollArea::vertical()
            .id_salt(lyrics)
            .auto_shrink(false)
            .show(&mut list, |ui| {
                Frame::new().inner_margin(margin).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let filter = if lyrics {
                        String::new()
                    } else {
                        queue_toolbar(ui, app.saved.queue.len(), glow)
                    };
                    if lyrics {
                        lyrics_view(app, ui, out, glow);
                    } else if !queue_rows(app, ui, false, out, &filter, glow) {
                        if filter.is_empty() {
                            message(ui, icon::QUEUE, "Nothing queued", "Songs you add line up here.");
                        } else {
                            message(ui, icon::MAGNIFYING_GLASS, "No matching songs", "Try a different filter.");
                        }
                    }
                });
            });
    }
    if app.saved.spectrum_visible {
        spectrum_bars(ui, spectrum.strip, app.spectrum_bands(), stage_tint, app.spectrum_opacity());
    }
    theme::panel().lerp_to_gamma(glow, shown)
}

fn queue_click_actions(expanded: bool) -> Vec<Action> {
    if expanded {
        vec![Action::ShowLyrics(false)]
    } else {
        vec![Action::ToggleQueue]
    }
}

fn queue_active(expanded: bool, lyrics_open: bool, queue_open: bool) -> bool {
    if expanded { !lyrics_open } else { queue_open }
}

fn lyrics_active(expanded: bool, lyrics_open: bool) -> bool {
    expanded && lyrics_open
}

fn player_bar(app: &App, ui: &mut Ui, out: &mut Vec<Action>, stage: Color32, waves: Waves) -> Scrub {
    let bar = ui.max_rect();
    let mid = bar.center().y + 3.0;
    let duration = app.player.duration_ms();
    let item = app.now_playing();
    wash(ui.painter(), bar, theme::panel(), theme::panel().lerp_to_gamma(stage, BAR_MOOD_MIX));
    let backdrop = ui.interact(bar, Id::new("bar-backdrop"), Sense::click());
    if backdrop.clicked() && item.is_some() {
        out.push(Action::Expand(!app.expanded));
    }

    let zone = Rect::from_min_size(bar.min, vec2(bar.width(), 12.0));
    let sense = if duration > 0 { Sense::click_and_drag() } else { Sense::hover() };
    let scrubber = ui.interact(zone, Id::new("scrubber"), sense);
    if duration > 0 {
        point_at(&scrubber);
    }
    let fraction_at = |pointer: Pos2| ((pointer.x - bar.left()) / bar.width()).clamp(0.0, 1.0);
    let pointed = scrubber.interact_pointer_pos().map(fraction_at);
    let aimed = pointed.or(scrubber.hover_pos().map(fraction_at)).filter(|_| duration > 0);
    let mut position = app.player.position_ms().min(duration);
    if let (true, Some(fraction)) = (scrubber.dragged() || scrubber.is_pointer_button_down_on(), pointed) {
        position = (fraction * duration as f32) as u64;
    }
    if let (true, Some(fraction)) = (scrubber.clicked() || scrubber.drag_stopped(), pointed) {
        out.push(Action::Seek((fraction * duration as f32) as u64));
    }
    let scrub = Scrub {
        bar,
        played: if duration > 0 { position as f32 / duration as f32 } else { 0.0 },
        buffered: if item.is_some() { app.player.buffered() } else { 0.0 },
        hover: animated_bool(ui.ctx(), scrubber.id, scrubber.hovered() || scrubber.dragged(), HOVER_TIME),
        aim: aimed.map(|fraction| (fraction, (fraction * duration as f32) as u64)),
        tint: if item.is_some() { stage } else { theme::primary() },
        wave: wave_surface(waves.bar, waves.level, waves.phase),
        phase: waves.phase,
    };

    match item {
        Some(item) => {
            let art = Rect::from_min_size(pos2(bar.left() + 18.0, mid - BAR_ART / 2.0), Vec2::splat(BAR_ART));
            morph_cover(
                ui,
                &app.art,
                app.saved.covers.of(item),
                art,
                app.saved.cover_shape,
                Id::new(("playing-cover", "bar")),
            );
            let left = art.right() + 14.0;
            let width = (bar.center().x - 170.0 - left - 78.0).max(60.0);
            let title = label(
                ui,
                pos2(left, mid - 10.0),
                Align2::LEFT_CENTER,
                &item.title,
                medium(14.0),
                theme::text(),
                width,
            );
            let reach = left + fit(ui, &item.subtitle, sans(12.5), theme::muted(), width, 1).size().x;
            let zone = Rect::from_min_max(art.min, pos2(title.right().max(reach), art.bottom()));
            let open = ui.interact(zone, Id::new("bar-now-playing"), Sense::click());
            let lift = hover_of(ui, &open);
            let symbol = if app.expanded { icon::CARET_DOWN } else { icon::CARET_UP };
            ui.painter().rect_filled(art, 6.0, shade(0.55 * lift));
            ui.painter().text(
                art.center(),
                Align2::CENTER_CENTER,
                symbol,
                glyph(20.0),
                theme::text().gamma_multiply(lift),
            );
            describe(&open, "Now playing");
            if open.clicked() {
                out.push(Action::Expand(!app.expanded));
            }
            let below = pos2(left, mid + 10.0);
            let artist = byline(ui, out, item, Id::new("bar-artist"), below, sans(12.5), width);
            let liked = app.saved.liked.iter().any(|liked| liked.video_id == item.video_id);
            let slot = Rect::from_center_size(pos2(title.right().max(artist.right()) + 26.0, mid), Vec2::splat(34.0));
            let (font, color, hint) = if liked {
                (solid(17.0), theme::accent(), "Remove from Liked songs")
            } else {
                (glyph(17.0), theme::muted(), "Add to Liked songs")
            };
            if icon_button(ui, slot, Id::new("bar-like"), icon::HEART, font, color, hint).clicked() {
                out.push(Action::Like(item.clone()));
            }
            let share = Rect::from_center_size(pos2(slot.center().x + 34.0, mid), Vec2::splat(34.0));
            if icon_button(
                ui,
                share,
                Id::new("bar-share"),
                icon::SHARE_NETWORK,
                glyph(16.0),
                theme::muted(),
                "Copy playback URL",
            )
            .clicked()
            {
                out.push(Action::Share(item.clone()));
            }
        }
        None => {
            let art = Rect::from_min_size(pos2(bar.left() + 18.0, mid - BAR_ART / 2.0), Vec2::splat(BAR_ART));
            ui.painter().rect_filled(art, 6.0, veil(0.05));
            ui.painter()
                .text(art.center(), Align2::CENTER_CENTER, icon::VINYL_RECORD, glyph(22.0), theme::faint());
            label(
                ui,
                pos2(art.right() + 14.0, mid),
                Align2::LEFT_CENTER,
                "Nothing playing",
                sans(13.5),
                theme::description_on(theme::panel()),
                200.0,
            );
        }
    }

    let center = pos2(bar.center().x, mid);
    let active = item.is_some();
    let play = Rect::from_center_size(center, Vec2::splat(42.0));
    let toggle = ui.interact(play, Id::new("bar-play"), Sense::click());
    let lift = expressive::spring(
        ui.ctx(),
        toggle.id.with("fab"),
        if toggle.hovered() { 1.0 } else { 0.0 },
        expressive::EMPHASIZED_SPATIAL,
    );
    let pressed = expressive::spring(
        ui.ctx(),
        toggle.id.with("press"),
        if toggle.is_pointer_button_down_on() { 1.0 } else { 0.0 },
        expressive::EMPHASIZED_SPATIAL,
    );
    let fab = Rect::from_center_size(center, Vec2::splat(40.0 + 6.0 * lift - 2.0 * pressed));
    ui.painter().add(expressive::morph(
        Glyph::Circle,
        Glyph::Puffy,
        pressed,
        fab,
        if active {
            theme::primary_container()
        } else {
            theme::surface_variant()
        },
        Stroke::NONE,
    ));
    let failed = app.player.failed() && !app.player.loading();
    if app.player.loading() {
        egui::Spinner::new()
            .color(if active { theme::on_primary_container() } else { theme::outline() })
            .paint_at(ui, Rect::from_center_size(center, Vec2::splat(18.0)));
    } else {
        let tone = if active { theme::on_primary_container() } else { theme::outline() };
        if failed {
            ui.painter()
                .text(center, Align2::CENTER_CENTER, icon::ARROW_CLOCKWISE, solid(19.0), tone);
        } else {
            let playing = animated_bool(ui.ctx(), toggle.id.with("symbol"), app.playing(), 0.15);
            if playing > 0.01 {
                ui.painter().text(
                    center,
                    Align2::CENTER_CENTER,
                    icon::PAUSE,
                    solid(19.0),
                    theme::translucent(tone, playing),
                );
            }
            if playing < 0.99 {
                ui.painter().text(
                    center,
                    Align2::CENTER_CENTER,
                    icon::PLAY,
                    solid(19.0),
                    theme::translucent(tone, 1.0 - playing),
                );
            }
        }
    }
    let name = if failed {
        "Could not play. Try again"
    } else if app.playing() {
        "Pause"
    } else {
        "Play"
    };
    describe(&toggle, name);
    if toggle.on_hover_text(name).clicked() {
        out.push(Action::Toggle);
    }
    let around = |offset: f32, size: f32| Rect::from_center_size(center + vec2(offset, 0.0), Vec2::splat(size));
    let tone = if active { theme::text() } else { theme::muted() };
    if icon_button(
        ui,
        around(-56.0, 36.0),
        Id::new("bar-previous"),
        icon::SKIP_BACK,
        solid(18.0),
        tone,
        "Previous",
    )
    .clicked()
    {
        out.push(Action::Previous);
    }
    if icon_button(
        ui,
        around(56.0, 36.0),
        Id::new("bar-next"),
        icon::SKIP_FORWARD,
        solid(18.0),
        tone,
        "Next",
    )
    .clicked()
    {
        out.push(Action::Next);
    }
    let shuffle = if app.saved.shuffle { theme::accent() } else { theme::muted() };
    if icon_button(
        ui,
        around(-104.0, 34.0),
        Id::new("bar-shuffle"),
        icon::SHUFFLE,
        glyph(18.0),
        shuffle,
        "Shuffle",
    )
    .clicked()
    {
        out.push(Action::ToggleShuffle);
    }
    let (symbol, repeat, hint) = match app.saved.repeat {
        Repeat::Off => (icon::REPEAT, theme::muted(), "Repeat"),
        Repeat::All => (icon::REPEAT, theme::accent(), "Repeat one"),
        Repeat::One => (icon::REPEAT_ONCE, theme::accent(), "Stop repeating"),
    };
    if icon_button(ui, around(104.0, 34.0), Id::new("bar-repeat"), symbol, glyph(18.0), repeat, hint).clicked() {
        out.push(Action::CycleRepeat);
    }

    let mut right = bar.right() - 22.0;
    let volume = app.saved.volume;
    let volume_width = 58.0;
    let track = Rect::from_min_max(pos2(right - volume_width, mid - 8.0), pos2(right, mid + 8.0));
    let slider = ui.interact(track, Id::new("bar-volume"), Sense::click_and_drag());
    point_at(&slider);
    let grip = animated_bool(ui.ctx(), slider.id, slider.hovered() || slider.dragged(), HOVER_TIME);
    if let (true, Some(pointer)) = (
        slider.dragged() || slider.is_pointer_button_down_on(),
        slider.interact_pointer_pos(),
    ) {
        out.push(Action::Volume((pointer.x - track.left()) / track.width()));
    }
    let wheel = ui.input(|input| input.smooth_scroll_delta.y);
    if slider.hovered() && wheel != 0.0 {
        out.push(Action::Volume(volume + wheel * 0.002));
    }
    let line = Rect::from_center_size(track.center(), vec2(track.width(), 4.0));
    let level = Rect::from_min_size(line.min, vec2(line.width() * volume, 4.0));
    ui.painter().rect_filled(line, line.height() / 2.0, theme::outline_variant());
    ui.painter().rect_filled(level, level.height() / 2.0, theme::primary());
    ui.painter()
        .circle_filled(pos2(level.right(), mid), 6.0 * grip, theme::on_primary());
    slider.widget_info(|| WidgetInfo::slider(true, volume as f64, "Volume"));
    if icon_button(
        ui,
        Rect::from_center_size(pos2(right - volume_width - 22.0, mid), Vec2::splat(34.0)),
        Id::new("bar-stop"),
        icon::X,
        glyph(18.0),
        theme::muted(),
        "Stop",
    )
    .clicked()
    {
        out.push(Action::Stop);
    }
    right -= 96.0 + 22.0;

    let symbol = if volume == 0.0 {
        icon::SPEAKER_X
    } else if volume < 0.5 {
        icon::SPEAKER_LOW
    } else {
        icon::SPEAKER_HIGH
    };
    let memory = Id::new("volume-before-mute");
    if icon_button(
        ui,
        Rect::from_center_size(pos2(right, mid), Vec2::splat(34.0)),
        Id::new("bar-mute"),
        symbol,
        glyph(18.0),
        theme::muted(),
        "Mute",
    )
    .clicked()
    {
        let restored = ui.data(|data| data.get_temp::<f32>(memory)).unwrap_or(0.8);
        ui.data_mut(|data| data.insert_temp(memory, if volume > 0.0 { volume } else { 0.8 }));
        out.push(Action::Volume(if volume > 0.0 { 0.0 } else { restored }));
    }
    right -= 38.0;
    let queue = if queue_active(app.expanded, app.saved.lyrics_open, app.saved.queue_open) {
        theme::accent()
    } else {
        theme::muted()
    };
    if icon_button(
        ui,
        Rect::from_center_size(pos2(right, mid), Vec2::splat(34.0)),
        Id::new("bar-queue"),
        icon::QUEUE,
        glyph(18.0),
        queue,
        "Queue",
    )
    .clicked()
    {
        out.extend(queue_click_actions(app.expanded));
    }
    right -= 38.0;
    let singing = lyrics_active(app.expanded, app.saved.lyrics_open);
    if icon_button(
        ui,
        Rect::from_center_size(pos2(right, mid), Vec2::splat(34.0)),
        Id::new("bar-lyrics"),
        icon::SUBTITLES,
        glyph(18.0),
        if singing { theme::accent() } else { theme::muted() },
        "Lyrics",
    )
    .clicked()
    {
        out.push(Action::ShowLyrics(true));
        out.push(Action::Expand(!singing));
    }
    right -= 34.0;
    if duration > 0 {
        let time = format!("{}  /  {}", clock(position), clock(duration));
        label(ui, pos2(right, mid), Align2::RIGHT_CENTER, &time, sans(12.5), theme::muted(), 140.0);
    }
    scrub
}

fn paint_scrubber(ctx: &egui::Context, scrub: &Scrub) {
    let painter = ctx.layer_painter(egui::LayerId::background());
    let height = 2.0 + 2.0 * scrub.hover;
    let span = |fraction: f32| Rect::from_min_size(scrub.bar.min - vec2(0.0, height / 2.0), vec2(scrub.bar.width() * fraction, height));
    let played = theme::primary().lerp_to_gamma(scrub.tint, 0.35);
    painter.rect_filled(span(1.0), 0.0, theme::outline_variant());
    painter.rect_filled(span(scrub.buffered), 0.0, theme::outline());
    let seam = Rect::from_min_max(
        pos2(scrub.bar.left(), scrub.bar.top() - WAVE_HEIGHT),
        pos2(scrub.bar.right(), scrub.bar.top()),
    );
    wave_band(&painter, seam, translucent(scrub.tint, 0.18), scrub.wave, scrub.phase);
    painter.add(wave_strip(span(scrub.played), played, scrub.hover * 1.6));
    painter.circle_filled(
        pos2(span(scrub.played).right(), scrub.bar.top()),
        6.0 * scrub.hover,
        theme::on_primary(),
    );

    let Some((fraction, ms)) = scrub.aim else { return };
    let mut painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("scrub-time")));
    painter.set_opacity(scrub.hover);
    let text = painter.layout_no_wrap(clock(ms), medium(12.5), theme::text());
    let size = text.size() + vec2(20.0, 12.0);
    let reach = (scrub.bar.width() - size.x) / 2.0 - 8.0;
    let x = scrub.bar.center().x + (scrub.bar.width() * (fraction - 0.5)).clamp(-reach, reach);
    let bubble = Rect::from_center_size(pos2(x, scrub.bar.top() - 14.0 - size.y / 2.0), size);
    painter.rect(bubble, 9.0, theme::floating(), Stroke::new(1.0_f32, veil(0.1)), StrokeKind::Inside);
    painter.galley(bubble.center() - text.size() / 2.0, text, theme::text());
}

fn notice(app: &App, ctx: &egui::Context, out: &mut Vec<Action>) {
    let Some(notice) = &app.notice else { return };
    egui::Area::new(Id::new("notice"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -(BAR_HEIGHT + 22.0)))
        .interactable(notice.action.is_some())
        .show(ctx, |ui| {
            let text = fit(ui, &notice.text, medium(13.5), theme::panel(), 420.0, 2);
            let button = notice
                .action
                .as_ref()
                .map(|(name, _)| fit(ui, name, bold(13.0), theme::text(), 160.0, 1));
            let button_width = button.as_ref().map_or(0.0, |name| name.size().x + 28.0 + 14.0);
            let height = (text.size().y + 24.0).max(44.0);
            let (toast, _) = ui.allocate_exact_size(vec2(20.0 + text.size().x + button_width + 20.0, height), Sense::hover());
            ui.painter().rect_filled(toast, 22.0, theme::text());
            ui.painter().galley(
                pos2(toast.left() + 20.0, toast.center().y - text.size().y / 2.0),
                text,
                theme::panel(),
            );
            let (Some(name), Some((hint, action))) = (button, &notice.action) else {
                return;
            };
            let slot = Rect::from_min_max(
                pos2(toast.right() - 8.0 - name.size().x - 28.0, toast.center().y - 15.0),
                pos2(toast.right() - 8.0, toast.center().y + 15.0),
            );
            let response = ui.interact(slot, Id::new("notice-action"), Sense::click());
            let hover = hover_of(ui, &response);
            ui.painter()
                .rect_filled(slot, 15.0, theme::panel().lerp_to_gamma(theme::accent(), hover));
            let ink = theme::text().lerp_to_gamma(theme::on_accent(), hover);
            ui.painter()
                .galley_with_override_text_color(slot.center() - name.size() / 2.0, name, ink);
            describe(&response, hint);
            if response.clicked() {
                out.push(action.clone());
            }
        });
}

fn notes_bullets(ui: &mut Ui, notes: &[String]) {
    for note in notes {
        ui.horizontal(|ui| {
            ui.add_space(2.0);
            let (dot, _) = ui.allocate_exact_size(vec2(14.0, 18.0), Sense::hover());
            ui.painter()
                .circle_filled(pos2(dot.left() + 4.0, dot.center().y), 3.0, theme::primary());
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 8.0).max(120.0));
                ui.label(RichText::new(note).font(sans(14.0)).color(theme::text()).line_height(Some(22.0)));
            });
        });
        ui.add_space(8.0);
    }
}

fn release_notes(app: &App, ctx: &egui::Context, out: &mut Vec<Action>) {
    if !app.notes_open {
        return;
    }
    let frame = Frame::new()
        .fill(theme::panel())
        .stroke(Stroke::new(1.0_f32, theme::translucent(theme::glass_stroke(), 0.45)))
        .corner_radius(expressive::RADIUS_XL)
        .inner_margin(Margin::same(24));
    let modal = egui::Modal::new(Id::new("release-notes-modal"))
        .frame(frame)
        .backdrop_color(shade(0.45))
        .show(ctx, |ui| {
            let width = 560.0_f32.min(ui.available_width().max(320.0));
            ui.set_width(width);
            ui.set_max_height((ui.ctx().content_rect().height() * 0.72).max(280.0));
            let (head, _) = ui.allocate_exact_size(vec2(width, 36.0), Sense::hover());
            label(
                ui,
                head.left_center(),
                Align2::LEFT_CENTER,
                &format!("What's new in {VERSION}"),
                bold(22.0),
                theme::text(),
                width - 44.0,
            );
            let close_slot = Rect::from_center_size(pos2(head.right() - 16.0, head.center().y), Vec2::splat(32.0));
            if icon_button(
                ui,
                close_slot,
                Id::new("release-notes-close"),
                icon::X,
                glyph(15.0),
                theme::muted(),
                "Close",
            )
            .clicked()
            {
                out.push(Action::CloseNotes);
            }
            ui.add_space(8.0);
            ui.label(
                RichText::new("Release highlights for the current build.")
                    .font(sans(13.5))
                    .color(theme::muted()),
            );
            ui.add_space(12.0);
            egui::ScrollArea::vertical()
                .id_salt("release-notes-scroll")
                .auto_shrink([false, false])
                .max_height(ui.available_height().max(120.0))
                .show(ui, |ui| {
                    if app.notes.is_empty() && app.history_notes.is_empty() {
                        paragraph(ui, "No release notes available for this build.", sans(14.0), theme::muted(), 3);
                    } else {
                        notes_bullets(ui, &app.notes);
                        if !app.history_notes.is_empty() {
                            ui.separator();
                            ui.add_space(12.0);
                            ui.label(
                                RichText::new("From the original Tubefast project")
                                    .font(bold(16.0))
                                    .color(theme::text()),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new("Highlights from earlier Tubefast releases, kept for reference.")
                                    .font(sans(13.5))
                                    .color(theme::muted()),
                            );
                            ui.add_space(12.0);
                            notes_bullets(ui, &app.history_notes);
                        }
                    }
                });
        });
    if modal.should_close() {
        out.push(Action::CloseNotes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_surface_wave_settles_flat_and_reverses_on_overshoot() {
        assert_eq!(wave_amplitude(0.0), WAVE_AMPLITUDE);
        assert_eq!(wave_amplitude(1.0), 0.0);
        assert!(wave_amplitude(1.4) < 0.0);
    }

    #[test]
    fn a_surface_wave_stays_inside_its_strip() {
        let strip = Rect::from_min_size(pos2(10.0, 20.0), vec2(120.0, WAVE_HEIGHT));
        let points = wave_points(strip, WAVE_AMPLITUDE, 0.0);
        assert_eq!(points.len() % 2, 0);
        assert!(points.iter().all(|point| point.x >= strip.left()
            && point.x <= strip.right()
            && point.y >= strip.top() - WAVE_AMPLITUDE
            && point.y <= strip.bottom()));
    }

    #[test]
    fn a_playing_wave_breathes_without_leaving_its_strip() {
        for step in 0..16 {
            let phase = step as f32 * std::f32::consts::TAU / 16.0;
            let amplitude = wave_surface(0.0, 1.0, phase);
            assert!(amplitude > 0.0 && amplitude <= WAVE_BREATH_BASE + WAVE_BREATH_RANGE);
        }
        assert_eq!(wave_surface(0.0, 0.0, 1.2), 0.0);
        assert_eq!(wave_surface(WAVE_AMPLITUDE, 1.0, 0.0), WAVE_AMPLITUDE);
    }

    #[test]
    fn a_wave_keeps_its_second_harmonic_inside_the_clip() {
        let strip = Rect::from_min_size(pos2(10.0, 20.0), vec2(120.0, WAVE_HEIGHT));
        for step in 0..16 {
            let phase = step as f32 * std::f32::consts::TAU / 16.0;
            let points = wave_points(strip, WAVE_AMPLITUDE, phase);
            assert!(
                points
                    .iter()
                    .all(|point| point.y >= strip.top() - WAVE_AMPLITUDE && point.y <= strip.bottom())
            );
        }
    }

    #[test]
    fn queue_click_switches_the_card_while_expanded_and_toggles_the_panel_outside() {
        assert!(matches!(queue_click_actions(true).as_slice(), [Action::ShowLyrics(false)]));
        assert!(matches!(queue_click_actions(false).as_slice(), [Action::ToggleQueue]));
    }

    #[test]
    fn navigation_icons_follow_the_view_that_is_actually_visible() {
        assert!(queue_active(false, true, true));
        assert!(!lyrics_active(false, true));

        assert!(!queue_active(true, true, true));
        assert!(lyrics_active(true, true));

        assert!(queue_active(true, false, false));
        assert!(!lyrics_active(true, false));

        assert!(!queue_active(false, false, false));
        assert!(!lyrics_active(false, false));
    }

    #[test]
    fn a_current_song_keeps_the_cover_palette_while_loading_or_paused() {
        let tint = Color32::from_rgb(0x33, 0x66, 0x99);
        assert_eq!(palette_request(true, Some(tint)), theme::Request::Cover(tint));
        assert_eq!(palette_request(true, None), theme::Request::Keep);
        assert_eq!(palette_request(false, Some(tint)), theme::Request::Wallpaper);
        assert_eq!(palette_request(false, None), theme::Request::Wallpaper);
    }

    #[test]
    fn dynamic_colors_off_ignores_every_cover_tint() {
        let tint = Color32::from_rgb(0x33, 0x66, 0x99);
        let ctx = egui::Context::default();
        install(&ctx);
        assert_eq!(cover_palette_tint(false, Some(tint)), None);
        assert_eq!(stage_color(false, true, &ctx, Some(tint)), theme::panel());
        assert_eq!(stage_color(false, false, &ctx, Some(tint)), theme::panel());
    }

    #[test]
    fn hiding_overlay_covers_shifts_the_row_text_left() {
        let slot = Rect::from_min_size(pos2(12.0, 40.0), vec2(300.0, 48.0));
        let frame = Rect::from_min_size(pos2(slot.left(), slot.center().y - 20.0), Vec2::splat(40.0));
        let (shown_left, shown_width) = queue_row_text(true, slot, frame);
        let (hidden_left, hidden_width) = queue_row_text(false, slot, frame);
        assert!(hidden_left < shown_left);
        assert!(hidden_width > shown_width);
        assert_eq!(hidden_left, slot.left());
    }

    #[test]
    fn a_nav_indicator_uses_the_same_radius_on_both_axes() {
        assert_eq!(nav_indicator_radius(34.0, 1.0), 17.0);
        assert_eq!(nav_indicator_radius(34.0, 0.0), expressive::RADIUS_LG);
        assert_eq!(nav_indicator_radius(34.0, 1.4), 17.0);
        assert_eq!(nav_indicator_radius(34.0, -0.2), expressive::RADIUS_LG);
        assert!(nav_indicator_radius(34.0, 0.5) <= 17.0);
    }

    #[test]
    fn the_overlay_shrinks_with_what_it_hides() {
        let full = overlay_height(OVERLAY_ROWS, true);
        let no_controls = overlay_height(OVERLAY_ROWS, false);
        let no_queue = overlay_height(0, true);
        let compact = overlay_height(0, false);
        assert!(compact < no_controls && compact < no_queue);
        assert!(no_controls < full && no_queue < full);
        assert_eq!(compact, overlay_base_height(false));
    }

    #[test]
    fn queue_filter_matches_titles_and_artists_without_regard_to_case() {
        let item = Item {
            title: "Zebra Song".to_owned(),
            subtitle: "Ana".to_owned(),
            ..Item::default()
        };
        assert!(queue_matches(&item, ""));
        assert!(queue_matches(&item, "zebra"));
        assert!(queue_matches(&item, "ANA"));
        assert!(!queue_matches(&item, "missing"));
    }

    #[test]
    fn links_only_the_album_name_at_the_end_of_the_extra_column() {
        assert_eq!(album_span("458M plays • Ölürüm Sana", 24), Some(13..24));
        assert_eq!(album_span("Adımı Kalbine Yaz", 17), Some(0..17));
        assert_eq!(album_span("458M plays • Ölürüm Sana", 18), Some(13..17));
        assert_eq!(album_span("458M plays • Ölürüm Sana", 13), None);
        assert_eq!(album_span("458M plays • Ölürüm Sana", 8), None);
        assert_eq!(album_span("", 0), None);
    }

    #[test]
    fn links_each_artist_name_to_its_own_page() {
        let credit = |name: &str, id: &str| (name.to_owned(), id.to_owned());
        let mut song = Item {
            subtitle: "Çağrı Sinci, Şehinşah & Çağrı Sinci Jr • 4.9M plays".to_owned(),
            artists: vec![
                credit("Çağrı Sinci", "UC1"),
                credit("Şehinşah", "UC2"),
                credit("Çağrı Sinci Jr", "UC3"),
            ],
            ..Item::default()
        };
        let line = song.subtitle.clone();
        assert_eq!(artist_spans(&song, &line), [(0..11, "UC1"), (13..21, "UC2"), (24..38, "UC3")]);

        song.artists = vec![credit("Çağrı Sinci Jr", "UC3"), credit("Şehinşah", "UC2"), credit("Nobody", "UC9")];
        assert_eq!(artist_spans(&song, &line), [(24..38, "UC3"), (13..21, "UC2")]);

        song.artists.clear();
        assert!(artist_spans(&song, &line).is_empty());
        song.artist_id = "UC1".to_owned();
        assert_eq!(artist_spans(&song, &line), [(0..51, "UC1")]);
    }

    #[test]
    fn keeps_the_now_playing_tint_dark_enough_for_white_text() {
        let contrast = |ink: Color32, paper: Color32| (luminance(ink) + 0.05) / (luminance(paper) + 0.05);
        let pale = rgb(0x86917F);
        assert!(contrast(theme::text(), pale) < 3.0);
        let tint = dimmed(pale, STAGE_LUMINANCE);
        assert!(contrast(theme::text(), tint) > 4.5);
        assert!(tint.g() > tint.r() && tint.r() > tint.b());
        assert_eq!(dimmed(theme::panel(), STAGE_LUMINANCE), theme::panel());
    }

    #[test]
    fn draws_text_with_every_system_font_it_finds() {
        for (name, bytes) in fallback_fonts() {
            let mut fonts = FontDefinitions::empty();
            fonts.font_data.insert(name.clone(), Arc::new(FontData::from_static(bytes)));
            fonts.families.insert(FontFamily::Proportional, vec![name.clone()]);
            fonts.families.insert(FontFamily::Monospace, vec![name.clone()]);
            let ctx = egui::Context::default();
            ctx.set_fonts(fonts);
            let _ = ctx.run(Default::default(), |_| {});
            for character in "A1中한กकبאঅத".chars() {
                if !ctx.fonts_mut(|fonts| fonts.has_glyph(&sans(16.0), character)) {
                    continue;
                }
                let galley = ctx.fonts_mut(|fonts| fonts.layout_no_wrap(character.to_string(), sans(16.0), theme::text()));
                let blank = galley
                    .rows
                    .iter()
                    .flat_map(|row| &row.glyphs)
                    .any(|glyph| glyph.uv_rect.size == Vec2::ZERO);
                if character.is_ascii_alphanumeric() {
                    assert!(!blank, "{name} cannot draw {character:?}");
                }
            }
        }
    }

    fn filled(value: u8) -> [u8; spectrum::BANDS] {
        [value; spectrum::BANDS]
    }

    fn enabled_spectrum(bands: [u8; spectrum::BANDS]) -> spectrum::Spectrum {
        let shared = spectrum::Spectrum::new();
        shared.set_enabled(true);
        shared.publish(&bands);
        shared
    }

    fn repaint_delays(view: &SpectrumView, playing: bool, renderable: bool) -> Vec<Duration> {
        let delays = Arc::new(std::sync::Mutex::new(Vec::new()));
        let ctx = egui::Context::default();
        ctx.input_mut(|input| input.predicted_dt = 0.0);
        let captured = delays.clone();
        ctx.set_request_repaint_callback(move |info| captured.lock().unwrap().push(info.delay));
        view.tick(&ctx, playing, renderable);
        delays.lock().unwrap().clone()
    }

    fn vinyl_repaint_delays(view: &VinylView, visible: bool) -> Vec<Duration> {
        let delays = Arc::new(std::sync::Mutex::new(Vec::new()));
        let ctx = egui::Context::default();
        ctx.input_mut(|input| input.predicted_dt = 0.0);
        let captured = delays.clone();
        ctx.set_request_repaint_callback(move |info| captured.lock().unwrap().push(info.delay));
        view.tick(&ctx, visible);
        delays.lock().unwrap().clone()
    }

    fn stage_of(area: Rect) -> Rect {
        let column = (area.width() * 0.32).clamp(320.0, 420.0);
        Rect::from_min_max(area.min, pos2(area.right() - column - 24.0, area.bottom()))
    }

    fn stage_text(stage: Rect) -> (Rect, Rect, Rect) {
        let geometry = stage_geometry(stage, 80.0, 20.0, true, true);
        let cover = geometry.record;
        let title = Rect::from_min_max(
            pos2(stage.left() + 32.0, geometry.below),
            pos2(stage.right() - 32.0, geometry.below + 80.0),
        );
        let artist = Rect::from_min_max(
            pos2(stage.left() + 32.0, title.bottom() + 8.0),
            pos2(stage.right() - 32.0, title.bottom() + 28.0),
        );
        (cover, title, artist)
    }

    #[test]
    fn spectrum_repaints_at_sixty_fps_and_slows_down_with_reduced_motion() {
        assert_eq!(FRAME, Duration::from_millis(16));
        assert_eq!(SPECTRUM_SAMPLE, Duration::from_millis(250));
        let shared = spectrum::Spectrum::new();
        let now = Instant::now();
        let delay_for = |visible: bool, reduced: bool, playing: bool| {
            let mut view = SpectrumView::new();
            view.sync(&shared, visible, reduced, playing, now);
            repaint_delays(&view, playing, true).first().copied()
        };

        assert_eq!(delay_for(true, false, true), Some(Duration::from_millis(16)));
        assert_eq!(delay_for(true, true, true), Some(Duration::from_millis(250)));
        assert_eq!(delay_for(true, false, false), None);
        assert_eq!(delay_for(false, false, true), None);
    }

    #[test]
    fn hiding_the_spectrum_removes_its_bars_and_its_repaint() {
        let shared = enabled_spectrum(filled(180));
        let mut view = SpectrumView::new();
        let now = Instant::now();
        view.sync(&shared, true, false, true, now);
        assert_eq!(repaint_delays(&view, true, true), vec![FRAME]);

        view.sync(&shared, false, false, true, now + Duration::from_millis(100));
        assert_eq!(view.bands, filled(0));
        assert_eq!(view.opacity(), 0.0);
        assert!(repaint_delays(&view, true, true).is_empty());
        assert!(!shared.enabled());

        shared.publish(&filled(255));
        view.sync(&shared, false, false, true, now + Duration::from_millis(500));
        assert_eq!(view.bands, filled(0));
    }

    #[test]
    fn the_spectrum_does_not_repaint_when_the_window_cannot_render() {
        let shared = enabled_spectrum(filled(120));
        let mut view = SpectrumView::new();
        let now = Instant::now();
        view.sync(&shared, true, false, true, now);
        assert_eq!(repaint_delays(&view, true, true), vec![FRAME]);
        assert!(repaint_delays(&view, true, false).is_empty());

        view.sync(&shared, true, true, true, now);
        assert_eq!(repaint_delays(&view, true, true), vec![SPECTRUM_SAMPLE]);
        assert!(repaint_delays(&view, true, false).is_empty());
    }

    #[test]
    fn the_spectrum_enters_gradually_without_restarting() {
        let shared = enabled_spectrum(filled(240));
        let mut view = SpectrumView::new();
        let start = Instant::now();
        view.sync(&shared, true, false, true, start);
        assert_eq!(view.bands, filled(0));
        assert_eq!(view.opacity(), 0.0);

        view.sync(&shared, true, false, true, start + Duration::from_millis(70));
        let first = view.bands[0];
        let first_opacity = view.opacity();
        assert!(first > 0 && first < 240);
        assert!(first_opacity > 0.0 && first_opacity < 1.0);

        view.sync(&shared, true, false, true, start + Duration::from_millis(140));
        assert!(view.bands[0] > first);
        assert!(view.opacity() > first_opacity);

        view.sync(&shared, true, false, true, start + SPECTRUM_ENTER);
        assert_eq!(view.bands, filled(240));
        assert_eq!(view.opacity(), 1.0);
    }

    #[test]
    fn pausing_fades_the_current_spectrum_to_zero_and_then_stops_repainting() {
        let shared = enabled_spectrum(filled(240));
        let mut view = SpectrumView::new();
        let start = Instant::now();
        view.sync(&shared, true, false, true, start);
        view.sync(&shared, true, false, true, start + SPECTRUM_ENTER);
        assert_eq!(view.bands, filled(240));

        let paused = start + SPECTRUM_ENTER;
        view.sync(&shared, true, false, false, paused);
        assert_eq!(view.bands, filled(240));
        assert_eq!(repaint_delays(&view, false, true), vec![FRAME]);
        shared.publish(&filled(255));

        view.sync(&shared, true, false, false, paused + SPECTRUM_EXIT / 2);
        assert!(view.bands[0] > 0 && view.bands[0] < 240);
        assert!(view.opacity() > 0.0 && view.opacity() < 1.0);

        view.sync(&shared, true, false, false, paused + SPECTRUM_EXIT);
        assert_eq!(view.bands, filled(0));
        assert_eq!(view.opacity(), 0.0);
        assert!(repaint_delays(&view, false, true).is_empty());
    }

    #[test]
    fn resuming_uses_the_current_snapshot() {
        let shared = enabled_spectrum(filled(240));
        let mut view = SpectrumView::new();
        let start = Instant::now();
        view.sync(&shared, true, true, true, start);
        view.sync(&shared, true, true, false, start + Duration::from_millis(10));
        assert_eq!(view.bands, filled(0));

        let current = filled(90);
        shared.publish(&current);
        let resumed = start + Duration::from_millis(20);
        view.sync(&shared, true, false, true, resumed);
        assert_eq!(view.target, current);
        assert_eq!(view.bands, filled(0));
        view.sync(&shared, true, false, true, resumed + SPECTRUM_ENTER);
        assert_eq!(view.bands, current);
    }

    #[test]
    fn stop_and_track_changes_never_show_old_spectrum_data() {
        let shared = enabled_spectrum(filled(200));
        let mut view = SpectrumView::new();
        let now = Instant::now();
        view.sync(&shared, true, true, true, now);
        assert_eq!(view.bands, filled(200));

        view.sync(&shared, false, true, true, now);
        assert!(!shared.enabled());
        assert_eq!(view.bands, filled(0));
        assert_eq!(view.opacity(), 0.0);
        assert!(shared.snapshot().expect("cleared").bands.iter().all(|value| *value == 0));

        let next = filled(210);
        shared.publish(&next);
        view.sync(&shared, true, true, true, now + Duration::from_millis(1));
        assert_eq!(view.bands, next);

        shared.reset();
        shared.clear();
        view.sync(&shared, true, true, true, now + Duration::from_millis(2));
        assert_eq!(view.bands, filled(0));
        assert_eq!(view.opacity(), 1.0);
        let replacement = filled(250);
        shared.publish(&replacement);
        view.sync(&shared, true, true, true, now + SPECTRUM_SAMPLE + Duration::from_millis(2));
        assert_eq!(view.bands, replacement);
    }

    #[test]
    fn reduced_motion_never_interpolates_the_spectrum() {
        let shared = enabled_spectrum(filled(200));
        let mut view = SpectrumView::new();
        let start = Instant::now();
        view.sync(&shared, true, true, true, start);
        assert_eq!(view.bands, filled(200));
        assert_eq!(view.opacity(), 1.0);

        let second = filled(210);
        shared.publish(&second);
        let later = start + Duration::from_millis(120);
        view.sync(&shared, true, true, true, later);
        assert_eq!(view.bands, filled(200));

        view.sync(&shared, true, true, false, later);
        assert_eq!(view.bands, filled(0));
        assert_eq!(view.opacity(), 0.0);
        assert!(repaint_delays(&view, false, true).is_empty());

        shared.publish(&filled(30));
        view.sync(&shared, true, true, true, later + Duration::from_millis(1));
        assert_eq!(view.bands, filled(30));
        assert_eq!(view.opacity(), 1.0);
    }

    #[test]
    fn reducing_motion_samples_the_spectrum_four_times_a_second() {
        let shared = enabled_spectrum(filled(0));
        let mut view = SpectrumView::new();
        let start = Instant::now();
        let first = filled(200);
        let second = filled(90);
        shared.publish(&first);
        view.sync(&shared, true, true, true, start);
        assert_eq!(view.bands, first);

        shared.publish(&second);
        view.sync(&shared, true, true, true, start + Duration::from_millis(120));
        assert_eq!(view.bands, first);
        view.sync(&shared, true, true, true, start + Duration::from_millis(250));
        assert_eq!(view.bands, second);
    }

    #[test]
    fn full_motion_samples_the_spectrum_every_frame() {
        let shared = enabled_spectrum(filled(0));
        let mut view = SpectrumView::new();
        let start = Instant::now();
        let first = filled(200);
        let second = filled(90);
        shared.publish(&first);
        view.sync(&shared, true, false, true, start);
        shared.publish(&second);
        view.sync(&shared, true, false, true, start + SPECTRUM_ENTER + Duration::from_millis(1));
        assert_eq!(view.bands, second);
    }

    #[test]
    fn a_missing_snapshot_keeps_the_last_spectrum_frame() {
        let mut view = SpectrumView::new();
        let now = Instant::now();
        let bands = filled(9);
        view.accept(Some(Snapshot { bands, sequence: 1 }), now);
        view.accept(None, now + Duration::from_millis(20));
        assert_eq!(view.bands, bands);
    }

    #[test]
    fn spectrum_positions_switch_between_top_and_bottom() {
        assert_eq!(spectrum_position_name(SpectrumPosition::Top), "Top");
        assert_eq!(spectrum_position_name(SpectrumPosition::Bottom), "Bottom");
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 700.0));
        let stage = stage_of(area);
        let top = spectrum_layout(stage, area, false, true, SpectrumPosition::Top);
        let bottom = spectrum_layout(stage, area, false, true, SpectrumPosition::Bottom);
        let top_card = top.card.expect("top card");
        let bottom_card = bottom.card.expect("bottom card");
        assert!(top.strip.top() < bottom.strip.top());
        assert_ne!(top_card.bottom(), bottom_card.bottom());
        assert!(!top.strip.intersects(top_card));
        assert!(!bottom.strip.intersects(bottom_card));
    }

    #[test]
    fn hiding_the_spectrum_gives_its_space_back_to_the_card() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 700.0));
        let stage = stage_of(area);
        for position in [SpectrumPosition::Top, SpectrumPosition::Bottom] {
            let shown = spectrum_layout(stage, area, false, true, position);
            let hidden = spectrum_layout(stage, area, false, false, position);
            assert!(shown.strip.width() > 0.0 && shown.strip.height() > 0.0);
            assert!(hidden.strip.width() <= 0.0 || hidden.strip.height() <= 0.0);
            let shown_card = shown.card.expect("shown card");
            let hidden_card = hidden.card.expect("hidden card");
            if position == SpectrumPosition::Bottom {
                assert!(hidden_card.bottom() > shown_card.bottom());
            } else {
                assert_eq!(hidden_card.bottom(), shown_card.bottom());
            }
            assert!(hidden_card.right() <= area.right() && hidden_card.bottom() <= area.bottom());
        }
    }

    #[test]
    fn spectrum_layout_stays_clear_of_the_stage_content_in_small_and_large_windows() {
        for size in [(900.0, 700.0), (480.0, 360.0)] {
            let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1));
            let stage = stage_of(area);
            let (cover, title, artist) = stage_text(stage);
            let close = Rect::from_center_size(area.min + vec2(44.0, 42.0), Vec2::splat(38.0));
            let focus = Rect::from_center_size(area.min + vec2(90.0, 42.0), Vec2::splat(38.0));
            for position in [SpectrumPosition::Top, SpectrumPosition::Bottom] {
                let layout = spectrum_layout(stage, area, false, true, position);
                let strip = layout.strip;
                assert!(strip.width() > 0.0);
                assert!(strip.left() >= area.left() && strip.right() <= area.right());
                assert!(strip.top() >= area.top() && strip.bottom() <= area.bottom());
                assert!(!strip.intersects(close));
                assert!(!strip.intersects(focus));
                assert!(!strip.intersects(cover));
                assert!(!strip.intersects(title));
                assert!(!strip.intersects(artist));
                if let Some(card) = layout.card {
                    assert!(!strip.intersects(card));
                    assert!(card.right() <= area.right() && card.bottom() <= area.bottom());
                }
            }
            let focused = spectrum_layout(stage, area, true, true, SpectrumPosition::Bottom);
            assert!(focused.card.is_none());
            assert!(focused.strip.left() >= area.left() && focused.strip.right() <= area.right());
        }
    }

    #[test]
    fn vinyl_accelerates_smoothly_and_decelerates_to_a_full_stop() {
        let mut view = VinylView::new();
        let start = Instant::now();
        view.sync_at("song", true, true, true, false, start);
        assert_eq!(view.speed, 0.0);
        assert_eq!(view.phase, 0.0);
        assert_eq!(vinyl_repaint_delays(&view, true), vec![FRAME]);

        view.sync_at("song", true, true, true, false, start + Duration::from_millis(120));
        assert!(view.speed > 0.0 && view.speed < VINYL_SPEED);
        assert!(view.phase > 0.0);
        let first = view.speed;
        view.sync_at("song", true, true, true, false, start + Duration::from_millis(240));
        assert!(view.speed > first);
        for step in 3..=30 {
            view.sync_at("song", true, true, true, false, start + Duration::from_millis(step * 100));
        }
        assert!(view.speed > VINYL_SPEED * 0.9);
        assert_eq!(vinyl_repaint_delays(&view, true), vec![FRAME]);

        let paused = start + Duration::from_millis(3100);
        view.sync_at("song", false, true, true, false, paused);
        let slowing = view.speed;
        assert!(slowing > 0.0 && slowing < VINYL_SPEED);
        let phase = view.phase;
        view.sync_at("song", false, true, true, false, paused + Duration::from_millis(100));
        assert!(view.speed < slowing);
        assert!(view.phase > phase);
        assert_eq!(vinyl_repaint_delays(&view, true), vec![FRAME]);

        let mut at = paused;
        for _ in 0..50 {
            at += Duration::from_millis(100);
            view.sync_at("song", false, true, true, false, at);
            if view.speed == 0.0 {
                break;
            }
        }
        assert_eq!(view.speed, 0.0);
        assert!(vinyl_repaint_delays(&view, true).is_empty());
        let stopped = view.phase;
        view.sync_at("song", false, true, true, false, at + Duration::from_millis(500));
        assert_eq!(view.phase, stopped);
    }

    #[test]
    fn vinyl_keeps_its_angle_when_the_cover_changes() {
        let mut view = VinylView::new();
        let start = Instant::now();
        view.sync_at("first", true, true, true, false, start);
        view.sync_at("first", true, true, true, false, start + Duration::from_millis(120));
        let angle = view.phase;
        assert!(angle > 0.0);

        view.sync_at("second", true, true, true, false, start + Duration::from_millis(140));
        assert_eq!(view.key, "second");
        assert!(view.phase > angle);
    }

    #[test]
    fn vinyl_stops_painting_when_hidden_reduced_or_stopped() {
        let mut view = VinylView::new();
        let start = Instant::now();
        view.sync_at("song", true, true, true, false, start);
        view.sync_at("song", true, true, true, false, start + Duration::from_millis(100));
        assert!(!vinyl_repaint_delays(&view, true).is_empty());

        view.sync_at("song", true, false, true, false, start + Duration::from_millis(200));
        assert_eq!(view.speed, 0.0);
        assert_eq!(view.target, 0.0);
        assert!(vinyl_repaint_delays(&view, true).is_empty());

        view.sync_at("song", true, true, true, false, start + Duration::from_millis(300));
        assert_eq!(vinyl_repaint_delays(&view, true), vec![FRAME]);
        view.sync_at("song", true, true, false, true, start + Duration::from_millis(400));
        assert_eq!(view.speed, 0.0);
        assert!(vinyl_repaint_delays(&view, true).is_empty());

        view.sync_at("", true, true, true, false, start + Duration::from_millis(500));
        assert_eq!(view.phase, 0.0);
        assert_eq!(view.key, "");
        assert!(vinyl_repaint_delays(&view, true).is_empty());
    }

    #[test]
    fn vinyl_record_fits_the_stage_and_keeps_text_clear() {
        for size in [(900.0, 700.0), (480.0, 360.0)] {
            let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1));
            let stage = stage_of(area);
            let geometry = stage_geometry(stage, 80.0, 20.0, true, true);
            let ring = (geometry.record.width() - geometry.art.width()) * 0.5;
            assert!((0.0..=VINYL_RING_MAX).contains(&ring));
            assert!(geometry.record.width() >= geometry.art.width());
            assert!(geometry.record.contains(geometry.art.center()));
            assert!(geometry.art.contains(geometry.record.center()));
            assert!(geometry.record.left() >= stage.left() && geometry.record.right() <= stage.right());
            assert!(geometry.record.top() >= stage.top() + 56.0 - 0.01);
            assert!(geometry.below > geometry.record.bottom());
            let (_, title, _) = stage_text(stage);
            assert!(title.top() >= geometry.below - 0.01);
        }
    }

    #[test]
    fn stage_cover_grows_with_the_available_space_and_leaves_room_to_breathe() {
        let mut previous = 0.0;
        for width in [640.0, 760.0, 900.0, 1100.0, 1400.0] {
            let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(width, 700.0));
            let stage = stage_of(area);
            let side = stage_art_side(stage, false, true);
            assert!((120.0..=STAGE_ART).contains(&side));
            assert!(side >= previous, "cover shrank when the stage grew to {width}");
            assert!(stage.width() - side >= 96.0 - 0.01, "cover crowds the stage at {width}");
            previous = side;
        }
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 700.0));
        assert_eq!(stage_art_side(stage_of(area), false, false), 0.0);
    }

    #[test]
    fn playing_cover_springs_do_not_share_state_across_widgets() {
        let ctx = egui::Context::default();
        let first = expressive::spring_hashed(
            &ctx,
            Id::new(("playing-cover", "bar")),
            &(0usize, "https://example.invalid/a.jpg".to_owned()),
            1.0,
            expressive::FAST_SPATIAL,
        );
        let second = expressive::spring_hashed(
            &ctx,
            Id::new(("playing-cover", "queue-current")),
            &(0usize, "https://example.invalid/a.jpg".to_owned()),
            1.0,
            expressive::FAST_SPATIAL,
        );
        assert_eq!(first, 0.0);
        assert_eq!(second, 0.0);
    }

    #[test]
    fn current_lyric_line_follows_the_playback_position() {
        let lyrics = Lyrics {
            lines: vec![(0, "one".into()), (1_000, "two".into()), (2_500, "three".into())],
            romanized: vec![None, None, None],
            synced: true,
            source: "test".into(),
        };
        assert_eq!(lyric_index(&lyrics, 0), Some(0));
        assert_eq!(lyric_index(&lyrics, 999), Some(0));
        assert_eq!(lyric_index(&lyrics, 1_000), Some(1));
        assert_eq!(lyric_index(&lyrics, 2_499), Some(1));
        assert_eq!(lyric_index(&lyrics, 10_000), Some(2));
        let plain = Lyrics { synced: false, ..lyrics };
        assert_eq!(lyric_index(&plain, 10_000), None);
    }

    #[test]
    fn stage_lyric_excerpt_stays_beside_the_cover_and_clear_of_the_card() {
        for size in [(1366.0, 768.0), (1100.0, 700.0), (900.0, 700.0)] {
            let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1));
            let stage = stage_of(area);
            let geometry = stage_geometry(stage, 80.0, 20.0, true, true);
            if let Some((lyric, over_cover)) = stage_lyric_area(stage, geometry.art) {
                assert!(lyric.left() >= stage.left());
                assert!(lyric.right() <= stage.right());
                assert!(lyric.top() >= stage.top());
                assert!(lyric.bottom() <= stage.bottom());
                if over_cover {
                    assert!(geometry.art.contains_rect(lyric));
                } else {
                    assert!(lyric.left() >= geometry.art.right());
                    assert!(!lyric.intersects(geometry.art));
                }
            }
        }
        let empty = stage_lyric_area(Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 700.0)), Rect::NOTHING);
        assert!(empty.is_none());
    }

    #[test]
    fn stage_halo_wraps_the_cover_and_stays_clear_of_the_title() {
        for size in [(900.0, 700.0), (640.0, 600.0), (480.0, 360.0)] {
            let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1));
            let stage = stage_of(area);
            let geometry = stage_geometry(stage, 80.0, 20.0, true, true);
            let halo = stage_halo(geometry.art, stage);
            assert!(halo.contains_rect(geometry.art));
            assert!(halo.left() >= stage.left() && halo.right() <= stage.right());
            assert!(halo.top() >= stage.top() && halo.bottom() <= stage.bottom());
            assert!(halo.bottom() < geometry.below, "halo reached the title at {size:?}");
        }
    }

    #[test]
    fn hiding_the_vinyl_and_artwork_removes_their_reserved_space() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 700.0));
        let stage = stage_of(area);
        let shown = stage_geometry(stage, 80.0, 20.0, true, true);
        let artwork = stage_geometry(stage, 80.0, 20.0, false, true);
        let hidden = stage_geometry(stage, 80.0, 20.0, false, false);
        assert!(artwork.record.width() <= 0.0 || artwork.record.height() <= 0.0);
        assert!(artwork.art.width() > 0.0 && artwork.art.height() > 0.0);
        assert!(hidden.record.width() <= 0.0 || hidden.record.height() <= 0.0);
        assert!(hidden.art.width() <= 0.0 || hidden.art.height() <= 0.0);
        assert!(artwork.below <= shown.below);
        assert!(hidden.below < artwork.below);
        assert!(hidden.below >= stage.top() + 56.0 - 0.01);
    }

    #[test]
    fn vinyl_rotation_off_returns_to_zero_then_stays_still() {
        let mut view = VinylView::new();
        let start = Instant::now();
        view.sync_at("song", true, true, true, false, start);
        view.sync_at("song", true, true, true, false, start + Duration::from_millis(100));
        let spinning = view.phase;
        assert!(spinning > 0.0);

        view.sync_at("song", true, true, false, false, start + Duration::from_millis(200));
        assert!(view.phase > spinning);
        assert_eq!(vinyl_repaint_delays(&view, true), vec![FRAME]);
        for step in 3..=80 {
            view.sync_at("song", true, true, false, false, start + Duration::from_millis(step * 100));
        }
        assert_eq!(view.phase, 0.0);
        assert_eq!(view.speed, 0.0);
        assert!(vinyl_repaint_delays(&view, true).is_empty());

        view.sync_at("song", true, true, false, false, start + Duration::from_millis(9000));
        assert_eq!(view.phase, 0.0);
        view.sync_at("song", true, true, true, false, start + Duration::from_millis(9100));
        view.sync_at("song", true, true, true, false, start + Duration::from_millis(9200));
        assert!(view.phase > 0.0 && view.speed > 0.0 && view.speed < VINYL_SPEED);
    }

    #[test]
    fn reduced_motion_aligns_the_vinyl_immediately_without_repainting() {
        let mut view = VinylView::new();
        let start = Instant::now();
        view.sync_at("song", true, true, true, false, start);
        view.sync_at("song", true, true, true, false, start + Duration::from_millis(100));
        assert!(view.phase > 0.0);

        view.sync_at("song", true, true, false, true, start + Duration::from_millis(200));
        assert_eq!(view.phase, 0.0);
        assert_eq!(view.speed, 0.0);
        assert!(vinyl_repaint_delays(&view, true).is_empty());
    }

    fn card_measurement(scale: f32, width: f32, rows: &[(&str, Option<&str>)], hotkeys: usize) -> (Rect, Vec<Rect>, f32) {
        use std::{cell::RefCell, rc::Rc};
        let drawn = Rc::new(RefCell::new(Vec::new()));
        let captured = drawn.clone();
        let ctx = egui::Context::default();
        install(&ctx);
        let mut result = (Rect::NOTHING, Vec::new(), 0.0);
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let origin = ui.cursor().min;
                let mut host = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(origin, vec2(width, 2000.0))));
                let inner_width = width.min(SETTINGS_WIDTH) - 2.0 * CARD_PAD;
                let card = section(&mut host, "Test", |ui| {
                    for (text, description) in rows {
                        let height = switch_row_height(ui, scale, ui.available_width(), text, *description);
                        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
                        captured.borrow_mut().push(rect);
                    }
                    for _ in 0..hotkeys {
                        let height = hotkey_row_height(ui, scale);
                        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
                        captured.borrow_mut().push(rect);
                    }
                });
                let mut expected = 2.0 * CARD_PAD;
                for (text, description) in rows {
                    expected += switch_row_height(&host, scale, inner_width, text, *description);
                }
                expected += hotkeys as f32 * hotkey_row_height(&host, scale);
                result = (card, drawn.borrow().clone(), expected);
            });
        });
        result
    }

    fn assert_card_fits(card: Rect, drawn: &[Rect], expected: f32, label: &str) {
        assert!(
            (card.height() - expected).abs() <= 1.0,
            "{label}: card {:.2} != rows + padding {expected:.2}",
            card.height()
        );
        if let Some(first) = drawn.first() {
            assert!(first.top() >= card.top() + CARD_PAD - 1.0, "{label}: first row escapes the card");
        }
        if let Some(last) = drawn.last() {
            assert!(last.bottom() <= card.bottom() - CARD_PAD + 1.0, "{label}: last row is clipped");
        }
        for pair in drawn.windows(2) {
            assert!(pair[0].bottom() <= pair[1].top() + 0.5, "{label}: rows overlap");
        }
    }

    #[test]
    fn appearance_rows_fit_inside_their_card() {
        let rows = [
            ("Cover shape", Some("Escolhe o formato da capa do álbum.")),
            (
                "Visualizer position",
                Some("Define onde o visualizador aparece: em cima ou embaixo da fila."),
            ),
            (
                "Dynamic Material You",
                Some("Adapta as cores do app ao seu sistema e à capa da música."),
            ),
            ("Spectrum visualizer", Some("Mostra barras animadas que reagem à música.")),
            ("Vinyl record", Some("Mostra um disco de vinil atrás da capa no player.")),
            ("Vinyl rotation", Some("Gira o disco enquanto a música toca.")),
            ("Album artwork", Some("Mostra a capa do álbum no player e na fila.")),
            ("Minilyrics", Some("Mostra a linha atual da letra no player.")),
            (
                "Minilyrics position",
                Some("Escolhe onde a miniletra aparece: no palco ou na fila."),
            ),
            ("Fast mode", Some("Turns off all animations for older hardware.")),
            ("UI Scale", Some("Additional zoom on top of system scaling.")),
        ];
        assert_eq!(rows.len(), 11, "Appearance keeps its remaining eleven rows");
        for scale in crate::scale::RELATIVE {
            let (card, drawn, expected) = card_measurement(scale, 640.0, &rows, 0);
            assert_eq!(drawn.len(), rows.len());
            assert_card_fits(card, &drawn, expected, &format!("appearance scale {scale}"));
        }
    }

    #[test]
    fn settings_card_height_is_measured_with_and_without_descriptions() {
        let rows = [
            (
                "Minimize to tray on close",
                Some("Keep Nimbo running in the system tray when you close the window."),
            ),
            ("Reset to defaults", None),
        ];
        for scale in crate::scale::RELATIVE {
            let (card, drawn, expected) = card_measurement(scale, 640.0, &rows, 0);
            assert_card_fits(card, &drawn, expected, &format!("settings scale {scale}"));
        }
    }

    #[test]
    fn settings_card_grows_for_multiline_descriptions_in_narrow_windows() {
        let description = "Adjust the transparency of the floating player. Requires Global hotkeys to be enabled.";
        let wide = card_measurement(1.0, 640.0, &[("Opacity", Some(description))], 0);
        let narrow = card_measurement(1.0, 260.0, &[("Opacity", Some(description))], 0);
        assert!(narrow.2 > wide.2, "narrow description did not wrap: {} <= {}", narrow.2, wide.2);
        for (card, drawn, expected) in [wide, narrow] {
            assert_card_fits(card, &drawn, expected, "opacity description");
        }
        for scale in crate::scale::RELATIVE {
            let (card, drawn, expected) = card_measurement(scale, 260.0, &[("Opacity", Some(description))], 0);
            assert_card_fits(card, &drawn, expected, &format!("narrow opacity scale {scale}"));
        }
    }

    #[test]
    fn overlay_card_fits_five_rows_without_clipping() {
        let rows = [
            ("Enable overlay", Some("Show a small floating player on top of other windows.")),
            (
                "Opacity",
                Some("Adjust the transparency of the floating player. Requires Floating player to be enabled."),
            ),
            (
                "Show playback controls",
                Some("Display play, previous, and next buttons on the overlay."),
            ),
            ("Show next up", Some("Show the next song in the queue on the overlay.")),
            ("Cover in floating player", Some("Mostra a capa no player flutuante.")),
        ];
        for scale in crate::scale::RELATIVE {
            for width in [640.0, 420.0] {
                let (card, drawn, expected) = card_measurement(scale, width, &rows, 0);
                assert_eq!(drawn.len(), 5);
                assert_card_fits(card, &drawn, expected, &format!("overlay {width} scale {scale}"));
            }
        }
    }

    #[test]
    fn the_overlay_cover_row_lives_in_the_overlay_section_after_next_up() {
        let source = include_str!("ui.rs");
        let code = source.split_once("\nmod tests {").expect("test module").0;
        let overlay = code
            .split_once("fn overlay_section(")
            .and_then(|(_, rest)| rest.split_once("\nfn appearance_section("))
            .map(|(body, _)| body)
            .expect("overlay section");
        let appearance = code
            .split_once("fn appearance_section(")
            .and_then(|(_, rest)| rest.split_once("\nfn spectrum_position_name("))
            .map(|(body, _)| body)
            .expect("appearance section");
        assert!(!appearance.contains("\"Cover in floating player\""));
        let next_up = overlay.find("\"Show next up\"").expect("show next up row");
        let cover = overlay.find("\"Cover in floating player\"").expect("cover row");
        assert!(next_up < cover, "the cover row must come after Show next up");
        for binding in [
            "app.saved.overlay_cover",
            "RowState::dependent(Prerequisite::Overlay, app.saved.overlay, app.saved.overlay_cover)",
            "Action::OverlayCover(!app.saved.overlay_cover)",
        ] {
            assert!(overlay.contains(binding), "the cover row must keep {binding}");
        }
    }

    #[test]
    fn cards_are_not_clipped_to_the_remaining_scroll_viewport() {
        use std::{cell::RefCell, rc::Rc};
        let ctx = egui::Context::default();
        install(&ctx);
        let seen = Rc::new(RefCell::new(Vec::new()));
        let captured = seen.clone();
        let heights = Rc::new(RefCell::new(Vec::new()));
        let measured = heights.clone();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let viewport = Rect::from_min_size(ui.max_rect().min, vec2(ui.max_rect().width(), 220.0));
                let mut host = ui.new_child(UiBuilder::new().max_rect(viewport));
                host.set_clip_rect(viewport);
                egui::ScrollArea::vertical().auto_shrink(false).show(&mut host, |ui| {
                    for index in 0..5 {
                        let title = format!("Card {index}");
                        let card = section(ui, &title, |ui| {
                            captured.borrow_mut().push((ui.clip_rect(), ui.available_width()));
                            for _ in 0..4 {
                                ui.allocate_exact_size(vec2(ui.available_width(), SETTING_ROW), Sense::hover());
                            }
                        });
                        measured.borrow_mut().push(card.height());
                    }
                });
            });
        });
        let seen = seen.borrow();
        let heights = heights.borrow();
        assert_eq!(seen.len(), 5);
        assert_eq!(heights.len(), 5);
        for ((clip, width), height) in seen.iter().zip(heights.iter()) {
            assert!(clip.height() >= 200.0, "card content clipped to {:.1}px", clip.height());
            assert!(*width > 0.0, "card content has no width");
            assert!(
                (height - (4.0 * SETTING_ROW + 2.0 * CARD_PAD)).abs() <= 1.0,
                "card collapsed to {height:.1}px inside the scroll area"
            );
        }
    }

    #[test]
    fn hotkey_card_fits_header_and_six_rows_at_every_scale() {
        let rows = [(
            "Enable global hotkeys",
            Some("Control playback with keyboard shortcuts even when Nimbo is not focused."),
        )];
        for scale in crate::scale::RELATIVE {
            let (card, drawn, expected) = card_measurement(scale, 640.0, &rows, hotkeys::listed().len());
            assert_eq!(drawn.len(), 1 + hotkeys::listed().len());
            assert_card_fits(card, &drawn, expected, &format!("hotkeys scale {scale}"));
        }
    }

    #[test]
    fn settings_rows_share_one_font_token_for_every_control() {
        let ctx = egui::Context::default();
        install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let title_font = setting_title_font();
                let description_font = setting_description_font();
                assert_eq!(title_font, medium(SETTING_TITLE_SIZE));
                assert_eq!(description_font, sans(SETTING_DESC_SIZE));
                for control in [
                    SettingControl::Toggle {
                        on: false,
                        state: RowState::Off,
                    },
                    SettingControl::Value {
                        text: "Circle",
                        state: RowState::Active,
                    },
                    SettingControl::Slider {
                        value: 1.0,
                        state: RowState::Active,
                    },
                ] {
                    let (title, description) = setting_row_galleys(ui, "Title", Some("Description"), 640.0, &control);
                    assert_eq!(title.job.sections[0].format.font_id, title_font);
                    assert_eq!(
                        description.expect("description galley").job.sections[0].format.font_id,
                        description_font
                    );
                }
                let (title, note) = hotkey_row_galleys(ui, "Play / Pause", "In use by another app", 640.0, RowState::Active);
                assert_eq!(title.job.sections[0].format.font_id, title_font);
                assert_eq!(note.expect("note galley").job.sections[0].format.font_id, description_font);
                let (title, description) = wide_row_galleys(ui, "Listening to the song", Some("Description"), 640.0);
                assert_eq!(title.job.sections[0].format.font_id, title_font);
                assert_eq!(
                    description.expect("description galley").job.sections[0].format.font_id,
                    description_font
                );
                let notice = notice_galley(ui, "Overlay is not available here", 560.0);
                assert_eq!(notice.job.sections[0].format.font_id, title_font);
            });
        });
    }

    #[test]
    fn settings_icons_share_one_size_column_and_color_function() {
        let ctx = egui::Context::default();
        install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |_ui| {
                assert_eq!(SETTING_ICON_X, 22.0);
                assert_eq!(SETTING_ICON_SIZE, 17.0);
                assert_eq!(setting_icon_font(), glyph(SETTING_ICON_SIZE));
                let surface = card_surface();
                let accent = theme::icon_accent(surface);
                assert!(theme::contrast(accent, surface) >= theme::ICON_CONTRAST);
                for emphasis in [0.0, 0.5, 1.0] {
                    let shown = setting_icon_color(surface, RowState::Active, emphasis);
                    assert!(theme::contrast(shown, surface) >= theme::ICON_CONTRAST);
                }
                assert_eq!(setting_icon_color(surface, RowState::Active, 0.0), accent);
                for state in [RowState::Off, RowState::unavailable()] {
                    let dimmed = setting_icon_color(surface, state, 1.0);
                    assert_eq!(dimmed, theme::dimmed_on(surface));
                    assert!(theme::contrast(dimmed, surface) >= theme::DIMMED_CONTRAST);
                }
                let blocked = RowState::unavailable().title_on(surface);
                assert!(theme::contrast(blocked, surface) >= theme::DIMMED_CONTRAST);
                assert!(theme::contrast(blocked, surface) < theme::ICON_CONTRAST);
                assert_eq!(RowState::Off.title_on(surface), theme::text());
                assert_eq!(RowState::Active.title_on(surface), theme::text());
                assert!(theme::contrast(theme::description_on(surface), surface) >= 4.5);
            });
        });
    }

    #[test]
    fn preference_blocks_stay_editable_and_keep_their_value() {
        let mut saved = crate::app::Saved::default();
        assert!(!saved.overlay);
        assert!(saved.overlay_controls);
        assert!(saved.overlay_cover);
        for enabled in [true, false] {
            for on in [false, true] {
                let state = RowState::dependent(Prerequisite::Overlay, enabled, on);
                if enabled {
                    assert_eq!(state, RowState::toggle(on));
                    assert!(state.interactive());
                } else {
                    let expected = RowState::Blocked(BlockCause::Preference(Prerequisite::Overlay));
                    assert_eq!(state, expected);
                    assert!(state.interactive(), "a preference block must remain editable");
                }
            }
        }
        assert!(RowState::value(Prerequisite::Overlay, saved.overlay).interactive());
        // Editing a blocked preference changes only its stored value; the
        // prerequisite itself is untouched and the value survives re-enabling.
        saved.overlay_controls = false;
        saved.overlay_cover = false;
        saved.overlay = true;
        assert_eq!(
            RowState::dependent(Prerequisite::Overlay, saved.overlay, saved.overlay_controls),
            RowState::Off
        );
        assert_eq!(
            RowState::dependent(Prerequisite::Overlay, saved.overlay, saved.overlay_cover),
            RowState::Off
        );
        assert!(!saved.overlay_controls);
        assert!(!saved.overlay_cover);
    }

    #[test]
    fn real_blocks_are_not_editable() {
        assert_eq!(RowState::unavailable(), RowState::Blocked(BlockCause::Unavailable));
        assert!(!RowState::unavailable().interactive());
        assert!(RowState::Blocked(BlockCause::Preference(Prerequisite::Overlay)).interactive());
    }

    #[test]
    fn every_blocked_row_shows_its_reason_in_the_description_slot() {
        let ctx = egui::Context::default();
        install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let surface = card_surface();
                assert!(theme::contrast(theme::description_on(surface), surface) >= 4.5);
                for prerequisite in [
                    Prerequisite::Overlay,
                    Prerequisite::VinylRecord,
                    Prerequisite::MiniLyrics,
                    Prerequisite::GlobalHotkeys,
                ] {
                    let state = RowState::dependent(prerequisite, false, true);
                    assert_eq!(state.reason(), Some(prerequisite.reason()));
                    assert_eq!(state.description(Some("Normal description")), Some(prerequisite.reason()));
                    let (_, description) = setting_row_galleys(
                        ui,
                        "Title",
                        Some("Normal description"),
                        640.0,
                        &SettingControl::Toggle { on: true, state },
                    );
                    assert_eq!(
                        description.expect("reason galley").text(),
                        prerequisite.reason(),
                        "a blocked row must show the helper reason in the description slot"
                    );
                }
                assert_eq!(RowState::Active.description(Some("Normal description")), Some("Normal description"));
                assert_eq!(RowState::Off.description(None), None);
            });
        });
    }

    #[test]
    fn overlay_off_dims_but_keeps_all_four_dependent_rows_editable_until_it_returns() {
        for overlay in [false, true] {
            for on in [false, true] {
                let opacity = RowState::value(Prerequisite::Overlay, overlay);
                let controls = RowState::dependent(Prerequisite::Overlay, overlay, on);
                let next_up = RowState::dependent(Prerequisite::Overlay, overlay, on);
                let cover = RowState::dependent(Prerequisite::Overlay, overlay, on);
                if overlay {
                    assert_eq!(opacity, RowState::Active);
                    assert_eq!(controls, RowState::toggle(on));
                    assert_eq!(next_up, RowState::toggle(on));
                    assert_eq!(cover, RowState::toggle(on));
                } else {
                    for state in [opacity, controls, next_up, cover] {
                        assert_eq!(state, RowState::Blocked(BlockCause::Preference(Prerequisite::Overlay)));
                        assert!(state.interactive(), "overlay-off rows must stay editable");
                    }
                }
            }
        }
    }

    #[test]
    fn discord_row_icon_uses_the_shared_state_helper() {
        let ctx = egui::Context::default();
        install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |_ui| {
                let surface = card_surface();
                let off = setting_icon_color(surface, RowState::toggle(false), 0.0);
                let on = setting_icon_color(surface, RowState::toggle(true), 0.0);
                assert_eq!(off, theme::dimmed_on(surface));
                assert_eq!(on, theme::icon_accent(surface));
                assert!(theme::contrast(on, surface) >= theme::ICON_CONTRAST);
                assert!(theme::contrast(off, surface) >= theme::DIMMED_CONTRAST);
            });
        });
    }

    #[test]
    fn blocked_toggle_and_slider_colors_are_neutral_not_primary() {
        let blocked_states = [
            RowState::dependent(Prerequisite::Overlay, false, true),
            RowState::dependent(Prerequisite::Overlay, false, false),
            RowState::value(Prerequisite::Overlay, false),
            RowState::unavailable(),
        ];
        for state in blocked_states {
            for lit in [0.0, 0.5, 1.0] {
                let (track, knob) = toggle_control_colors(state, lit);
                assert_ne!(track, theme::primary(), "blocked track must not use primary");
                assert_ne!(knob, theme::on_primary(), "blocked knob must not use on_primary");
            }
            let (fill, thumb) = slider_control_colors(state);
            assert_eq!(fill, thumb, "blocked slider fill and thumb stay neutral");
            assert_ne!(fill, theme::accent(), "blocked slider must not use the accent fill");
        }

        let (track, knob) = toggle_control_colors(RowState::toggle(true), 1.0);
        assert_eq!(track, theme::primary());
        assert_eq!(knob, theme::on_primary());
        let (fill, thumb) = slider_control_colors(RowState::Active);
        assert_eq!(fill, theme::accent());
        assert_eq!(thumb, theme::text());
    }

    #[test]
    fn deepl_field_and_caret_helpers_keep_contrast_and_states() {
        let surface = card_surface();
        let rest = deepl_field_stroke(false, 0.0);
        let partial = deepl_field_stroke(false, 0.5);
        let hovered = deepl_field_stroke(false, 1.0);
        let focused = deepl_field_stroke(true, 0.0);
        assert_eq!(rest.color.a(), 0);
        assert!(partial.color.a() > 0 && partial.color.a() < hovered.color.a());
        assert_eq!(hovered.color, theme::glass_stroke());
        assert_eq!(focused.color, theme::primary());
        assert_eq!(deepl_field_stroke(true, 1.0), focused);
        assert!(focused.width > hovered.width);
        assert_eq!(deepl_field_surface(false, 0.0).a(), 0);
        let surface_partial = deepl_field_surface(false, 0.5);
        assert!(surface_partial.a() > 0 && surface_partial.a() < theme::floating().a());
        assert_eq!(deepl_field_surface(false, 1.0), theme::floating());
        assert_eq!(deepl_field_surface(true, 0.0), theme::floating());
        assert_eq!(deepl_field_surface(true, 1.0), theme::floating());

        let field_surface = theme::floating();
        let hint = theme::description_on(field_surface);
        assert!(theme::contrast(hint, field_surface) >= 4.5);

        let caret_rest = deepl_caret_color(false);
        assert_eq!(caret_rest, theme::description_on(surface));
        assert!(theme::contrast(caret_rest, surface) >= 4.5);
        assert_eq!(deepl_caret_color(true), theme::primary());
    }

    #[test]
    fn no_settings_row_chooses_an_icon_color_outside_the_state_helper() {
        let source = include_str!("ui.rs");
        let rows = source.split_once("\nmod tests {").expect("test module").0;
        let (before, rest) = rows.split_once("impl RowState {").expect("RowState helper");
        let (_helper, after) = rest.split_once("\n}\n").expect("RowState helper end");
        let call_sites = format!("{before}{after}");
        assert!(
            !call_sites.contains("theme::icon_accent("),
            "Settings icons must derive their color from RowState, not icon_accent directly"
        );
        assert!(
            !call_sites.contains("SettingIcon"),
            "Settings rows must not carry an icon color override"
        );
        assert!(
            !call_sites.contains("RowState::Blocked"),
            "Settings rows must ask the helper for a blocked state, not build one"
        );
        for reason in ["Requires ", "Depende de "] {
            assert!(
                !after.contains(reason),
                "Blocked reasons must come from the row helper, not a Settings call site: {reason}"
            );
        }
        for helper in ["fn toggle_row(", "fn slider_row(", "fn setting_row(", "fn hotkey_row("] {
            assert!(rows.contains(helper), "Settings row helper missing: {helper}");
        }
    }

    #[test]
    fn settings_row_heights_cover_every_relative_scale() {
        let ctx = egui::Context::default();
        install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let controls = [
                    SettingControl::Toggle {
                        on: true,
                        state: RowState::Active,
                    },
                    SettingControl::Value {
                        text: "Circle",
                        state: RowState::Active,
                    },
                ];
                for scale in crate::scale::RELATIVE {
                    for control in &controls {
                        let height = setting_row_measure(
                            ui,
                            scale,
                            640.0,
                            "UI Scale",
                            Some("Additional zoom on top of system scaling."),
                            control,
                        );
                        assert!(height >= SETTING_ROW_MIN * scale - 0.01, "row collapsed at {scale}: {height:.1}");
                    }
                    let slider = slider_row_height(ui, scale, 640.0, "Opacity", Some("Adjust the transparency of the floating player."));
                    assert!(slider >= SETTING_ROW_MIN * scale - 0.01, "row collapsed at {scale}: {slider:.1}");
                    let (title, note) = hotkey_row_galleys(ui, "Play / Pause", "In use by another app", 640.0, RowState::Active);
                    let hotkey = settings_line_height(scale, title.size().y, note.expect("note galley").size().y, true);
                    let notice = notice_galley(ui, "Overlay is not available here", 560.0);
                    let notice_height = settings_line_height(scale, notice.size().y, 0.0, false);
                    for height in [hotkey, notice_height] {
                        assert!(height >= SETTING_ROW_MIN * scale - 0.01, "row collapsed at {scale}: {height:.1}");
                    }
                    assert_eq!(crate::scale::label(scale), format!("{}%", (scale * 100.0).round()));
                }
            });
        });
    }

    #[test]
    fn ui_scale_description_wraps_without_ellipsis_at_every_scale() {
        let ctx = egui::Context::default();
        install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                for scale in crate::scale::RELATIVE {
                    let scale_label = crate::scale::label(scale);
                    for width in [640.0_f32, 420.0, 260.0] {
                        let control = SettingControl::Value {
                            text: &scale_label,
                            state: RowState::Active,
                        };
                        let (title, description) = setting_row_galleys(
                            ui,
                            "UI Scale",
                            Some("Additional zoom on top of system scaling."),
                            width.min(SETTINGS_WIDTH),
                            &control,
                        );
                        let description = description.expect("description galley");
                        assert!(!description.elided, "UI Scale description truncated at {width}px");
                        let height = settings_line_height(scale, title.size().y, description.size().y, true);
                        assert!(
                            height + 0.01 >= title.size().y + description.size().y + 2.0 * SETTING_PAD_V * scale,
                            "UI Scale row shorter than its text at {scale}, {width}px"
                        );
                    }
                }
            });
        });
    }

    #[test]
    fn home_featured_layout_fits_every_supported_width() {
        for width in [560.0, 604.0, 696.0, 790.0, 900.0, 1100.0, 1400.0] {
            let layout = featured_layout(width);
            let slot = Rect::from_min_size(pos2(268.0, 88.0), vec2(width, layout.height));
            let areas = layout.areas(slot);
            assert!(layout.art > 0.0 && layout.height > layout.art);
            assert!(areas.text.width() >= 80.0);
            assert!(areas.cover.left() >= slot.left() && areas.cover.top() >= slot.top());
            assert!(areas.cover.right() <= slot.right() && areas.cover.bottom() <= slot.bottom());
            assert!(areas.text.left() >= areas.cover.right(), "text overlaps cover at {width}");
            assert!(areas.text.right() <= slot.right() - 19.0, "text overflow at {width}");
            assert!(areas.controls.left() >= areas.cover.right(), "controls overlap cover at {width}");
            assert!(areas.controls.right() <= slot.right() - 19.0, "controls overflow at {width}");
            assert!(areas.controls.top() >= areas.text.bottom(), "controls overlap artist at {width}");
            assert!((width - 120.0).max(80.0) >= 80.0);
        }
        assert!(featured_layout(560.0).compact);
        assert!(!featured_layout(900.0).compact);
    }

    #[test]
    fn featured_text_and_controls_follow_the_card_origin() {
        let layout = featured_layout(790.0);
        let size = vec2(790.0, layout.height);
        let moved = layout.areas(Rect::from_min_size(pos2(268.0, 88.0), size));
        let local = layout.areas(Rect::from_min_size(pos2(0.0, 88.0), size));
        assert_eq!(moved.text.left() - local.text.left(), 268.0);
        assert_eq!(moved.controls.right() - local.controls.right(), 268.0);
        assert!(moved.text.left() > moved.cover.left());
    }

    #[test]
    fn home_shelves_keep_cards_and_labels_inside_their_cells() {
        for width in [560.0, 696.0, 1000.0, 1400.0] {
            let (count, card_width) = columns(width, CARD_MIN, CARD_GAP);
            assert!(count >= 1);
            let used = count as f32 * card_width + CARD_GAP * (count - 1) as f32;
            assert!(used <= width + 0.01, "cards overflow at {width}");
            assert!(card_width + CARD_TEXT >= card_width + 54.0);
        }
    }

    #[test]
    fn side_panels_share_space_without_closing_the_queue() {
        let q = crate::app::QUEUE_WIDTH_DEFAULT;
        assert_eq!(side_panels(1366.0, false, true, q), (false, false, true));
        assert_eq!(side_panels(1366.0, true, true, q), (true, false, false));
        assert_eq!(side_panels(LYRICS_MIN_WINDOW + q, true, true, q), (true, false, true));
        assert_eq!(side_panels(900.0, true, true, q), (false, true, false));
    }

    #[test]
    fn side_panels_leave_room_for_the_home() {
        let sidebar = crate::library::SIDEBAR_WIDTH_DEFAULT;
        let queue = crate::app::QUEUE_WIDTH_DEFAULT;
        let with_queue = QUEUE_MIN_WINDOW - sidebar - queue;
        let with_lyrics = LYRICS_MIN_WINDOW - sidebar - LYRICS_WIDTH;
        let with_both = LYRICS_MIN_WINDOW + queue - sidebar - queue - LYRICS_WIDTH;
        assert_eq!(with_both, with_lyrics);
        for width in [with_queue, with_lyrics, with_both] {
            assert!(width >= featured_layout(width).controls_right + 20.0);
            assert!(width >= CARD_MIN * 3.0 + CARD_GAP * 2.0);
        }
    }

    #[test]
    fn spectrum_bars_grow_from_the_baseline_and_fit_every_band() {
        let strip = Rect::from_min_size(pos2(0.0, 0.0), vec2(320.0, 32.0));
        assert!(spectrum_bar(spectrum_slot(strip, 0), 0).is_none());
        let low = spectrum_bar(spectrum_slot(strip, 0), 64).expect("low bar").0;
        let high = spectrum_bar(spectrum_slot(strip, 0), 192).expect("high bar").0;
        assert!(low.height() < high.height());
        assert_eq!(low.bottom(), strip.bottom());
        assert_eq!(high.bottom(), strip.bottom());
        for index in 0..spectrum::BANDS {
            let slot = spectrum_slot(strip, index);
            assert!(slot.left() >= strip.left() && slot.right() <= strip.right());
        }
    }

    #[test]
    fn settings_line_height_never_below_title_plus_description_plus_padding() {
        for scale in crate::scale::RELATIVE {
            let pad = SETTING_PAD_V * scale;
            let title_h = 18.0;
            let desc_h = 14.0;
            let with_desc = settings_line_height(scale, title_h, desc_h, true);
            assert!(
                with_desc >= title_h + desc_h + pad,
                "scale {scale}: {with_desc} < {}",
                title_h + desc_h + pad
            );
            let without_desc = settings_line_height(scale, title_h, 0.0, false);
            assert!(without_desc >= title_h + pad, "scale {scale}: {without_desc} < {}", title_h + pad);
            // minimum floor
            assert!(without_desc >= SETTING_ROW_MIN * scale);
        }
    }

    #[test]
    fn centered_text_origin_keeps_x_at_any_scale() {
        for scale in [0.5, 0.75, 1.0, 1.25, 1.5, 2.0] {
            let origin = centered_text_origin(pos2(240.0, 100.0), vec2(40.0, 20.0), scale);
            assert_eq!(origin.x, 220.0, "scale {scale}");
            assert!((origin.y - 90.0).abs() <= 1.0 / scale, "scale {scale}: {}", origin.y);
        }
    }

    /// The overlay drag works in monitor points, the unit egui-winit uses for
    /// `outer_rect` and `OuterPosition`: physical pixels divided by
    /// `zoom * native`. At DPI 100%/125%/150% and UI zooms != 100%, dividing
    /// by only one of the two factors would land the window somewhere else.
    #[cfg(windows)]
    #[test]
    fn overlay_cursor_conversion_matches_egui_winit() {
        // Monitor-space target: 400x300 ui points, as reported by egui.
        let monitor = pos2(400.0, 300.0);
        for (dpi, zoom) in [
            (1.0, 1.0),
            (1.25, 1.0),
            (1.5, 1.0),
            (1.0, 1.25),
            (1.0, 0.5),
            (1.25, 0.8),
            (1.5, 1.6),
            (1.5, 2.0),
        ] {
            let combined = dpi * zoom;
            let physical = monitor * combined;
            let converted = physical_to_monitor_points(physical, combined);
            assert_eq!(converted, monitor, "dpi {dpi} zoom {zoom}");
            // Dividing by only one factor (the old class of bug) must differ.
            if dpi != 1.0 && zoom != 1.0 {
                assert_ne!(physical_to_monitor_points(physical, dpi), monitor);
                assert_ne!(physical_to_monitor_points(physical, zoom), monitor);
            }
        }
    }
}
