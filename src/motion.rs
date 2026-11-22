use eframe::egui::Context;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::time::Duration;
use std::time::Instant;

const IDLE_AFTER: Duration = Duration::from_secs(30);
const ACTIVE_FRAME: Duration = Duration::from_millis(120);
const MAX_STEP: Duration = Duration::from_millis(100);
const WAVE_FRAME: Duration = Duration::from_millis(60);
const WAVE_SPEED: f32 = 2.6;
const WAVE_REST: f32 = 0.002;

struct Clock {
    last: Instant,
    value: f32,
}

struct Wave {
    phase: f32,
    last: Option<Instant>,
}

static CLOCK: OnceLock<Mutex<Clock>> = OnceLock::new();
static ACTIVITY: OnceLock<Mutex<Instant>> = OnceLock::new();
static REDUCED: OnceLock<bool> = OnceLock::new();
static WAVE_STATE: OnceLock<Mutex<Wave>> = OnceLock::new();

fn wave_state() -> &'static Mutex<Wave> {
    WAVE_STATE.get_or_init(|| Mutex::new(Wave { phase: 0.0, last: None }))
}

fn clock_state() -> &'static Mutex<Clock> {
    CLOCK.get_or_init(|| {
        Mutex::new(Clock {
            last: Instant::now(),
            value: 0.0,
        })
    })
}

fn last_activity() -> &'static Mutex<Instant> {
    ACTIVITY.get_or_init(|| Mutex::new(Instant::now()))
}

fn enabled(value: &str) -> bool {
    matches!(value.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on")
}

fn config_dir() -> Option<PathBuf> {
    env::var_os("XDG_CONFIG_HOME")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
}

fn contains_setting(path: PathBuf, needles: &[&str]) -> bool {
    let Ok(text) = fs::read_to_string(path) else {
        return false;
    };
    text.lines().any(|line| {
        let line = line.trim().to_ascii_lowercase();
        needles.iter().any(|needle| line.contains(needle))
    })
}

fn hyprland_disabled(path: PathBuf) -> bool {
    let Ok(text) = fs::read_to_string(path) else {
        return false;
    };
    let mut inside = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with("animations") && line.contains('{') {
            inside = true;
            continue;
        }
        if inside {
            if line.starts_with('}') {
                inside = false;
            } else {
                let line = line.to_ascii_lowercase();
                if line.starts_with("enabled") && line.contains("no") {
                    return true;
                }
            }
        }
    }
    false
}

fn reduced_from(motion: Option<&str>, gtk: Option<&str>, config: Option<PathBuf>) -> bool {
    if motion.is_some_and(enabled) {
        return true;
    }
    if gtk.is_some_and(|value| value.trim() == "0") {
        return true;
    }
    let Some(config) = config else {
        return false;
    };
    contains_setting(config.join("gtk-3.0/settings.ini"), &["gtk-enable-animations=false"])
        || contains_setting(config.join("gtk-4.0/settings.ini"), &["gtk-enable-animations=false"])
        || contains_setting(config.join("kdeglobals"), &["animationspeed=0"])
        || hyprland_disabled(config.join("hypr/hyprland.conf"))
}

pub fn reduced() -> bool {
    *REDUCED.get_or_init(|| {
        reduced_from(
            env::var("TUBEFAST_REDUCE_MOTION").ok().as_deref(),
            env::var("GTK_ENABLE_ANIMATIONS").ok().as_deref(),
            config_dir(),
        )
    })
}

pub fn animating(ctx: &Context) -> bool {
    if reduced() {
        return false;
    }
    let visible = ctx.input(|input| {
        let viewport = input.viewport();
        viewport.minimized != Some(true) && viewport.focused != Some(false)
    });
    visible && last_activity().lock().unwrap().elapsed() < IDLE_AFTER
}

fn wave_visible(ctx: &Context) -> bool {
    !reduced()
        && ctx.input(|input| {
            let viewport = input.viewport();
            viewport.minimized != Some(true) && viewport.focused != Some(false)
        })
}

pub fn clock(ctx: &Context) -> f32 {
    if ctx.input(|input| !input.events.is_empty()) {
        *last_activity().lock().unwrap() = Instant::now();
    }
    let mut clock = clock_state().lock().unwrap();
    let now = Instant::now();
    let step = (now - clock.last).min(MAX_STEP).as_secs_f32();
    clock.last = now;
    if animating(ctx) {
        clock.value += step;
    }
    clock.value
}

pub fn tick(ctx: &Context) {
    let _ = clock(ctx);
    if animating(ctx) {
        ctx.request_repaint_after(ACTIVE_FRAME);
    }
}

fn wave_step(last: Option<Instant>, now: Instant) -> f32 {
    last.map_or(0.0, |last| (now - last).min(MAX_STEP).as_secs_f32())
}

fn advance_phase(phase: f32, step: f32, active: bool, level: f32) -> f32 {
    if !active {
        return phase;
    }
    (phase + WAVE_SPEED * level.clamp(0.0, 1.0) * step) % std::f32::consts::TAU
}

pub fn wave_phase(ctx: &Context, active: bool, level: f32) -> f32 {
    if reduced() {
        return 0.0;
    }
    let now = Instant::now();
    let mut wave = wave_state().lock().unwrap();
    let step = wave_step(wave.last, now);
    wave.last = Some(now);
    wave.phase = advance_phase(wave.phase, step, active && wave_visible(ctx), level);
    wave.phase
}

fn wave_should_repaint(playing: bool, level: f32, visible: bool) -> bool {
    (playing || level > WAVE_REST) && visible
}

pub fn wave_tick(ctx: &Context, playing: bool, level: f32) {
    if wave_should_repaint(playing, level, wave_visible(ctx)) {
        ctx.request_repaint_after(WAVE_FRAME);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(name: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("tubefast-motion-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("gtk-3.0")).unwrap();
        fs::create_dir_all(dir.join("hypr")).unwrap();
        dir
    }

    #[test]
    fn environment_forces_reduced_motion() {
        assert!(reduced_from(Some("1"), None, None));
        assert!(reduced_from(Some("yes"), None, None));
        assert!(!reduced_from(Some("0"), None, None));
        assert!(reduced_from(None, Some("0"), None));
        assert!(!reduced_from(None, Some("1"), None));
    }

    #[test]
    fn desktop_settings_disable_motion() {
        let dir = config("desktop");
        fs::write(dir.join("gtk-3.0/settings.ini"), "[Settings]\ngtk-enable-animations=false\n").unwrap();
        assert!(reduced_from(None, None, Some(dir.clone())));
        fs::write(dir.join("gtk-3.0/settings.ini"), "[Settings]\ngtk-enable-animations=true\n").unwrap();
        assert!(!reduced_from(None, None, Some(dir.clone())));
        fs::write(dir.join("kdeglobals"), "[KDE]\nAnimationSpeed=0\n").unwrap();
        assert!(reduced_from(None, None, Some(dir)));
    }

    #[test]
    fn hyprland_only_inside_the_animations_block_counts() {
        let dir = config("hyprland");
        fs::write(
            dir.join("hypr/hyprland.conf").parent().unwrap().join("hyprland.conf"),
            "animations {\n  enabled = no\n}\n",
        )
        .unwrap();
        assert!(reduced_from(None, None, Some(dir.clone())));
        fs::write(dir.join("hypr/hyprland.conf"), "bind = no\nanimations {\n  enabled = yes\n}\n").unwrap();
        assert!(!reduced_from(None, None, Some(dir)));
    }

    #[test]
    fn a_wave_holds_its_phase_while_inactive() {
        assert_eq!(advance_phase(1.25, 0.4, false, 1.0), 1.25);
        assert_eq!(advance_phase(1.25, 0.4, true, 0.0), 1.25);
    }

    #[test]
    fn a_wave_wraps_after_one_turn_and_never_steps_too_far() {
        let phase = std::f32::consts::TAU - 0.1;
        let wrapped = advance_phase(phase, 0.1 / WAVE_SPEED, true, 1.0);
        assert!(wrapped < 0.001);
        let now = Instant::now();
        assert_eq!(wave_step(Some(now - Duration::from_secs(10)), now), MAX_STEP.as_secs_f32());
    }

    #[test]
    fn a_wave_keeps_repainting_until_the_spring_rests() {
        assert!(wave_should_repaint(true, 0.0, true));
        assert!(wave_should_repaint(false, WAVE_REST * 2.0, true));
        assert!(!wave_should_repaint(false, WAVE_REST, true));
        assert!(!wave_should_repaint(true, 1.0, false));
    }
}
