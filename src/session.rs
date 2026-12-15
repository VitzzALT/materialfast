use raw_window_handle::{HasWindowHandle, RawWindowHandle};
#[cfg(all(unix, not(target_os = "macos")))]
use std::env;
#[cfg(all(unix, not(target_os = "macos")))]
use std::ffi::OsStr;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Wayland,
    X11,
}

impl Backend {
    const WAYLAND_CODE: u8 = 1;
    const X11_CODE: u8 = 2;

    fn code(self) -> u8 {
        match self {
            Self::Wayland => Self::WAYLAND_CODE,
            Self::X11 => Self::X11_CODE,
        }
    }

    #[cfg(not(windows))]
    fn from_code(code: u8) -> Option<Self> {
        match code {
            Self::WAYLAND_CODE => Some(Self::Wayland),
            Self::X11_CODE => Some(Self::X11),
            _ => None,
        }
    }
}

static WINDOW_BACKEND: AtomicU8 = AtomicU8::new(0);

pub fn remember_window(cc: &eframe::CreationContext<'_>) {
    let backend = cc.window_handle().ok().and_then(|handle| match handle.as_raw() {
        RawWindowHandle::Wayland(_) => Some(Backend::Wayland),
        RawWindowHandle::Xlib(_) | RawWindowHandle::Xcb(_) => Some(Backend::X11),
        _ => None,
    });
    if let Some(backend) = backend {
        WINDOW_BACKEND.store(backend.code(), Relaxed);
    }
}

#[cfg(not(windows))]
pub fn is_wayland() -> bool {
    backend() == Some(Backend::Wayland)
}

#[cfg(not(windows))]
fn backend() -> Option<Backend> {
    let stored = Backend::from_code(WINDOW_BACKEND.load(Relaxed));
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        stored.or_else(|| {
            resolve(
                None,
                non_empty(env::var_os("WAYLAND_DISPLAY").as_deref()),
                non_empty(env::var_os("WAYLAND_SOCKET").as_deref()),
                non_empty(env::var_os("DISPLAY").as_deref()),
            )
        })
    }
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    {
        stored
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn non_empty(value: Option<&OsStr>) -> bool {
    value.is_some_and(|value| !value.is_empty())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn resolve(window: Option<Backend>, wayland_display: bool, wayland_socket: bool, display: bool) -> Option<Backend> {
    window.or(if wayland_display || wayland_socket {
        Some(Backend::Wayland)
    } else if display {
        Some(Backend::X11)
    } else {
        None
    })
}

#[cfg(test)]
mod tests {
    #[cfg(all(unix, not(target_os = "macos")))]
    use super::*;

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn wayland_socket_without_wayland_display_selects_wayland() {
        assert_eq!(resolve(None, false, true, true), Some(Backend::Wayland));
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn x11_is_selected_when_only_display_is_present() {
        assert_eq!(resolve(None, false, false, true), Some(Backend::X11));
        assert_eq!(resolve(None, false, false, false), None);
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn the_window_backend_wins_over_environment_guesses() {
        assert_eq!(resolve(Some(Backend::X11), true, false, true), Some(Backend::X11));
        assert_eq!(resolve(Some(Backend::Wayland), false, false, true), Some(Backend::Wayland));
    }
}
