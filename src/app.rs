use crate::art::Art;
use crate::auth;
use crate::discord::{Discord, Headline};
use crate::expressive;
use crate::hotkeys::{self, Combo, Command, Hotkeys};
use crate::library::{
    self, Catalog, DropTarget, ItemKind, LibrarySort, LibraryTab, LibraryView, SidebarLayout, SidebarMode, SidebarSlot,
    usable_sidebar_width,
};
use crate::media::Media;
use crate::playback::{self, Playback, Replaced, Signal};
use crate::player::{Player, Speaker, Status};
use crate::translate;
use crate::tray::{self, Closing, Tray};
use crate::ui;
use crate::update::{self, Plan};
use crate::wake;
use crate::ytm::{
    Account, Client, Item, Layout, LibraryParts, LibrarySource, Lyrics, Page, QUICK_PICKS, Section, Target, VIDEO_FRAME_HOST,
};
use crate::{APP_NAME, VERSION};
use eframe::egui::{self, Key, Modifiers, PointerButton};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const RECENT_LIMIT: usize = 100;
const CACHED_PAGES: usize = 24;
const PAGES_KEPT_ON_TRIM: usize = 8;
const SEARCH_DEBOUNCE: Duration = Duration::from_millis(350);
const NOTICE_TIME: Duration = Duration::from_secs(6);
const UPDATE_NOTICE_TIME: Duration = Duration::from_secs(20);
const RELEASE_NOTES: &str = include_str!("../RELEASE_NOTES.md");
const HISTORY_NOTES: &str = include_str!("../HISTORY_NOTES.md");
const LATEST_RELEASE: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest");
const PROGRESS_TICK: Duration = Duration::from_millis(250);
const HOME_SEEDS: usize = 3;
const COVER_LOOKUPS: usize = 2;
const QUEUED_COVERS: usize = 30;
const REMEMBERED_COVERS: usize = 1500;
pub const OVERLAY_OPACITY_MIN: f32 = 0.3;
const OVERLAY_OPACITY_DEFAULT: f32 = 0.9;
const WINDOW_KEY: &str = "window";
pub const WINDOW_SIZE: [f32; 2] = [1360.0, 860.0];
pub const QUEUE_WIDTH_DEFAULT: f32 = 336.0;
pub const QUEUE_WIDTH_MIN: f32 = 280.0;
pub const QUEUE_WIDTH_MAX: f32 = 480.0;
pub const WINDOW_MIN: [f32; 2] = [940.0, 600.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalSort {
    Date,
    Name,
    Artist,
}

impl LocalSort {
    pub fn label(self) -> &'static str {
        match self {
            Self::Date => "Date added",
            Self::Name => "Name",
            Self::Artist => "Artist",
        }
    }

    fn next(self) -> Self {
        match self {
            Self::Date => Self::Name,
            Self::Name => Self::Artist,
            Self::Artist => Self::Date,
        }
    }
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64)
}

fn sorted_local(items: &[Item], filter: &str, sort: LocalSort, time: fn(&Item) -> u64) -> Vec<Item> {
    let needle = filter.trim().to_ascii_lowercase();
    let mut found: Vec<Item> = items
        .iter()
        .filter(|item| {
            needle.is_empty()
                || item.title.to_ascii_lowercase().contains(&needle)
                || item.subtitle.to_ascii_lowercase().contains(&needle)
                || item.extra.to_ascii_lowercase().contains(&needle)
        })
        .cloned()
        .collect();
    match sort {
        LocalSort::Name => found.sort_by_key(|item| item.title.to_ascii_lowercase()),
        LocalSort::Artist => found.sort_by_key(|item| item.credit().to_ascii_lowercase()),
        LocalSort::Date => found.sort_by_key(|item| std::cmp::Reverse(time(item))),
    }
    found
}

pub fn liked_items(items: &[Item], filter: &str, sort: LocalSort) -> Vec<Item> {
    sorted_local(items, filter, sort, |item| item.liked_at)
}

pub fn recent_items(items: &[Item], filter: &str) -> Vec<Item> {
    sorted_local(items, filter, LocalSort::Date, |item| item.played_at)
}

pub fn usable_queue_width(width: f32) -> f32 {
    if width.is_nan() {
        QUEUE_WIDTH_DEFAULT
    } else {
        width.clamp(QUEUE_WIDTH_MIN, QUEUE_WIDTH_MAX)
    }
}

fn queue_toggle(queue_open: bool, lyrics_open: bool) -> (bool, bool) {
    let queue_open = !queue_open;
    (queue_open, if queue_open { false } else { lyrics_open })
}

fn lyrics_selection(queue_open: bool, open: bool) -> (bool, bool) {
    (if open { queue_open } else { true }, open)
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Route {
    Home,
    Library,
    Search(String),
    Browse(String),
    Section(Target, String),
    Liked,
    Recent,
    Settings,
}

pub enum Load {
    Loading,
    Ready(Box<Page>),
    Failed(String),
}

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpectrumPosition {
    #[default]
    Top,
    Bottom,
}

impl SpectrumPosition {
    pub fn next(self) -> Self {
        match self {
            Self::Top => Self::Bottom,
            Self::Bottom => Self::Top,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MiniLyricsPosition {
    #[default]
    Stage,
    Queue,
}

impl MiniLyricsPosition {
    pub fn next(self) -> Self {
        match self {
            Self::Stage => Self::Queue,
            Self::Queue => Self::Stage,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum LegacyUiScale {
    #[default]
    Auto,
    S125,
    S150,
    S200,
}

fn de_ui_scale<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<f32>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Repr {
        Legacy(LegacyUiScale),
        Relative(Option<f32>),
    }

    match Repr::deserialize(deserializer)? {
        Repr::Legacy(LegacyUiScale::Auto) => Ok(None),
        Repr::Legacy(LegacyUiScale::S125) => Ok(Some(1.25)),
        Repr::Legacy(LegacyUiScale::S150) => Ok(Some(1.5)),
        Repr::Legacy(LegacyUiScale::S200) => Ok(Some(2.0)),
        Repr::Relative(scale) => Ok(scale.and_then(crate::scale::sanitized)),
    }
}

pub fn ui_scale_relative(scale: Option<f32>) -> f32 {
    scale.unwrap_or(1.0)
}

#[allow(dead_code)]
pub fn effective_zoom_factor(user_pref: Option<f32>) -> f32 {
    ui_scale_relative(user_pref)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SidebarHint {
    #[default]
    Pending,
    Later,
    Done,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub volume: f32,
    pub liked: Vec<Item>,
    pub signed_out_liked: Option<Vec<Item>>,
    pub recent: Vec<Item>,
    pub pinned: Vec<Item>,
    pub sidebar: SidebarLayout,
    pub visitor: String,
    pub queue_open: bool,
    pub queue_width: f32,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub account: Option<Account>,
    pub covers: Covers,
    pub queue: Vec<Item>,
    pub unshuffled: Vec<Item>,
    pub current: Option<usize>,
    pub position_ms: u64,
    pub lyrics_open: bool,
    pub lyrics_romanized: bool,
    pub lyrics_translated: bool,
    pub translation_language: String,
    pub mini_lyrics: bool,
    pub mini_lyrics_position: MiniLyricsPosition,
    pub discord: bool,
    pub discord_headline: Headline,
    pub discord_name: String,
    pub hotkeys: bool,
    pub hide_on_close: bool,
    #[serde(deserialize_with = "hotkeys::padded_combos")]
    pub hotkey_combos: [Option<Combo>; hotkeys::COUNT],
    pub overlay: bool,
    pub overlay_opacity: f32,
    pub overlay_position: Option<[f32; 2]>,
    pub overlay_controls: bool,
    pub overlay_next_up: bool,
    pub notes_seen: String,
    pub sidebar_hint_seen: bool,
    pub sidebar_hint: SidebarHint,
    pub browser: String,
    pub beta_updates: bool,
    pub beta_stay: bool,
    pub cover_shape: usize,
    pub spectrum_position: SpectrumPosition,
    pub dynamic_colors: bool,
    pub spectrum_visible: bool,
    pub fast_mode: bool,
    pub album_artwork: bool,
    pub vinyl_visible: bool,
    pub vinyl_rotation: bool,
    pub overlay_cover: bool,
    #[serde(default, deserialize_with = "de_ui_scale")]
    pub ui_scale: Option<f32>,
    pub library_order: Vec<String>,
}

pub enum Words {
    Loading,
    Ready(Lyrics),
    Missing,
    Failed,
}

pub struct Notice {
    pub text: String,
    pub action: Option<(&'static str, Action)>,
    until: Instant,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Covers {
    known: HashMap<String, String>,
    #[serde(skip)]
    wanted: RefCell<Vec<String>>,
}

impl Covers {
    pub fn of<'a>(&'a self, item: &'a Item) -> &'a str {
        if item.video_id.is_empty() || !item.thumb.contains(VIDEO_FRAME_HOST) {
            return &item.thumb;
        }
        match self.known.get(&item.video_id) {
            Some(cover) if !cover.is_empty() => cover,
            Some(_) => &item.thumb,
            None => {
                self.wanted.borrow_mut().push(item.video_id.clone());
                &item.thumb
            }
        }
    }
}

#[derive(Default)]
pub struct SignIn {
    pub cookie: String,
    pub busy: bool,
    pub status: String,
    pub browsers: Vec<auth::Installed>,
    pub chosen: usize,
    pub picking: bool,
    pub confirm: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BrowserStep {
    Choose,
    Warn,
    Launch,
}

fn browser_step(browsers: usize, chosen_closes_by_itself: bool) -> BrowserStep {
    if browsers > 1 {
        BrowserStep::Choose
    } else if browsers == 1 && !chosen_closes_by_itself {
        BrowserStep::Warn
    } else {
        BrowserStep::Launch
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WarningAnswer {
    Cancel,
    Continue,
}

fn answer_warning(sign_in: &mut SignIn, answer: WarningAnswer) -> bool {
    let pending = std::mem::take(&mut sign_in.confirm);
    pending && answer == WarningAnswer::Continue
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            volume: 0.8,
            liked: Vec::new(),
            signed_out_liked: None,
            recent: Vec::new(),
            pinned: Vec::new(),
            sidebar: SidebarLayout::default(),
            visitor: String::new(),
            queue_open: true,
            queue_width: QUEUE_WIDTH_DEFAULT,
            shuffle: false,
            repeat: Repeat::Off,
            account: None,
            covers: Covers::default(),
            queue: Vec::new(),
            unshuffled: Vec::new(),
            current: None,
            position_ms: 0,
            lyrics_open: false,
            lyrics_romanized: false,
            lyrics_translated: false,
            translation_language: translate::system_language(),
            mini_lyrics: true,
            mini_lyrics_position: MiniLyricsPosition::Stage,
            discord: false,
            discord_headline: Headline::App,
            discord_name: String::new(),
            hotkeys: false,
            hide_on_close: false,
            hotkey_combos: hotkeys::standard_combos(),
            overlay: false,
            overlay_opacity: OVERLAY_OPACITY_DEFAULT,
            overlay_position: None,
            overlay_controls: true,
            overlay_next_up: true,
            notes_seen: String::new(),
            sidebar_hint_seen: false,
            sidebar_hint: SidebarHint::Pending,
            browser: String::new(),
            beta_updates: false,
            beta_stay: false,
            cover_shape: 0,
            spectrum_position: SpectrumPosition::Top,
            dynamic_colors: true,
            spectrum_visible: true,
            fast_mode: false,
            album_artwork: true,
            vinyl_visible: true,
            vinyl_rotation: true,
            overlay_cover: true,
            ui_scale: None,
            library_order: Vec::new(),
        }
    }
}

impl Saved {
    fn leave_account(&mut self) {
        self.account = None;
        if let Some(liked) = self.signed_out_liked.take() {
            self.liked = liked;
        }
    }
}

fn share_link(item: &Item) -> String {
    if item.is_song() {
        return format!("https://music.youtube.com/watch?v={}", item.video_id);
    }
    if !item.browse_id.is_empty() {
        return format!("https://music.youtube.com/browse/{}", item.browse_id);
    }
    if !item.artist_id.is_empty() {
        return format!("https://music.youtube.com/channel/{}", item.artist_id);
    }
    if !item.album_id.is_empty() {
        return format!("https://music.youtube.com/browse/{}", item.album_id);
    }
    String::new()
}

#[derive(Clone)]
pub enum Action {
    Go(Route),
    Back,
    Forward,
    Reload,
    ShowAll(usize),
    Play(Vec<Item>, usize),
    ShufflePlay(Vec<Item>),
    Jump(usize),
    PlayNext(Item),
    Enqueue(Item),
    Remove(usize),
    Toggle,
    Stop,
    Next,
    Previous,
    Seek(u64),
    Volume(f32),
    Like(Item),
    Share(Item),
    Pin(Item),
    ToggleSidebarPin(Item),
    SidebarMode(SidebarMode),
    SidebarCompact(bool),
    SidebarCollapsed(bool),
    SidebarWidth(f32),
    SidebarShowLiked(bool),
    SidebarShowRecent(bool),
    SidebarShowFilters(bool),
    SidebarKindFilter(Option<ItemKind>),
    SidebarToggleSearch,
    SidebarFilterChanged(String),
    SidebarReorder(SidebarSlot, DropTarget),
    SidebarMoveStep(SidebarSlot, isize),
    SidebarReset,
    ToggleFolder(String),
    OpenFolderEditor(Option<String>),
    CloseFolderEditor,
    SaveFolder {
        id: Option<String>,
        name: String,
        color: crate::library::FolderColor,
    },
    DeleteFolder(String),
    AddToFolder(String, Item),
    RemoveFromFolder(String, String),
    OpenTagEditor(Item),
    CloseTagEditor,
    AddTag(String, String),
    RemoveTag(String, String),
    LibraryTab(LibraryTab),
    LibraryView(LibraryView),
    LibrarySort(LibrarySort),
    LibraryTag(Option<String>),
    LibraryFolder(Option<String>),
    ToggleQueue,
    QueueWidth(f32),
    ToggleShuffle,
    CycleLocalSort,
    CycleRepeat,
    OpenSignIn,
    CloseSignIn,
    BrowserSignIn,
    ConfirmBrowserSignIn,
    CancelBrowserSignIn,
    CookieSignIn,
    PickBrowser(usize),
    ClosePicker,
    SignOut,
    SwitchAccount(Account),
    Undo,
    GetUpdate,
    OpenRelease,
    OpenNotes,
    CloseNotes,
    CompleteSidebarHint,
    DeferSidebarHint,
    #[cfg_attr(not(any(windows, unix)), allow(dead_code))]
    Pause(bool),
    Move(usize, usize),
    Expand(bool),
    ShowLyrics(bool),
    RomanizeLyrics(bool),
    TranslateLyrics(bool),
    TranslationLanguage(String),
    TranslationKeyTyped(String),
    TranslationKeyKept,
    ClearHistory,
    RestoreHistory(Vec<Item>),
    ShowOnDiscord(bool),
    DiscordHeadline(Headline),
    DiscordName(String),
    VolumeBy(f32),
    GlobalHotkeys(bool),
    HideOnClose(bool),
    Record(Option<Command>),
    ResetHotkeys,
    ToggleOverlay,
    OverlayEnabled(bool),
    OverlayOpacity(f32),
    OverlayMoved([f32; 2]),
    OverlayResetPosition,
    OverlaySnapped,
    OverlayControls(bool),
    OverlayNextUp(bool),
    CycleCoverShape,
    SpectrumPosition(SpectrumPosition),
    DynamicColors(bool),
    SpectrumVisible(bool),
    FastMode(bool),
    AlbumArtwork(bool),
    VinylVisible(bool),
    VinylRotation(bool),
    OverlayCover(bool),
    MiniLyrics(bool),
    MiniLyricsPosition(MiniLyricsPosition),
    FocusSearch,
    UiScale(Option<f32>),
    ScaleStep(i8),
}

pub enum Translation {
    Loading,
    Ready(Vec<Option<String>>),
    Failed(crate::translate::Failure),
}

pub struct FolderEditor {
    pub id: Option<String>,
    pub name: String,
    pub color: crate::library::FolderColor,
    pub hex_draft: String,
    pub focus: bool,
}

pub struct TagEditor {
    pub item: Item,
    pub draft: String,
    pub focus: bool,
}

enum Event {
    Page(Route, Result<Box<Page>, String>),
    Part(u64, usize, Vec<Section>),
    SignedIn(Result<(Account, String), String>),
    AccountRestored(String, Result<Account, String>),
    Library(LibraryParts),
    Accounts(Vec<Account>),
    Liked(Vec<Item>),
    LikeRejected(Item, String),
    Cover(String, Option<String>),
    Release(String),
    Updated(Result<PathBuf, String>),
    Lyrics(String, Result<Option<Lyrics>, String>),
    Translation(String, String, Result<Vec<Option<String>>, crate::translate::Failure>),
    Discord(bool),
    Pressed(Action),
}

pub struct App {
    ctx: egui::Context,
    yt: Arc<Client>,
    events: Receiver<Event>,
    sender: Sender<Event>,
    autoplay: Option<String>,
    home_parts: Vec<(usize, Vec<Section>)>,
    home_load: u64,
    geometry: Option<String>,
    cancel_sign_in: Arc<AtomicBool>,
    restoring_account: bool,
    cover_queue: Vec<String>,
    cover_tried: HashSet<String>,
    pub fetching_all: HashSet<(Route, usize)>,
    cover_lookups: usize,
    media: Option<Media>,
    discord: Option<Discord>,
    hotkeys: Option<Hotkeys>,
    tray: Option<Tray>,
    window: isize,
    fitted: Option<egui::Vec2>,
    requested_inner: Option<egui::Vec2>,
    replaced: Option<Replaced>,
    growing: Option<(Route, usize, usize)>,
    applied_zoom_factor: Option<f32>,
    native_pixels: Option<f32>,
    monitor_fit: Option<f32>,
    playback: Arc<Mutex<Playback>>,
    speaker: Speaker,
    spectrum_view: ui::SpectrumView,
    vinyl_view: ui::VinylView,
    synced: u64,
    pub sign_in: Option<SignIn>,
    library_loaded: Vec<LibrarySource>,
    pub library: Vec<Item>,
    catalog: Arc<Catalog>,
    pub accounts: Vec<Account>,
    pub player: Status,
    pub art: Art,
    pub history: Vec<Route>,
    pub at: usize,
    pub nav_epoch: u64,
    pub pages: HashMap<Route, Load>,
    pub query: String,
    pub local_filter: String,
    pub local_sort: LocalSort,
    pub typed: Option<Instant>,
    pub focus_search: bool,
    pub sidebar_filter: String,
    pub sidebar_search_open: bool,
    pub sidebar_search_focus: bool,
    pub sidebar_kind: Option<ItemKind>,
    pub library_tab: LibraryTab,
    pub library_filter: String,
    pub library_tag: Option<String>,
    pub library_folder: Option<String>,
    pub folder_editor: Option<FolderEditor>,
    pub tag_editor: Option<TagEditor>,
    pub expanded: bool,
    pub lyrics: Option<(String, Words)>,
    pub translation: Option<(String, String, Translation)>,
    pub translation_key: String,
    pub translation_draft: String,
    translations: HashMap<(String, String), Vec<Option<String>>>,
    pub title_bar: ui::TitleBar,
    pub saved: Saved,
    pub notice: Option<Notice>,
    pub update: Option<String>,
    pub updating: bool,
    pub discord_linked: Option<bool>,
    pub hotkey_taken: Vec<Command>,
    pub recording: Option<Command>,
    pub overlay_open: bool,
    pub overlay_origin: Option<[f32; 2]>,
    pub overlay_snapping: bool,
    #[cfg(all(unix, not(target_os = "macos")))]
    pub layer_overlay: std::cell::OnceCell<Option<crate::overlay_wayland::Handle>>,
    pub notes: Vec<String>,
    pub history_notes: Vec<String>,
    pub notes_open: bool,
    pub sidebar_hint_open: bool,
    restart: Option<PathBuf>,
    #[cfg(all(unix, not(target_os = "macos")))]
    parking: bool,
    #[cfg(all(unix, not(target_os = "macos")))]
    fresh_window: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, query: Option<String>, autoplay: bool, updated: bool) -> Self {
        crate::session::remember_window(cc);
        ui::install(&cc.egui_ctx);
        wake::point_at_window(cc.egui_ctx.clone());
        let mut saved = starting_state(cc);
        let returning_user = saved.account.is_some() || !saved.pinned.is_empty() || !saved.recent.is_empty() || !saved.liked.is_empty();
        saved
            .sidebar
            .migrate_with_library_order(&saved.pinned, returning_user, &saved.library_order);
        saved.sidebar.width = usable_sidebar_width(saved.sidebar.width);
        saved.queue_width = usable_queue_width(saved.queue_width);
        saved.ui_scale = saved.ui_scale.and_then(crate::scale::sanitized);
        if saved.sidebar_hint_seen {
            saved.sidebar_hint = SidebarHint::Done;
        }
        crate::motion::set_fast(saved.fast_mode);
        let yt = Arc::new(Client::new(saved.visitor.clone()));
        yt.set_session(auth::load());
        if !yt.signed_in() {
            saved.leave_account();
        }
        yt.act_as(saved.account.as_ref().map_or("", |account| &account.page));
        saved.current = saved.current.filter(|current| *current < saved.queue.len());
        let fresh_version = saved.notes_seen != VERSION && (updated || !saved.notes_seen.is_empty());
        saved.notes_seen = VERSION.to_owned();
        let ctx = cc.egui_ctx.clone();
        let (signals, signaled) = mpsc::channel();
        let mut player = Player::new(yt.clone(), {
            let signals = signals.clone();
            move || {
                let _ = signals.send(Signal::Changed);
            }
        });
        player.set_volume(saved.volume);
        let speaker = Speaker::new(&mut player);
        let status = player.status();
        let playback = Playback::new(player, yt.clone(), signals.clone(), &saved);
        let playback = playback::run(playback, signaled);
        #[cfg(all(unix, not(target_os = "macos")))]
        tray::save_before_forced_exit({
            let playback = playback.clone();
            move || crate::parked::write_playback_of(&playback)
        });
        let (sender, events) = mpsc::channel();
        let media = Media::new(cc, {
            let sender = sender.clone();
            move |action| {
                let _ = sender.send(Event::Pressed(action));
            }
        });
        let discord = saved.discord.then(|| link_discord(&sender));
        let translation_key = auth::load_translation_key().unwrap_or_default();
        let mut app = Self {
            art: Art::new(wake::wake, yt.agent.clone()),
            ctx,
            yt,
            events,
            sender,
            autoplay: query.clone().filter(|_| autoplay),
            home_parts: Vec::new(),
            home_load: 0,
            geometry: cc.storage.and_then(|storage| storage.get_string(WINDOW_KEY)),
            cancel_sign_in: Arc::default(),
            restoring_account: false,
            cover_queue: Vec::new(),
            cover_tried: HashSet::new(),
            fetching_all: HashSet::new(),
            cover_lookups: 0,
            media,
            discord,
            hotkeys: None,
            tray: None,
            window: tray::window_of(cc),
            fitted: None,
            requested_inner: None,
            replaced: None,
            growing: None,
            applied_zoom_factor: None,
            native_pixels: None,
            monitor_fit: None,
            playback,
            speaker,
            spectrum_view: ui::SpectrumView::new(),
            vinyl_view: ui::VinylView::new(),
            synced: 0,
            sign_in: None,
            library_loaded: Vec::new(),
            library: Vec::new(),
            catalog: Arc::new(Catalog::default()),
            accounts: Vec::new(),
            player: status,
            history: vec![Route::Home],
            at: 0,
            nav_epoch: 0,
            pages: HashMap::new(),
            query: String::new(),
            local_filter: String::new(),
            local_sort: LocalSort::Date,
            typed: None,
            focus_search: false,
            sidebar_filter: String::new(),
            sidebar_search_open: false,
            sidebar_search_focus: false,
            sidebar_kind: None,
            library_tab: LibraryTab::All,
            library_filter: String::new(),
            library_tag: None,
            library_folder: None,
            folder_editor: None,
            tag_editor: None,
            expanded: false,
            lyrics: None,
            translation: None,
            translation_key: translation_key.clone(),
            translation_draft: translation_key,
            translations: HashMap::new(),
            title_bar: ui::TitleBar::new(cc),
            saved,
            notice: None,
            update: None,
            updating: false,
            discord_linked: None,
            hotkey_taken: Vec::new(),
            recording: None,
            overlay_open: false,
            overlay_origin: None,
            overlay_snapping: false,
            #[cfg(all(unix, not(target_os = "macos")))]
            layer_overlay: std::cell::OnceCell::new(),
            notes: release_notes(RELEASE_NOTES),
            history_notes: release_notes(HISTORY_NOTES),
            notes_open: fresh_version,
            sidebar_hint_open: false,
            restart: None,
            #[cfg(all(unix, not(target_os = "macos")))]
            parking: false,
            #[cfg(all(unix, not(target_os = "macos")))]
            fresh_window: false,
        };
        match query {
            Some(query) => {
                app.query = query.clone();
                app.go(Route::Search(query));
            }
            None => app.ensure(&Route::Home),
        }
        app.restart_hotkeys();
        app.restart_tray();
        app.load_library();
        auth::secure_session_storage();
        auth::remove_leftover_sign_in_profiles();
        #[cfg(windows)]
        if app.yt.signed_in() && app.saved.account.is_some() && app.saved.sidebar_hint == SidebarHint::Later {
            app.sidebar_hint_open = true;
        }
        app.restore_account();
        app.background(|yt| {
            yt.refresh_clients();
            let latest = yt.agent.head(LATEST_RELEASE).call().ok()?;
            newer_version(latest.get_url(), VERSION).map(Event::Release)
        });
        app
    }

    fn collect_saved(&mut self) {
        self.saved.visitor = self.yt.visitor();
        let playback = self.playback.clone();
        let mut playback = playback.lock().unwrap();
        self.sync(&mut playback);
        self.saved.position_ms = playback.position_ms();
    }

    fn publish_presence(&mut self) {
        let item = self.saved.current.and_then(|current| self.saved.queue.get(current));
        let playing = item.is_some() && !self.player.paused();
        let (position_ms, duration_ms) = (self.player.position_ms(), self.player.duration_ms());
        if let Some(media) = &mut self.media {
            #[cfg(all(unix, not(target_os = "macos")))]
            media.set_volume(self.saved.volume);
            media.show(item, playing, position_ms, duration_ms);
        }
        if let Some(discord) = self.discord.as_mut().filter(|_| !self.player.loading()) {
            let track = item.filter(|_| playing).map(|item| (item, self.saved.covers.of(item)));
            let (headline, name) = (self.saved.discord_headline, &self.saved.discord_name);
            discord.show(track, headline, name, position_ms, duration_ms);
        }
    }

    fn notify(&mut self, text: impl Into<String>) {
        self.offer(text, None, NOTICE_TIME);
    }

    fn offer(&mut self, text: impl Into<String>, action: Option<(&'static str, Action)>, lasts: Duration) {
        self.replaced = None;
        self.notice = Some(Notice {
            text: text.into(),
            action,
            until: Instant::now() + lasts,
        });
    }

    fn background(&self, work: impl FnOnce(&Client) -> Option<Event> + Send + 'static) {
        let (yt, sender) = (self.yt.clone(), self.sender.clone());
        std::thread::spawn(move || {
            if let Some(event) = work(&yt) {
                let _ = sender.send(event);
                wake::wake();
            }
        });
    }

    fn look_up_lyrics(&mut self) {
        if !self.saved.lyrics_open {
            return;
        }
        let Some(song) = self.now_playing() else {
            return;
        };
        if self.lyrics.as_ref().is_some_and(|(known, _)| *known == song.video_id) {
            return;
        }
        if self.player.loading() {
            self.lyrics = None;
            return;
        }
        let (song, seconds) = (song.clone(), self.player.duration_ms() / 1000);
        self.lyrics = Some((song.video_id.clone(), Words::Loading));
        self.background(move |yt| {
            let found = yt.lyrics(&song, seconds);
            Some(Event::Lyrics(song.video_id, found))
        });
    }

    fn look_up_translation(&mut self) {
        let wanted = self.saved.lyrics_translated && self.saved.lyrics_open && self.expanded && !self.translation_key.is_empty();
        if !wanted {
            return;
        }
        let (video_id, lines) = match &self.lyrics {
            Some((video_id, Words::Ready(lyrics))) => (
                video_id.clone(),
                lyrics.lines.iter().map(|(_, line)| line.clone()).collect::<Vec<_>>(),
            ),
            _ => return,
        };
        let target = self.saved.translation_language.clone();
        if self
            .translation
            .as_ref()
            .is_some_and(|(known, language, _)| *known == video_id && *language == target)
        {
            return;
        }
        if let Some(done) = self.translations.get(&(video_id.clone(), target.clone())) {
            self.translation = Some((video_id, target, Translation::Ready(done.clone())));
            return;
        }
        let key = self.translation_key.clone();
        self.translation = Some((video_id.clone(), target.clone(), Translation::Loading));
        self.background(move |yt| {
            let found = match translate::read_cache(&video_id, &target, lines.len()) {
                Some(stored) => Ok(stored),
                None => {
                    let texts: Vec<&str> = lines.iter().map(String::as_str).collect();
                    let fresh = translate::translate(&yt.agent, &key, &texts, &target);
                    if let Ok(done) = &fresh {
                        translate::write_cache(&video_id, &target, done);
                    }
                    fresh
                }
            };
            Some(Event::Translation(video_id, target, found))
        });
    }

    fn look_up_covers(&mut self) {
        for video_id in self.saved.covers.wanted.take() {
            if self.cover_tried.insert(video_id.clone()) {
                self.cover_queue.push(video_id);
            }
        }
        if self.cover_queue.len() > QUEUED_COVERS {
            let skipped = self.cover_queue.remove(0);
            self.cover_tried.remove(&skipped);
        }
        while self.cover_lookups < COVER_LOOKUPS {
            let Some(video_id) = self.cover_queue.pop() else { break };
            self.cover_lookups += 1;
            self.background(move |yt| {
                let cover = yt.cover(&video_id).ok();
                Some(Event::Cover(video_id, cover))
            });
        }
    }

    fn load_library(&self) {
        if self.yt.signed_in() {
            self.background(|yt| yt.library().ok().map(Event::Library));
            self.background(|yt| yt.liked().ok().map(Event::Liked));
            self.background(|yt| yt.accounts().ok().map(Event::Accounts));
        }
    }

    fn restore_account(&mut self) {
        let Some(session) = self
            .yt
            .session()
            .filter(|_| self.saved.account.is_none() && !self.restoring_account)
        else {
            return;
        };
        self.restoring_account = true;
        self.background(move |yt| Some(Event::AccountRestored(session, yt.current_account())));
    }

    fn refresh(&mut self) {
        self.pages.clear();
        self.library.clear();
        self.library_loaded.clear();
        self.ensure(&self.route().clone());
        self.load_library();
        self.restore_account();
    }

    fn start_sign_in(&mut self, status: &str, cookie: impl FnOnce() -> Result<String, String> + Send + 'static) {
        if let Some(sign_in) = &mut self.sign_in {
            sign_in.busy = true;
            sign_in.status = status.to_owned();
        }
        self.background(move |yt| {
            let signed = cookie().and_then(|cookie| Ok((yt.sign_in(cookie.clone())?, yt.session().unwrap_or(cookie))));
            Some(Event::SignedIn(signed))
        });
    }

    fn launch_browser_sign_in(&mut self) {
        if let Some(sign_in) = &mut self.sign_in {
            sign_in.confirm = false;
        }
        self.cancel_sign_in.store(true, Relaxed);
        self.cancel_sign_in = Arc::default();
        let cancel = self.cancel_sign_in.clone();
        let browser = self
            .sign_in
            .as_ref()
            .and_then(|sign_in| sign_in.browsers.get(sign_in.chosen).cloned());
        let status = if browser.as_ref().is_some_and(|browser| !browser.closes_by_itself()) {
            "Finish signing in in the browser window, then close it."
        } else {
            "Finish signing in in the browser window. It closes by itself."
        };
        self.start_sign_in(status, move || auth::browser_sign_in(&cancel, &browser.ok_or(auth::NO_BROWSER)?));
    }

    fn sign_out(&mut self) {
        auth::forget();
        self.leave_session();
    }

    fn leave_session(&mut self) {
        self.yt.set_session(None);
        self.yt.act_as("");
        self.accounts.clear();
        self.saved.leave_account();
        self.refresh();
    }

    pub fn ui_scale(&self) -> Option<f32> {
        let native = self.native_pixels.unwrap_or(1.0);
        Some(crate::scale::compose(
            self.desktop_scale(native),
            self.saved.ui_scale,
            self.monitor_fit_or_unknown(),
        ))
    }

    pub fn relative_fit(&self) -> f32 {
        let absolute = crate::scale::largest_option_up_to(self.monitor_fit_or_unknown());
        (absolute / self.desktop_scale(self.native_pixels.unwrap_or(1.0))).clamp(crate::scale::RELATIVE_MIN, crate::scale::RELATIVE_MAX)
    }

    fn desktop_scale(&self, native: f32) -> f32 {
        if native > 1.0 { native } else { crate::scale::detected() }
    }

    fn monitor_fit_or_unknown(&self) -> f32 {
        self.monitor_fit.unwrap_or(crate::scale::UNKNOWN_FIT)
    }

    fn step_scale(&mut self, direction: i8) {
        let fit = self.relative_fit();
        let options: Vec<f32> = crate::scale::RELATIVE.into_iter().filter(|scale| *scale <= fit + 0.01).collect();
        let current = self.saved.ui_scale.unwrap_or(1.0);
        let at = options
            .iter()
            .position(|scale| (*scale - current).abs() < 0.01)
            .unwrap_or_else(|| options.iter().rposition(|scale| *scale <= current + 0.01).unwrap_or(0));
        let next = (at as i32 + direction as i32).clamp(0, options.len().saturating_sub(1) as i32) as usize;
        if let Some(scale) = options.get(next).copied() {
            self.saved.ui_scale = Some(scale);
            self.applied_zoom_factor = None;
            self.notify(format!("Interface scale {}", crate::scale::label(scale)));
        }
    }

    pub fn catalog(&self) -> Arc<Catalog> {
        self.catalog.clone()
    }

    fn rebuild_catalog(&mut self) {
        let cached = self.saved.sidebar.cached_items(&self.library_loaded);
        self.catalog = Arc::new(Catalog::with_cache(&self.saved.pinned, &self.library, &cached));
    }

    fn home_page(&self, partial: bool) -> Page {
        let mut sections: Vec<Section> = self.home_parts.iter().flat_map(|(_, sections)| sections.iter().cloned()).collect();
        if let Some(at) = sections.iter().position(|section| section.title == QUICK_PICKS) {
            sections[..=at].rotate_right(1);
        }
        Page {
            header: None,
            sections,
            partial,
        }
    }

    pub fn route(&self) -> &Route {
        &self.history[self.at]
    }

    pub fn now_playing(&self) -> Option<&Item> {
        self.saved.queue.get(self.saved.current?)
    }

    pub fn spectrum_bands(&self) -> &[u8; crate::spectrum::BANDS] {
        self.spectrum_view.bands()
    }

    pub fn spectrum_opacity(&self) -> f32 {
        self.spectrum_view.opacity()
    }

    pub fn vinyl_phase(&self) -> f32 {
        self.vinyl_view.phase()
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    pub fn http_agent(&self) -> ureq::Agent {
        self.yt.agent.clone()
    }

    pub fn playing(&self) -> bool {
        self.saved.current.is_some() && !self.player.paused()
    }

    fn ensure(&mut self, route: &Route) {
        if self.pages.contains_key(route) || matches!(route, Route::Liked | Route::Recent | Route::Settings | Route::Library) {
            return;
        }
        if self.pages.len() >= CACHED_PAGES {
            let kept = &self.history[self.history.len().saturating_sub(PAGES_KEPT_ON_TRIM)..];
            self.pages.retain(|cached, _| kept.contains(cached));
        }
        if !self.fetching_all.insert((route.clone(), 0)) {
            return;
        }
        self.pages.insert(route.clone(), Load::Loading);
        let mut seeds: Vec<Item> = Vec::new();
        let wanted = if self.yt.signed_in() { 0 } else { HOME_SEEDS };
        for item in self.saved.recent.iter().chain(&self.saved.liked) {
            if seeds.len() < wanted && !seeds.iter().any(|seed| seed.subtitle == item.subtitle) {
                seeds.push(item.clone());
            }
        }
        if *route == Route::Home {
            self.home_load += 1;
            self.home_parts.clear();
        }
        let load = self.home_load;
        let (yt, sender, route) = (self.yt.clone(), self.sender.clone(), route.clone());
        std::thread::spawn(move || {
            let emit = |order: usize, sections: Vec<Section>| {
                let _ = sender.send(Event::Part(load, order, sections));
                wake::wake();
            };
            let result = match &route {
                Route::Home => yt.home(&seeds, &emit).map(|()| Page::default()),
                Route::Search(query) => yt.search(query),
                Route::Browse(id) => yt.browse(id, &|page| {
                    let _ = sender.send(Event::Page(route.clone(), Ok(Box::new(page.clone()))));
                    wake::wake();
                }),
                Route::Section(target, title) => yt.full_section(target).map(|items| Page {
                    sections: vec![Section {
                        title: title.clone(),
                        layout: Layout::Tracks,
                        items,
                        all: None,
                        brief: None,
                    }],
                    ..Page::default()
                }),
                Route::Liked | Route::Recent | Route::Settings | Route::Library => return,
            };
            let _ = sender.send(Event::Page(route, result.map(Box::new)));
            wake::wake();
        });
    }

    fn go(&mut self, route: Route) {
        if *self.route() == route {
            return;
        }
        self.nav_epoch = self.nav_epoch.wrapping_add(1);
        self.local_filter.clear();
        if matches!((self.route(), &route), (Route::Search(_), Route::Search(_))) {
            self.history[self.at] = route;
        } else {
            self.history.truncate(self.at + 1);
            self.history.push(route);
            self.at += 1;
        }
        self.ensure(&self.route().clone());
    }

    fn step(&mut self, at: usize) {
        if at != self.at {
            self.nav_epoch = self.nav_epoch.wrapping_add(1);
        }
        self.at = at;
        let route = self.route().clone();
        if let Route::Search(query) = &route {
            self.query = query.clone();
        }
        self.ensure(&route);
    }

    fn growing_list(&self, items: &[Item]) -> Option<(Route, usize, usize)> {
        let Some(Load::Ready(page)) = self.pages.get(self.route()) else {
            return None;
        };
        let first = items.first().map(|item| &item.video_id);
        let at = page
            .sections
            .iter()
            .position(|section| section.items.first().map(|item| &item.video_id) == first)?;
        page.partial.then(|| (self.route().clone(), at, page.sections[at].items.len()))
    }

    fn grow_queue(&mut self, route: &Route, page: &Page, playback: &mut Playback) {
        let Some((from, at, offered)) = &mut self.growing else { return };
        if from != route {
            return;
        }
        let Some(section) = page.sections.get(*at) else { return };
        let fresh = section.items.iter().skip(*offered).filter(|item| item.is_song()).cloned();
        *offered = section.items.len();
        playback.extend(fresh);
        if !page.partial {
            self.growing = None;
        }
    }

    fn play(&mut self, playback: &mut Playback, items: Vec<Item>, index: usize) {
        self.growing = None;
        if let Some(replaced) = playback.play(items, index) {
            self.offer("Queue replaced", Some(("Undo", Action::Undo)), NOTICE_TIME);
            self.replaced = Some(replaced);
        }
    }

    fn sync(&mut self, playback: &mut Playback) {
        self.saved.volume = playback.player.volume();
        for mut item in playback.take_started() {
            item.played_at = now_millis();
            self.saved.recent.retain(|recent| recent.video_id != item.video_id);
            self.saved.recent.insert(0, item);
        }
        self.saved.recent.truncate(RECENT_LIMIT);
        if let Some(message) = playback.take_problem() {
            self.notify(message);
        }
        if playback.version() != self.synced {
            self.synced = playback.version();
            self.saved.queue = playback.queue().to_vec();
            self.saved.unshuffled = playback.unshuffled().to_vec();
            self.saved.current = playback.current();
            self.saved.repeat = playback.repeat();
            self.saved.shuffle = playback.shuffle();
        }
    }

    fn drain(&mut self, playback: &mut Playback) -> Option<Duration> {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Part(load, order, sections) if load == self.home_load => {
                    self.home_parts.push((order, sections));
                    self.home_parts.sort_by_key(|(order, _)| *order);
                    self.pages.insert(Route::Home, Load::Ready(Box::new(self.home_page(true))));
                }
                Event::Part(..) => {}
                Event::Page(Route::Home, result) => {
                    self.fetching_all.remove(&(Route::Home, 0));
                    let page = self.home_page(false);
                    let load = match result {
                        Err(message) if page.sections.is_empty() => Load::Failed(message),
                        _ => Load::Ready(Box::new(page)),
                    };
                    self.pages.insert(Route::Home, load);
                }
                Event::Page(route, Ok(page)) => {
                    self.fetching_all.remove(&(route.clone(), 0));
                    let wanted = matches!(&route, Route::Search(query) if self.autoplay.as_ref() == Some(query));
                    let first = page.songs().into_iter().next().filter(|_| wanted);
                    self.grow_queue(&route, &page, playback);
                    self.pages.insert(route, Load::Ready(page));
                    if let Some(song) = first {
                        self.autoplay = None;
                        self.play(playback, vec![song], 0);
                    }
                }
                Event::Page(route, Err(message)) => {
                    self.fetching_all.remove(&(route.clone(), 0));
                    self.pages.insert(route, Load::Failed(message));
                }
                Event::Library(parts) => {
                    for (source, items) in &parts {
                        if items.is_some() && !self.library_loaded.contains(source) {
                            self.library_loaded.push(*source);
                        }
                    }
                    self.library = library::merge_library(&self.library, parts);
                    self.saved
                        .sidebar
                        .reconcile(&self.saved.pinned, &self.library, &self.library_loaded);
                    self.rebuild_catalog();
                }
                Event::Translation(video_id, target, found) => {
                    let lines = match found {
                        Ok(lines) => lines,
                        Err(failure) => {
                            if self
                                .translation
                                .as_ref()
                                .is_some_and(|(song, lang, _)| song == &video_id && lang == &target)
                            {
                                self.translation = Some((video_id, target, Translation::Failed(failure)));
                            }
                            continue;
                        }
                    };
                    self.translations.insert((video_id.clone(), target.clone()), lines.clone());
                    if self.translations.len() > 30
                        && let Some(oldest) = self.translations.keys().next().cloned()
                    {
                        self.translations.remove(&oldest);
                    }
                    if self
                        .translation
                        .as_ref()
                        .is_some_and(|(song, lang, _)| song == &video_id && lang == &target)
                    {
                        self.translation = Some((video_id, target, Translation::Ready(lines)));
                    }
                }
                Event::Accounts(accounts) if self.yt.signed_in() => self.accounts = accounts,
                Event::Accounts(_) => {}
                Event::Liked(items) if self.yt.signed_in() => {
                    let shown = std::mem::replace(&mut self.saved.liked, items);
                    self.saved.signed_out_liked.get_or_insert(shown);
                }
                Event::Liked(_) => {}
                Event::LikeRejected(item, message) => {
                    if self.yt.signed_in() {
                        toggle(&mut self.saved.liked, item);
                    }
                    self.notify(message);
                }
                Event::Cover(video_id, cover) => {
                    self.cover_lookups -= 1;
                    if self.saved.covers.known.len() >= REMEMBERED_COVERS {
                        self.saved.covers.known.clear();
                    }
                    if let Some(cover) = cover {
                        self.saved.covers.known.insert(video_id, cover);
                    }
                }
                Event::SignedIn(Ok((account, cookie))) if self.sign_in.is_some() => {
                    let stored = auth::store(&cookie);
                    if let Err(message) = &stored {
                        self.notify(message.clone());
                    }
                    self.saved.account = Some(account);
                    self.sign_in = None;
                    self.refresh();
                    #[cfg(windows)]
                    if stored.is_ok() && self.saved.sidebar_hint != SidebarHint::Done {
                        self.sidebar_hint_open = true;
                    }
                }
                Event::AccountRestored(asked_with, restored) => {
                    self.restoring_account = false;
                    let same_session = self.yt.session().is_some_and(|now| auth::same_login(&now, &asked_with));
                    #[allow(unused_variables)]
                    let restored_ok = restored.is_ok();
                    match restored {
                        Ok(account) if same_session && self.saved.account.is_none() => self.saved.account = Some(account),
                        Err(message) if same_session => eprintln!("Could not confirm the saved YouTube sign-in: {message}"),
                        _ => {}
                    }
                    #[cfg(windows)]
                    if restored_ok && same_session && self.saved.sidebar_hint == SidebarHint::Later {
                        self.sidebar_hint_open = true;
                    }
                }
                Event::SignedIn(Ok(_)) => self.yt.set_session(None),
                Event::SignedIn(Err(message)) => {
                    if let Some(sign_in) = &mut self.sign_in {
                        sign_in.busy = false;
                        sign_in.status = message;
                    }
                }
                Event::Discord(linked) => self.discord_linked = Some(linked),
                Event::Pressed(action) => self.apply(action, playback),
                Event::Lyrics(video_id, found) => {
                    if let Some((_, words)) = self.lyrics.as_mut().filter(|(wanted, _)| *wanted == video_id) {
                        *words = match found {
                            Ok(Some(lyrics)) => Words::Ready(lyrics),
                            Ok(None) => Words::Missing,
                            Err(_) => Words::Failed,
                        };
                    }
                }
                Event::Release(version) => {
                    self.offer(
                        format!("{APP_NAME} {version} is out"),
                        Some(("Update", Action::GetUpdate)),
                        UPDATE_NOTICE_TIME,
                    );
                    self.update = Some(version);
                }
                Event::Updated(Ok(program)) => {
                    self.restart = Some(program);
                    tray::begin_quit();
                    self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Event::Updated(Err(reason)) => {
                    self.updating = false;
                    let page = Some(("Download page", Action::OpenRelease));
                    self.offer(format!("The update did not install: {reason}"), page, UPDATE_NOTICE_TIME);
                }
            }
        }
        if let Some(rejected) = self.yt.take_expired() {
            auth::forget_if_stored(&rejected);
            self.leave_session();
            self.notify("Your YouTube session ended. Sign in again.");
        }
        let mut repaint_after = None;
        if let Some(typed) = self.typed {
            if typed.elapsed() >= SEARCH_DEBOUNCE {
                self.typed = None;
                let query = self.query.trim().to_owned();
                if !query.is_empty() {
                    self.go(Route::Search(query));
                }
            } else {
                repaint_after = Some(SEARCH_DEBOUNCE - typed.elapsed());
            }
        }
        if let Some(notice) = &self.notice {
            let left = notice.until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                self.notice = None;
                self.replaced = None;
            } else {
                repaint_after = Some(repaint_after.map_or(left, |sooner| sooner.min(left)));
            }
        }
        repaint_after
    }

    fn restart_hotkeys(&mut self) {
        self.hotkeys = None;
        self.hotkey_taken.clear();
        if !self.saved.hotkeys || self.recording.is_some() {
            return;
        }
        let bindings = Command::ALL
            .into_iter()
            .filter_map(|command| Some((command, self.saved.hotkey_combos[command as usize]?)))
            .collect();
        let sender = self.sender.clone();
        let press = move |command: Command| {
            let _ = sender.send(Event::Pressed(command.action()));
            wake::wake();
        };
        if let Some((hotkeys, taken)) = Hotkeys::start(bindings, press) {
            self.hotkeys = Some(hotkeys);
            self.hotkey_taken = taken;
        }
    }

    fn restart_tray(&mut self) {
        self.tray = None;
        if !self.saved.hide_on_close {
            return;
        }
        self.tray = Tray::start(self.window, self.ctx.clone());
    }

    fn set_recording(&mut self, command: Option<Command>) {
        if self.recording != command {
            self.recording = command;
            self.restart_hotkeys();
        }
    }

    fn bind(&mut self, command: Command, combo: Option<Combo>) {
        for other in &mut self.saved.hotkey_combos {
            if combo.is_some() && *other == combo {
                *other = None;
            }
        }
        self.saved.hotkey_combos[command as usize] = combo;
        self.restart_hotkeys();
    }

    fn record(&mut self, ctx: &egui::Context) -> bool {
        if *self.route() != Route::Settings {
            self.set_recording(None);
        }
        let Some(command) = self.recording else {
            return false;
        };
        let pressed = ctx.input_mut(|input| {
            let pressed = input.events.iter().find_map(|event| match event {
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => Some((*key, *modifiers)),
                _ => None,
            });
            input
                .events
                .retain(|event| !matches!(event, egui::Event::Key { .. } | egui::Event::Text(_)));
            pressed
        });
        match pressed {
            Some((Key::Escape, _)) => self.set_recording(None),
            Some((Key::Backspace | Key::Delete, _)) => {
                self.set_recording(None);
                self.bind(command, None);
            }
            Some((key, modifiers)) => {
                if let Some(combo) = Combo::from_input(key, modifiers) {
                    self.set_recording(None);
                    self.bind(command, Some(combo));
                }
            }
            None => {}
        }
        true
    }

    fn shortcuts(&mut self, ctx: &egui::Context) -> Vec<Action> {
        let mut out = Vec::new();
        let free = !ctx.wants_keyboard_input() && ctx.memory(|memory| memory.focused().is_none());
        ctx.input_mut(|input| {
            if input.consume_key(Modifiers::COMMAND, Key::K) || (free && input.consume_key(Modifiers::NONE, Key::Slash)) {
                self.focus_search = true;
            }
            if input.consume_key(Modifiers::ALT, Key::ArrowLeft) || input.pointer.button_pressed(PointerButton::Extra1) {
                out.push(Action::Back);
            }
            if input.consume_key(Modifiers::ALT, Key::ArrowRight) || input.pointer.button_pressed(PointerButton::Extra2) {
                out.push(Action::Forward);
            }
            if input.consume_key(Modifiers::COMMAND, Key::R) || input.consume_key(Modifiers::NONE, Key::F5) {
                out.push(Action::Reload);
            }
            if input.consume_key(Modifiers::COMMAND, Key::ArrowRight) {
                out.push(Action::Next);
            }
            if input.consume_key(Modifiers::COMMAND, Key::ArrowLeft) {
                out.push(Action::Previous);
            }
            if free && input.consume_key(Modifiers::NONE, Key::Space) {
                out.push(Action::Toggle);
            }
            if free && input.consume_key(Modifiers::COMMAND, Key::Z) {
                out.push(Action::Undo);
            }
            if input.consume_key(Modifiers::COMMAND, Key::Plus) || input.consume_key(Modifiers::COMMAND, Key::Equals) {
                out.push(Action::ScaleStep(1));
            }
            if input.consume_key(Modifiers::COMMAND, Key::Minus) {
                out.push(Action::ScaleStep(-1));
            }
            if input.consume_key(Modifiers::COMMAND, Key::Num0) {
                out.push(Action::UiScale(None));
            }
            if self.expanded && free && input.consume_key(Modifiers::NONE, Key::Escape) {
                out.push(Action::Expand(false));
            }
        });
        out
    }

    fn apply(&mut self, action: Action, playback: &mut Playback) {
        match action {
            Action::Go(route) => {
                self.expanded = false;
                self.go(route);
            }
            Action::Back if self.expanded => self.expanded = false,
            Action::Back if self.at > 0 => self.step(self.at - 1),
            Action::Forward if self.at + 1 < self.history.len() => self.step(self.at + 1),
            Action::Back | Action::Forward => {}
            Action::ShowAll(at) => {
                let route = self.route().clone();
                let found = match self.pages.get(&route) {
                    Some(Load::Ready(page)) => page
                        .sections
                        .get(at)
                        .and_then(|section| section.all.clone().map(|target| (target, section.title.clone()))),
                    _ => None,
                };
                if let Some((target, title)) = found {
                    self.go(Route::Section(target, title));
                }
            }
            Action::Reload => {
                let route = self.route().clone();
                self.pages.remove(&route);
                self.ensure(&route);
            }
            Action::Play(items, index) => {
                let growing = self.growing_list(&items);
                self.play(playback, items, index);
                self.growing = growing;
            }
            Action::Jump(index) => playback.play_index(index),
            Action::PlayNext(item) => playback.play_next(item),
            Action::Enqueue(item) => playback.enqueue(item),
            Action::Remove(index) => playback.remove(index),
            Action::Toggle | Action::Next | Action::Previous | Action::Seek(_) | Action::Pause(_) => playback.press(action),
            Action::Stop => {
                self.expanded = false;
                playback.press(action);
            }
            Action::Volume(volume) => {
                self.saved.volume = volume.clamp(0.0, 1.0);
                playback.player.set_volume(self.saved.volume);
            }
            Action::VolumeBy(step) => self.apply(Action::Volume(self.saved.volume + step), playback),
            Action::GlobalHotkeys(enabled) => {
                self.saved.hotkeys = enabled;
                self.recording = None;
                self.restart_hotkeys();
            }
            Action::HideOnClose(enabled) => {
                self.saved.hide_on_close = enabled;
                self.restart_tray();
            }
            Action::Record(command) => self.set_recording(command),
            Action::ResetHotkeys => {
                self.saved.hotkey_combos = hotkeys::standard_combos();
                self.recording = None;
                self.restart_hotkeys();
            }
            Action::ToggleOverlay => {
                self.overlay_open = overlay_after_toggle(self.saved.overlay, self.overlay_open);
                self.overlay_origin = self.saved.overlay_position;
            }
            Action::OverlayEnabled(enabled) => {
                self.saved.overlay = enabled;
                self.overlay_open = false;
            }
            Action::OverlayOpacity(opacity) => self.saved.overlay_opacity = usable_opacity(opacity),
            Action::OverlayMoved(position) => self.saved.overlay_position = Some(position),
            Action::OverlayResetPosition => {
                self.saved.overlay_position = None;
                self.overlay_origin = None;
                self.overlay_snapping = self.overlay_open;
            }
            Action::OverlaySnapped => self.overlay_snapping = false,
            Action::OverlayControls(shown) => self.saved.overlay_controls = shown,
            Action::OverlayNextUp(shown) => self.saved.overlay_next_up = shown,
            Action::CycleCoverShape => self.saved.cover_shape = (self.saved.cover_shape + 1) % expressive::COVER_SHAPES.len(),
            Action::SpectrumPosition(position) => self.saved.spectrum_position = position,
            Action::DynamicColors(enabled) => self.saved.dynamic_colors = enabled,
            Action::SpectrumVisible(shown) => self.saved.spectrum_visible = shown,
            Action::FastMode(enabled) => {
                self.saved.fast_mode = enabled;
                crate::motion::set_fast(enabled);
            }
            Action::AlbumArtwork(shown) => self.saved.album_artwork = shown,
            Action::VinylVisible(shown) => self.saved.vinyl_visible = shown,
            Action::VinylRotation(enabled) => self.saved.vinyl_rotation = enabled,
            Action::OverlayCover(shown) => self.saved.overlay_cover = shown,
            Action::MiniLyrics(shown) => self.saved.mini_lyrics = shown,
            Action::MiniLyricsPosition(position) => self.saved.mini_lyrics_position = position,
            Action::Like(item) => {
                let liked = !self.saved.liked.iter().any(|known| known.key() == item.key());
                let mut item = item;
                if liked {
                    item.liked_at = now_millis();
                }
                toggle(&mut self.saved.liked, item.clone());
                if self.yt.signed_in() && item.is_song() {
                    self.background(move |yt| {
                        let problem = yt.rate(&item.video_id, liked).err()?;
                        Some(Event::LikeRejected(item, format!("Like not saved. {problem}")))
                    });
                }
            }
            Action::Share(item) => {
                let link = share_link(&item);
                if link.is_empty() {
                    return;
                }
                self.ctx.copy_text(link);
                self.notify("Copied share link");
            }
            Action::Pin(item) => {
                let was_saved = self.saved.pinned.iter().any(|known| known.key() == item.key());
                toggle(&mut self.saved.pinned, item.clone());
                self.rebuild_catalog();
                if was_saved {
                    if !self.library.iter().any(|remote| remote.browse_id == item.browse_id) {
                        self.saved.sidebar.unpin_item(&item.browse_id);
                    }
                    self.notify("Removed from library");
                } else {
                    let action = (!self.saved.sidebar.shows_in_sidebar(&item.browse_id))
                        .then_some(("Add to sidebar", Action::ToggleSidebarPin(item)));
                    self.offer("Saved to library", action, NOTICE_TIME);
                }
            }
            Action::ToggleQueue => {
                let (queue_open, lyrics_open) = queue_toggle(self.saved.queue_open, self.saved.lyrics_open);
                self.saved.queue_open = queue_open;
                self.saved.lyrics_open = lyrics_open;
            }
            Action::ShufflePlay(mut items) => {
                playback::shuffle(&mut items);
                self.play(playback, items, 0);
            }
            Action::ToggleShuffle => playback.toggle_shuffle(),
            Action::CycleLocalSort => self.local_sort = self.local_sort.next(),
            Action::CycleRepeat => playback.cycle_repeat(),
            Action::OpenSignIn => {
                let browsers = auth::installed_browsers();
                let chosen = auth::chosen_index(&browsers, &self.saved.browser);
                self.sign_in = Some(SignIn {
                    browsers,
                    chosen,
                    ..SignIn::default()
                });
            }
            Action::PickBrowser(at) => {
                let picked = self.sign_in.as_ref().and_then(|sign_in| {
                    let browser = sign_in.browsers.get(at)?;
                    Some((browser.name, browser.asks_to_close_window()))
                });
                if let Some((name, warn)) = picked {
                    if let Some(sign_in) = &mut self.sign_in {
                        sign_in.chosen = at;
                        sign_in.picking = false;
                        sign_in.confirm = warn;
                    }
                    self.saved.browser = name.to_owned();
                    if !warn {
                        self.launch_browser_sign_in();
                    }
                }
            }
            Action::ClosePicker => {
                if let Some(sign_in) = &mut self.sign_in {
                    sign_in.picking = false;
                }
            }
            Action::CloseSignIn => {
                self.cancel_sign_in.store(true, Relaxed);
                self.sign_in = None;
            }
            Action::BrowserSignIn => {
                let step = self
                    .sign_in
                    .as_ref()
                    .map(|sign_in| {
                        browser_step(
                            sign_in.browsers.len(),
                            sign_in.browsers.get(sign_in.chosen).is_some_and(auth::Installed::closes_by_itself),
                        )
                    })
                    .unwrap_or(BrowserStep::Launch);
                match step {
                    BrowserStep::Choose => {
                        if let Some(sign_in) = &mut self.sign_in {
                            sign_in.picking = true;
                        }
                    }
                    BrowserStep::Warn => {
                        if let Some(sign_in) = &mut self.sign_in {
                            sign_in.confirm = true;
                        }
                    }
                    BrowserStep::Launch => self.launch_browser_sign_in(),
                }
            }
            Action::ConfirmBrowserSignIn => {
                let go = self
                    .sign_in
                    .as_mut()
                    .is_some_and(|sign_in| answer_warning(sign_in, WarningAnswer::Continue));
                if go {
                    self.launch_browser_sign_in();
                }
            }
            Action::CancelBrowserSignIn => {
                if let Some(sign_in) = &mut self.sign_in {
                    answer_warning(sign_in, WarningAnswer::Cancel);
                }
            }
            Action::CookieSignIn => {
                let pasted = self.sign_in.as_ref().map(|sign_in| sign_in.cookie.clone()).unwrap_or_default();
                self.start_sign_in("Checking with YouTube.", move || auth::clean_cookie(&pasted));
            }
            Action::SignOut => self.sign_out(),
            Action::SwitchAccount(account) => {
                self.yt.act_as(&account.page);
                self.saved.account = Some(account);
                self.refresh();
            }
            Action::Undo => {
                if let Some(replaced) = self.replaced.take() {
                    self.notice = None;
                    playback.restore(replaced);
                }
            }
            Action::GetUpdate => {
                let Some(version) = self.update.clone().filter(|_| !self.updating) else {
                    return;
                };
                match update::plan() {
                    Plan::InPlace => {
                        self.updating = true;
                        self.offer(
                            format!("Downloading {APP_NAME} {version}. It restarts by itself."),
                            None,
                            UPDATE_NOTICE_TIME,
                        );
                        self.background(move |yt| Some(Event::Updated(update::install(&yt.agent, &version))));
                    }
                    Plan::PackageManager(command) => {
                        self.offer(
                            format!("{APP_NAME} {version} is out. Update it with: {command}"),
                            None,
                            UPDATE_NOTICE_TIME,
                        );
                    }
                    Plan::DownloadPage => self.apply(Action::OpenRelease, playback),
                }
            }
            Action::OpenRelease => {
                self.notice = None;
                self.ctx.open_url(egui::OpenUrl::new_tab(LATEST_RELEASE));
            }
            Action::OpenNotes => self.notes_open = true,
            Action::CloseNotes => self.notes_open = false,
            Action::CompleteSidebarHint => {
                self.saved.sidebar_hint = SidebarHint::Done;
                self.saved.sidebar_hint_seen = true;
                self.sidebar_hint_open = false;
                self.expanded = false;
                self.go(Route::Library);
            }
            Action::DeferSidebarHint => {
                if self.saved.sidebar_hint != SidebarHint::Done {
                    self.saved.sidebar_hint = SidebarHint::Later;
                }
                self.sidebar_hint_open = false;
            }
            Action::Move(from, gap) => playback.reorder(from, gap),
            Action::Expand(open) => self.expanded = open && self.saved.current.is_some(),
            Action::RomanizeLyrics(romanized) => self.saved.lyrics_romanized = romanized,
            Action::ShowLyrics(open) => {
                let (queue_open, lyrics_open) = lyrics_selection(self.saved.queue_open, open);
                self.saved.queue_open = queue_open;
                self.saved.lyrics_open = lyrics_open;
                if matches!(self.lyrics, Some((_, Words::Failed))) {
                    self.lyrics = None;
                }
            }
            Action::ClearHistory => {
                let undo = Action::RestoreHistory(std::mem::take(&mut self.saved.recent));
                self.offer("History cleared", Some(("Undo", undo)), NOTICE_TIME);
            }
            Action::RestoreHistory(recent) => {
                self.saved.recent = recent;
                self.notice = None;
            }
            Action::ShowOnDiscord(shown) => {
                self.saved.discord = shown;
                self.discord_linked = None;
                self.discord = shown.then(|| link_discord(&self.sender));
            }
            Action::DiscordHeadline(headline) => self.saved.discord_headline = headline,
            Action::DiscordName(name) => {
                self.saved.discord_name = name;
                self.saved.discord_headline = Headline::Custom;
            }
            Action::FocusSearch => self.focus_search = true,
            Action::UiScale(scale) => {
                self.saved.ui_scale = scale.and_then(crate::scale::sanitized);
                let label = crate::scale::label(self.saved.ui_scale.unwrap_or(1.0));
                self.notify(format!("Interface scale {label}"));
            }
            Action::ScaleStep(direction) => self.step_scale(direction),
            Action::ToggleSidebarPin(item) => {
                let pinned = self.saved.sidebar.toggle_sidebar_item(&item);
                self.rebuild_catalog();
                self.notify(if pinned { "Added to sidebar" } else { "Removed from sidebar" });
            }
            Action::SidebarMode(mode) => self.saved.sidebar.mode = mode,
            Action::SidebarCompact(compact) => self.saved.sidebar.compact = compact,
            Action::SidebarCollapsed(collapsed) => {
                self.saved.sidebar.collapsed = collapsed;
                if collapsed {
                    self.sidebar_search_open = false;
                    self.sidebar_filter.clear();
                }
            }
            Action::SidebarWidth(width) => self.saved.sidebar.width = usable_sidebar_width(width),
            Action::SidebarShowLiked(show) => self.saved.sidebar.show_liked = show,
            Action::SidebarShowRecent(show) => self.saved.sidebar.show_recent = show,
            Action::SidebarShowFilters(show) => self.saved.sidebar.show_filters = show,
            Action::SidebarKindFilter(kind) => self.sidebar_kind = kind,
            Action::SidebarToggleSearch => {
                self.sidebar_search_open = !self.sidebar_search_open;
                if self.sidebar_search_open {
                    self.sidebar_search_focus = true;
                } else {
                    self.sidebar_filter.clear();
                }
            }
            Action::SidebarFilterChanged(filter) => self.sidebar_filter = filter,
            Action::SidebarReorder(slot, target) => {
                let catalog = self.catalog();
                self.saved.sidebar.reorder(&slot, target, catalog.as_ref());
            }
            Action::SidebarMoveStep(slot, delta) => {
                let catalog = self.catalog();
                self.saved.sidebar.move_step(&slot, delta, catalog.as_ref());
            }
            Action::SidebarReset => self.saved.sidebar.reset_sidebar(),
            Action::ToggleFolder(id) => self.saved.sidebar.toggle_folder_open(&id),
            Action::OpenFolderEditor(id) => {
                let (name, color) = id
                    .as_ref()
                    .and_then(|id| self.saved.sidebar.folder(id))
                    .map(|f| (f.name.clone(), f.color.clone()))
                    .unwrap_or_else(|| (String::new(), crate::library::FolderColor::default()));
                let hex_draft = color.as_hex().unwrap_or_default().to_owned();
                self.folder_editor = Some(FolderEditor {
                    id,
                    name,
                    color,
                    hex_draft,
                    focus: true,
                });
            }
            Action::CloseFolderEditor => self.folder_editor = None,
            Action::SaveFolder { id, name, color } => {
                let name = name.trim();
                if !name.is_empty() {
                    if let Some(id) = id {
                        self.saved.sidebar.rename_folder(&id, name);
                        self.saved.sidebar.set_folder_color(&id, color);
                    } else {
                        let id = self.saved.sidebar.create_folder(name);
                        self.saved.sidebar.set_folder_color(&id, color);
                    }
                }
                self.folder_editor = None;
            }
            Action::DeleteFolder(id) => {
                self.saved.sidebar.delete_folder(&id);
                self.rebuild_catalog();
            }
            Action::AddToFolder(folder_id, item) => {
                self.saved.sidebar.add_to_folder(&folder_id, &item);
                self.rebuild_catalog();
            }
            Action::RemoveFromFolder(folder_id, browse_id) => {
                self.saved.sidebar.remove_from_folder(&folder_id, &browse_id);
                self.rebuild_catalog();
            }
            Action::OpenTagEditor(item) => {
                self.tag_editor = Some(TagEditor {
                    item,
                    draft: String::new(),
                    focus: true,
                })
            }
            Action::CloseTagEditor => self.tag_editor = None,
            Action::AddTag(browse_id, tag) => self.saved.sidebar.add_tag(&browse_id, &tag),
            Action::RemoveTag(browse_id, tag) => self.saved.sidebar.remove_tag(&browse_id, &tag),
            Action::LibraryTab(tab) => self.library_tab = tab,
            Action::LibraryView(view) => self.saved.sidebar.library_view = view,
            Action::LibrarySort(sort) => self.saved.sidebar.library_sort = sort,
            Action::LibraryTag(tag) => self.library_tag = tag,
            Action::LibraryFolder(folder) => self.library_folder = folder,
            Action::QueueWidth(width) => self.saved.queue_width = usable_queue_width(width),
            Action::TranslateLyrics(enabled) => {
                self.saved.lyrics_translated = enabled;
                if matches!(self.translation, Some((_, _, Translation::Failed(_)))) {
                    self.translation = None;
                }
            }
            Action::TranslationLanguage(code) => self.saved.translation_language = code,
            Action::TranslationKeyTyped(text) => self.translation_draft = text,
            Action::TranslationKeyKept => {
                let key = self.translation_draft.trim().to_owned();
                if key != self.translation_key {
                    match auth::store_translation_key(&key) {
                        Ok(()) => {
                            self.translation_key = key;
                            self.translation = None;
                        }
                        Err(reason) => self.offer(reason, None, NOTICE_TIME),
                    }
                }
            }
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
impl App {
    pub fn parking(&self) -> bool {
        self.parking
    }

    fn start_parking(&mut self) {
        self.parking = true;
        wake::point_at_parked();
    }

    fn let_go_of_the_window(&mut self) {
        self.art = Art::idle();
        self.ctx = egui::Context::default();
        self.set_recording(None);
        self.overlay_open &= hotkeys::layer_overlay();
        self.fitted = None;
        self.requested_inner = None;
    }

    pub fn attach(&mut self, cc: &eframe::CreationContext<'_>) {
        ui::install(&cc.egui_ctx);
        self.ctx = cc.egui_ctx.clone();
        wake::point_at_window(self.ctx.clone());
        self.art = Art::new(wake::wake, self.yt.agent.clone());
        self.title_bar = ui::TitleBar::new(cc);
        self.window = tray::window_of(cc);
        self.geometry = cc.storage.and_then(|storage| storage.get_string(WINDOW_KEY));
        self.parking = false;
        self.fresh_window = true;
    }

    pub fn step_unseen(&mut self) -> (bool, bool) {
        let playback = self.playback.clone();
        let mut playback = playback.lock().unwrap();
        self.speaker.follow_default_device(&mut playback.player);
        self.sync(&mut playback);
        self.drain(&mut playback);
        let layered = hotkeys::layer_overlay();
        let shown = layered && self.saved.overlay && self.overlay_open;
        let actions = if layered { ui::layer_overlay(self, shown) } else { Vec::new() };
        for action in actions {
            self.apply(action, &mut playback);
        }
        self.sync(&mut playback);
        drop(playback);
        self.look_up_covers();
        self.publish_presence();
        (self.playing() || self.player.loading(), shown)
    }

    pub fn keep_state(&mut self) {
        self.collect_saved();
        if let Some(files) = crate::parked::Files::of_profile() {
            files.write_state(&self.saved);
        }
    }

    pub fn finish_unseen(&mut self) {
        self.keep_state();
        if let Some(program) = &self.restart {
            update::restart(program, &crate::profile_arguments());
        }
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        if cfg!(windows) {
            egui::Color32::from_rgba_unmultiplied(12, 12, 12, 180).to_normalized_gamma_f32()
        } else {
            egui::Color32::TRANSPARENT.to_normalized_gamma_f32()
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        wake::frame_drawn();
        let (size, minimized, monitor, resizable, native) = ctx.input(|input| {
            let viewport = input.viewport();
            (
                input.content_rect().size(),
                viewport.minimized == Some(true),
                viewport.monitor_size,
                viewport.maximized != Some(true) && viewport.fullscreen != Some(true),
                viewport.native_pixels_per_point.or_else(|| Some(input.pixels_per_point())),
            )
        });
        if native.is_some() {
            self.native_pixels = native;
        }
        if let Some(monitor) = monitor {
            let pixels = ctx.pixels_per_point();
            self.monitor_fit = Some(crate::scale::largest_fit((monitor.x * pixels, monitor.y * pixels)));
        }
        let desired_zoom = self
            .ui_scale()
            .zip(native)
            .map(|(absolute, native)| absolute / native)
            .unwrap_or(1.0);
        if self.applied_zoom_factor != Some(desired_zoom) {
            ctx.set_zoom_factor(desired_zoom);
            self.applied_zoom_factor = Some(desired_zoom);
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        if std::mem::take(&mut self.fresh_window) {
            tray::present_new_window(ctx);
        }
        if crate::instance::take_show_request() {
            #[cfg(windows)]
            if let Some(tray) = &self.tray {
                tray.show();
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            #[cfg(not(windows))]
            if let Some(tray) = &self.tray {
                tray.show(ctx);
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
        }
        if ctx.input(|input| input.viewport().close_requested()) {
            match tray::on_close_request(self.tray.is_some()) {
                Closing::Quit => {}
                Closing::Hide => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                    if let Some(tray) = &self.tray {
                        tray.hide();
                    }
                }
                Closing::Park => {
                    #[cfg(all(unix, not(target_os = "macos")))]
                    self.start_parking();
                }
            }
        } else if cfg!(all(unix, not(target_os = "macos"))) && tray::quitting() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        // viewport metrics captured above with native pixels
        let fit = |target: [f32; 2]| match monitor {
            Some(monitor) => egui::vec2(target[0].min(monitor.x * 0.95), target[1].min(monitor.y * 0.9)),
            None => egui::vec2(target[0], target[1]),
        };
        let (wanted, floor) = (fit(WINDOW_SIZE), fit(WINDOW_MIN));
        let overflows = monitor.is_some_and(|monitor| size.x > monitor.x + 1.0 || size.y > monitor.y + 1.0);
        if !overflows {
            self.fitted = None;
        }
        if !minimized && resizable && overflows {
            if self.fitted != Some(wanted) {
                self.fitted = Some(wanted);
                ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(floor));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(wanted));
            }
        } else if let Some(ask) = inner_size_to_request(size, floor, wanted, minimized, self.requested_inner) {
            self.requested_inner = Some(ask);
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(ask));
        }
        self.art.begin_frame(ctx);
        let playback = self.playback.clone();
        let mut playback = playback.lock().unwrap();
        self.speaker.follow_default_device(&mut playback.player);
        self.sync(&mut playback);
        let spectrum_visible = self.expanded && self.now_playing().is_some() && self.saved.spectrum_visible;
        let active_playback = self.playing() && !self.player.loading();
        self.spectrum_view.sync(
            self.player.spectrum(),
            spectrum_visible,
            crate::motion::suppressed(),
            active_playback,
            Instant::now(),
        );
        self.spectrum_view.tick(ctx, active_playback, crate::motion::renderable(ctx));
        let vinyl_visible = self.expanded && crate::motion::renderable(ctx) && self.saved.vinyl_visible;
        let cover = self
            .saved
            .current
            .and_then(|current| self.saved.queue.get(current))
            .map(|item| self.saved.covers.of(item))
            .unwrap_or_default();
        let vinyl_spin = self.saved.vinyl_rotation && !crate::motion::suppressed();
        self.vinyl_view
            .sync(cover, active_playback, vinyl_visible, vinyl_spin, crate::motion::suppressed());
        self.vinyl_view.tick(ctx, vinyl_visible);
        if let Some(after) = self.drain(&mut playback) {
            ctx.request_repaint_after(after);
        }
        let mut actions = if self.record(ctx) { Vec::new() } else { self.shortcuts(ctx) };
        actions.extend(ui::draw(self, ctx));
        actions.extend(ui::overlay(self, ctx));
        for action in actions {
            self.apply(action, &mut playback);
        }
        self.sync(&mut playback);
        drop(playback);
        self.look_up_covers();
        self.look_up_lyrics();
        self.look_up_translation();
        if self.playing() || self.player.loading() {
            ctx.request_repaint_after(PROGRESS_TICK);
        }
        self.publish_presence();
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        tray::release_activation();
        #[cfg(all(unix, not(target_os = "macos")))]
        if self.parking {
            self.let_go_of_the_window();
        }
        if let Some(program) = &self.restart {
            update::restart(program, &crate::profile_arguments());
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let minimized = self.ctx.input(|input| input.viewport().minimized == Some(true));
        match (&self.geometry, minimized) {
            (Some(geometry), true) => storage.set_string(WINDOW_KEY, geometry.clone()),
            (_, true) => {}
            (_, false) => self.geometry = storage.get_string(WINDOW_KEY),
        }
        self.collect_saved();
        eframe::set_value(storage, eframe::APP_KEY, &self.saved);
        #[cfg(all(unix, not(target_os = "macos")))]
        crate::parked::forget_superseded();
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn starting_state(cc: &eframe::CreationContext<'_>) -> Saved {
    crate::parked::recover(cc.storage.and_then(|storage| eframe::get_value(storage, eframe::APP_KEY)))
}

#[cfg(not(all(unix, not(target_os = "macos"))))]
fn starting_state(cc: &eframe::CreationContext<'_>) -> Saved {
    cc.storage
        .and_then(|storage| eframe::get_value(storage, eframe::APP_KEY))
        .unwrap_or_default()
}

impl Drop for App {
    fn drop(&mut self) {
        tray::release_activation();
    }
}

fn link_discord(sender: &Sender<Event>) -> Discord {
    let sender = sender.clone();
    Discord::start(move |linked| {
        let _ = sender.send(Event::Discord(linked));
        wake::wake();
    })
}

fn overlay_after_toggle(enabled: bool, open: bool) -> bool {
    enabled && !open
}

fn inner_size_to_request(
    size: egui::Vec2,
    floor: egui::Vec2,
    wanted: egui::Vec2,
    minimized: bool,
    asked: Option<egui::Vec2>,
) -> Option<egui::Vec2> {
    if minimized || asked == Some(wanted) || (size.x >= floor.x - 1.0 && size.y >= floor.y - 1.0) {
        None
    } else {
        Some(wanted)
    }
}

pub fn usable_opacity(opacity: f32) -> f32 {
    if opacity.is_nan() {
        OVERLAY_OPACITY_DEFAULT
    } else {
        opacity.clamp(OVERLAY_OPACITY_MIN, 1.0)
    }
}

fn newer_version(release_url: &str, current: &str) -> Option<String> {
    let numbers = |version: &str| version.split('.').map(|part| part.parse().ok()).collect::<Option<Vec<u32>>>();
    let latest = release_url.rsplit_once("/tag/v")?.1;
    (numbers(latest)? > numbers(current)?).then(|| latest.to_owned())
}

fn toggle(list: &mut Vec<Item>, item: Item) {
    match list.iter().position(|existing| existing.key() == item.key()) {
        Some(at) => drop(list.remove(at)),
        None => list.insert(0, item),
    }
}

fn release_notes(text: &str) -> Vec<String> {
    text.lines()
        .map(|line| line.trim().trim_start_matches(['-', '*']).trim())
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_original_tubefast_notes_as_history() {
        let history = release_notes(HISTORY_NOTES);
        assert_eq!(history.len(), 42);
        assert!(history[0].starts_with("Signing in with Firefox"));
        assert!(
            history
                .iter()
                .any(|note| note == "The app is now called Materialfast everywhere its name appears.")
        );
        assert!(
            !release_notes(RELEASE_NOTES)
                .iter()
                .any(|note| note.starts_with("Signing in with Firefox"))
        );
    }

    #[test]
    fn only_firefox_asks_before_signing_in() {
        assert_eq!(browser_step(2, true), BrowserStep::Choose);
        assert_eq!(browser_step(2, false), BrowserStep::Choose);
        assert_eq!(browser_step(1, true), BrowserStep::Launch);
        assert_eq!(browser_step(1, false), BrowserStep::Warn);
        assert_eq!(browser_step(0, false), BrowserStep::Launch);
    }

    #[test]
    fn cancelling_the_warning_does_not_start_the_sign_in_and_confirming_keeps_the_same_flow() {
        let mut sign_in = SignIn {
            confirm: true,
            ..SignIn::default()
        };
        assert!(!answer_warning(&mut sign_in, WarningAnswer::Cancel));
        assert!(!sign_in.confirm);
        assert!(!sign_in.busy);

        let mut sign_in = SignIn {
            confirm: true,
            ..SignIn::default()
        };
        assert!(answer_warning(&mut sign_in, WarningAnswer::Continue));
        assert!(!sign_in.confirm);

        let mut sign_in = SignIn::default();
        assert!(!answer_warning(&mut sign_in, WarningAnswer::Continue));
    }

    #[test]
    fn a_too_small_window_only_asks_for_its_size_once() {
        let size = egui::vec2(623.0, 960.0);
        let floor = egui::vec2(940.0, 600.0);
        let wanted = egui::vec2(1216.0, 860.0);
        assert_eq!(inner_size_to_request(size, floor, wanted, false, None), Some(wanted));
        assert_eq!(inner_size_to_request(size, floor, wanted, false, Some(wanted)), None);
        assert_eq!(inner_size_to_request(floor, floor, wanted, false, None), None);
        assert_eq!(inner_size_to_request(size, floor, wanted, true, None), None);
    }

    #[test]
    fn choosing_queue_restores_its_panel_after_full_screen() {
        assert_eq!(lyrics_selection(true, true), (true, true));
        assert_eq!(lyrics_selection(false, true), (false, true));
        assert_eq!(lyrics_selection(false, false), (true, false));
        assert_eq!(lyrics_selection(true, false), (true, false));
    }

    #[test]
    fn opening_the_queue_selects_it_for_the_next_full_screen() {
        assert_eq!(queue_toggle(false, true), (true, false));
        assert_eq!(queue_toggle(false, false), (true, false));
        assert_eq!(queue_toggle(true, true), (false, true));
    }

    #[test]
    fn section_routes_are_keyed_by_target_and_title() {
        let target = Target {
            browse_id: "VLOLAK".into(),
            params: String::new(),
        };
        let route = Route::Section(target.clone(), "Songs".into());
        let same = Route::Section(target.clone(), "Songs".into());
        let retitled = Route::Section(target, "Albums".into());
        assert_eq!(route, same);
        assert_ne!(route, retitled);
        let mut pages = std::collections::HashMap::new();
        pages.insert(route, Load::Loading);
        assert!(pages.contains_key(&same));
        assert!(!pages.contains_key(&retitled));
    }

    #[test]
    fn local_lists_filter_and_sort_without_losing_tracks() {
        let song = |title: &str, artist: &str, liked: u64, played: u64| Item {
            title: title.into(),
            subtitle: artist.into(),
            liked_at: liked,
            played_at: played,
            ..Item::default()
        };
        let items = vec![
            song("Zebra", "Ana", 1, 3),
            song("Amber", "Bia", 3, 1),
            song("Midnight", "Ana", 2, 2),
        ];
        let names = liked_items(&items, "", LocalSort::Name);
        assert_eq!(names[0].title, "Amber");
        assert_eq!(names[2].title, "Zebra");
        let artists = liked_items(&items, "", LocalSort::Artist);
        assert_eq!(artists[0].title, "Zebra");
        let dates = liked_items(&items, "", LocalSort::Date);
        assert_eq!(dates[0].title, "Amber");
        assert_eq!(dates[2].title, "Zebra");
        let played = recent_items(&items, "");
        assert_eq!(played[0].title, "Zebra");
        let found = liked_items(&items, "ana", LocalSort::Date);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].title, "Midnight");
        assert!(liked_items(&items, "nothing", LocalSort::Date).is_empty());
    }

    #[test]
    fn old_saves_show_every_overlay_part() {
        let saved: Saved = serde_json::from_str(r#"{"volume":0.5,"overlay":true}"#).unwrap();
        assert!(saved.overlay_controls && saved.overlay_next_up);
        let saved: Saved = serde_json::from_str(r#"{"overlay_controls":false}"#).unwrap();
        assert!(!saved.overlay_controls && saved.overlay_next_up);
    }

    #[test]
    fn the_overlay_only_opens_when_enabled() {
        assert!(!overlay_after_toggle(false, false));
        assert!(overlay_after_toggle(true, false));
        assert!(!overlay_after_toggle(true, true));
        assert!(!overlay_after_toggle(false, true));
    }

    #[test]
    fn broken_opacity_falls_back_into_range() {
        assert_eq!(usable_opacity(f32::NAN), OVERLAY_OPACITY_DEFAULT);
        assert_eq!(usable_opacity(-4.0), OVERLAY_OPACITY_MIN);
        assert_eq!(usable_opacity(7.0), 1.0);
        assert_eq!(usable_opacity(f32::INFINITY), 1.0);
        assert_eq!(usable_opacity(0.5), 0.5);
    }

    #[test]
    fn reads_release_notes_as_plain_lines() {
        let notes = release_notes("# 0.7.2\n\n- Faster search\n* Lyrics stay in sync\n   \n");
        assert_eq!(notes, ["Faster search", "Lyrics stay in sync"]);
    }

    #[test]
    fn offers_only_releases_newer_than_this_build() {
        let release = |tag: &str| format!("https://github.com/yigitbozyaka/tubefast/releases/tag/{tag}");
        assert_eq!(newer_version(&release("v0.2.0"), "0.1.9").as_deref(), Some("0.2.0"));
        assert_eq!(newer_version(&release("v0.10.0"), "0.9.1").as_deref(), Some("0.10.0"));
        assert_eq!(newer_version(&release("v0.1.0"), "0.1.0"), None);
        assert_eq!(newer_version(&release("v0.1.0"), "0.2.0"), None);
        assert_eq!(newer_version(&release("nightly"), "0.1.0"), None);
        assert_eq!(newer_version("https://github.com/yigitbozyaka/tubefast/releases", "0.1.0"), None);
    }

    #[test]
    fn the_spectrum_position_is_saved_and_defaults_to_top() {
        assert_eq!(SpectrumPosition::default(), SpectrumPosition::Top);
        assert_eq!(SpectrumPosition::Top.next(), SpectrumPosition::Bottom);
        assert_eq!(SpectrumPosition::Bottom.next(), SpectrumPosition::Top);
        assert_eq!(Saved::default().spectrum_position, SpectrumPosition::Top);
        let saved = Saved {
            spectrum_position: SpectrumPosition::Bottom,
            ..Saved::default()
        };
        let text = serde_json::to_string(&saved).unwrap();
        let restored: Saved = serde_json::from_str(&text).unwrap();
        assert_eq!(restored.spectrum_position, SpectrumPosition::Bottom);
        let old: Saved = serde_json::from_str(r#"{"volume":0.5}"#).unwrap();
        assert_eq!(old.spectrum_position, SpectrumPosition::Top);
    }

    #[test]
    fn mini_lyrics_settings_cycle_and_persist() {
        assert_eq!(MiniLyricsPosition::default(), MiniLyricsPosition::Stage);
        assert_eq!(MiniLyricsPosition::Stage.next(), MiniLyricsPosition::Queue);
        assert_eq!(MiniLyricsPosition::Queue.next(), MiniLyricsPosition::Stage);
        let defaults = Saved::default();
        assert!(defaults.mini_lyrics);
        assert_eq!(defaults.mini_lyrics_position, MiniLyricsPosition::Stage);
        let saved = Saved {
            mini_lyrics: false,
            mini_lyrics_position: MiniLyricsPosition::Queue,
            ..Saved::default()
        };
        let text = serde_json::to_string(&saved).unwrap();
        let restored: Saved = serde_json::from_str(&text).unwrap();
        assert!(!restored.mini_lyrics);
        assert_eq!(restored.mini_lyrics_position, MiniLyricsPosition::Queue);
        let old: Saved = serde_json::from_str(r#"{"volume":0.5}"#).unwrap();
        assert!(old.mini_lyrics);
        assert_eq!(old.mini_lyrics_position, MiniLyricsPosition::Stage);
    }

    #[test]
    fn visual_preferences_are_saved_and_default_to_on() {
        let defaults = Saved::default();
        assert!(defaults.dynamic_colors);
        assert!(defaults.spectrum_visible);
        assert!(defaults.album_artwork);
        assert!(defaults.vinyl_visible);
        assert!(defaults.vinyl_rotation);
        assert!(defaults.overlay_cover);

        let saved = Saved {
            dynamic_colors: false,
            spectrum_visible: false,
            album_artwork: false,
            vinyl_visible: false,
            vinyl_rotation: false,
            overlay_cover: false,
            ..Saved::default()
        };
        let text = serde_json::to_string(&saved).unwrap();
        assert!(text.contains("\"overlay_cover\":false"), "the saved key must stay overlay_cover");
        let restored: Saved = serde_json::from_str(&text).unwrap();
        assert!(!restored.dynamic_colors);
        assert!(!restored.spectrum_visible);
        assert!(!restored.album_artwork);
        assert!(!restored.vinyl_visible);
        assert!(!restored.vinyl_rotation);
        assert!(!restored.overlay_cover);

        let old: Saved = serde_json::from_str(r#"{"volume":0.5}"#).unwrap();
        assert!(old.dynamic_colors);
        assert!(old.spectrum_visible);
        assert!(old.album_artwork);
        assert!(old.vinyl_visible);
        assert!(old.vinyl_rotation);
        assert!(old.overlay_cover);

        let older: Saved = serde_json::from_str(r#"{"volume":0.5,"spectrum_animated":false,"spectrum_visible":false}"#).unwrap();
        assert!(!older.spectrum_visible);
        assert!(older.dynamic_colors);
        assert!(older.album_artwork);
        assert!(older.vinyl_visible);
        assert!(older.vinyl_rotation);
        assert!(older.overlay_cover);
    }

    #[test]
    fn a_stopped_state_still_round_trips_with_user_data() {
        let song = |id: &str| Item {
            video_id: id.into(),
            ..Item::default()
        };
        let saved = Saved {
            queue: vec![song("a"), song("b")],
            unshuffled: vec![song("a"), song("b")],
            current: None,
            position_ms: 0,
            liked: vec![song("liked")],
            recent: vec![song("recent")],
            pinned: vec![song("pinned")],
            ..Saved::default()
        };
        let text = serde_json::to_string(&saved).unwrap();
        let restored: Saved = serde_json::from_str(&text).unwrap();
        assert_eq!(restored.current, None);
        assert_eq!(restored.position_ms, 0);
        assert_eq!(restored.queue, saved.queue);
        assert_eq!(restored.unshuffled, saved.unshuffled);
        assert_eq!(restored.liked, saved.liked);
        assert_eq!(restored.recent, saved.recent);
        assert_eq!(restored.pinned, saved.pinned);
    }

    #[test]
    fn effective_zoom_factor_returns_expected_values() {
        assert_eq!(effective_zoom_factor(None), 1.0);
        assert_eq!(effective_zoom_factor(Some(1.25)), 1.25);
        assert_eq!(effective_zoom_factor(Some(1.5)), 1.5);
        assert_eq!(effective_zoom_factor(Some(2.0)), 2.0);
    }

    #[test]
    fn saves_without_the_sidebar_hint_flag_still_load() {
        let saved: Saved = serde_json::from_str("{}").unwrap();
        assert!(!saved.sidebar_hint_seen);
        assert_eq!(saved.sidebar_hint, SidebarHint::Pending);
        let later: Saved = serde_json::from_str(r#"{"sidebar_hint":"Later"}"#).unwrap();
        assert_eq!(later.sidebar_hint, SidebarHint::Later);
        let legacy: Saved = serde_json::from_str(r#"{"sidebar_hint_seen":true}"#).unwrap();
        assert!(legacy.sidebar_hint_seen);
    }

    #[test]
    fn old_ui_scale_enum_migrates_without_data_loss() {
        let auto: Saved = serde_json::from_str(r#"{"ui_scale":"Auto"}"#).unwrap();
        let s125: Saved = serde_json::from_str(r#"{"ui_scale":"S125"}"#).unwrap();
        let s150: Saved = serde_json::from_str(r#"{"ui_scale":"S150"}"#).unwrap();
        let s200: Saved = serde_json::from_str(r#"{"ui_scale":"S200"}"#).unwrap();
        assert_eq!(auto.ui_scale, None);
        assert_eq!(s125.ui_scale, Some(1.25));
        assert_eq!(s150.ui_scale, Some(1.5));
        assert_eq!(s200.ui_scale, Some(2.0));

        let relative: Saved = serde_json::from_str(r#"{"ui_scale":1.5}"#).unwrap();
        assert_eq!(relative.ui_scale, Some(1.5));
        let nullish: Saved = serde_json::from_str(r#"{"ui_scale":null}"#).unwrap();
        assert_eq!(nullish.ui_scale, None);
        let bad: Saved = serde_json::from_str(r#"{"ui_scale":99.0}"#).unwrap();
        assert_eq!(bad.ui_scale, Some(crate::scale::RELATIVE_MAX));
    }
}
