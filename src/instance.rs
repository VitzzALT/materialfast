use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

static SHOW_REQUESTED: AtomicBool = AtomicBool::new(false);

pub fn take_show_request() -> bool {
    SHOW_REQUESTED.swap(false, Ordering::Relaxed)
}

fn activate() {
    SHOW_REQUESTED.store(true, Ordering::Relaxed);
    #[cfg(all(unix, not(target_os = "macos")))]
    if crate::wake::window_context().is_none() {
        crate::wake::request_show();
        return;
    }
    crate::wake::wake();
}

pub enum Acquire {
    Primary(Guard),
    Secondary,
}

pub struct Guard {
    #[cfg(windows)]
    mutex: *mut std::ffi::c_void,
    #[cfg(unix)]
    _lock: Option<std::fs::File>,
    #[cfg(unix)]
    socket: Option<std::path::PathBuf>,
}

impl Guard {
    fn none() -> Self {
        Self {
            #[cfg(windows)]
            mutex: std::ptr::null_mut(),
            #[cfg(unix)]
            _lock: None,
            #[cfg(unix)]
            socket: None,
        }
    }
}

#[cfg(windows)]
impl Drop for Guard {
    fn drop(&mut self) {
        if !self.mutex.is_null() {
            unsafe { windows_sys::Win32::Foundation::CloseHandle(self.mutex) };
        }
    }
}

#[cfg(unix)]
impl Drop for Guard {
    fn drop(&mut self) {
        if let Some(socket) = &self.socket {
            let _ = std::fs::remove_file(socket);
        }
    }
}

fn encode_id(app_id: &str) -> String {
    let mut encoded = String::new();
    for byte in app_id.bytes() {
        if byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_' {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(unix)]
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[cfg(unix)]
fn stem(app_id: &str) -> String {
    format!("instance-{}", encode_id(app_id))
}

#[cfg(unix)]
fn hashed_stem(app_id: &str) -> String {
    format!("instance-{:016x}", fnv1a(app_id.as_bytes()))
}

#[cfg(unix)]
fn pick_dir(
    runtime: Option<std::path::PathBuf>,
    temp: Option<std::path::PathBuf>,
    storage: std::path::PathBuf,
    exists: impl Fn(&std::path::Path) -> bool,
) -> std::path::PathBuf {
    for dir in [runtime, temp] {
        if let Some(dir) = dir.filter(|dir| dir.is_absolute())
            && exists(&dir)
        {
            return dir;
        }
    }
    storage
}

#[cfg(unix)]
fn socket_stem(app_id: &str, dir: &std::path::Path) -> String {
    let plain = stem(app_id);
    let len = dir.join(format!("{plain}.sock")).as_os_str().len();
    if len <= 100 { plain } else { hashed_stem(app_id) }
}

#[cfg(unix)]
fn signal_unix(socket: &std::path::Path, budget: Duration) -> bool {
    use std::io::Write;
    let start = Instant::now();
    loop {
        if let Ok(mut stream) = std::os::unix::net::UnixStream::connect(socket) {
            return stream.write_all(b"show\n").is_ok();
        }
        if start.elapsed() >= budget {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(unix)]
fn acquire_unix(app_id: &str, updated: bool) -> Acquire {
    use std::io::Read;
    let Some(storage) = eframe::storage_dir(app_id) else {
        return Acquire::Primary(Guard::none());
    };
    let dir = pick_dir(
        std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from),
        std::env::var_os("TMPDIR").map(std::path::PathBuf::from),
        storage,
        |dir| dir.is_dir(),
    );
    let _ = std::fs::create_dir_all(&dir);
    let name = socket_stem(app_id, &dir);
    let lock_path = dir.join(format!("{name}.lock"));
    let socket_path = dir.join(format!("{name}.sock"));
    let Ok(lock) = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
    else {
        return Acquire::Primary(Guard::none());
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match lock.try_lock() {
            Ok(()) => {
                if socket_path.exists() {
                    match std::os::unix::net::UnixStream::connect(&socket_path) {
                        Ok(mut stream) => {
                            use std::io::Write;
                            let _ = stream.write_all(b"show\n");
                            return Acquire::Secondary;
                        }
                        Err(_) => {
                            let _ = std::fs::remove_file(&socket_path);
                        }
                    }
                }
                let listener = match std::os::unix::net::UnixListener::bind(&socket_path) {
                    Ok(listener) => listener,
                    Err(_) => {
                        return Acquire::Primary(Guard {
                            _lock: Some(lock),
                            socket: None,
                        });
                    }
                };
                std::thread::spawn(move || {
                    let mut failures = 0;
                    loop {
                        match listener.accept() {
                            Ok((mut stream, _)) => {
                                failures = 0;
                                let mut buf = [0u8; 32];
                                if let Ok(read) = stream.read(&mut buf)
                                    && &buf[..read] == b"show\n"
                                {
                                    activate();
                                }
                            }
                            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                            Err(_) => {
                                failures += 1;
                                if failures >= 10 {
                                    break;
                                }
                                std::thread::sleep(Duration::from_millis(100));
                            }
                        }
                    }
                });
                return Acquire::Primary(Guard {
                    _lock: Some(lock),
                    socket: Some(socket_path),
                });
            }
            Err(std::fs::TryLockError::WouldBlock) => {
                let budget = if updated {
                    deadline.saturating_duration_since(Instant::now()).min(Duration::from_millis(250))
                } else {
                    Duration::from_secs(2)
                };
                if signal_unix(&socket_path, budget) {
                    return Acquire::Secondary;
                }
                if updated && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                }
                return Acquire::Secondary;
            }
            Err(std::fs::TryLockError::Error(_)) => return Acquire::Primary(Guard::none()),
        }
    }
}

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn signal_windows(pipe: &str, budget: Duration) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_WRITE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, WriteFile};
    let name = wide(pipe);
    let start = Instant::now();
    loop {
        let handle = unsafe {
            CreateFileW(
                name.as_ptr(),
                GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        if handle != INVALID_HANDLE_VALUE {
            let mut written = 0u32;
            let ok = unsafe { WriteFile(handle, b"show\n".as_ptr(), 5, &mut written, std::ptr::null_mut()) != 0 };
            unsafe { CloseHandle(handle) };
            return ok;
        }
        if start.elapsed() >= budget {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(windows)]
fn acquire_windows(app_id: &str, updated: bool) -> Acquire {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
    };
    use windows_sys::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};

    let encoded = encode_id(app_id);
    let mutex_name = wide(&format!("Local\\Nimbo-{encoded}"));
    let mutex: HANDLE = unsafe { CreateMutexW(std::ptr::null(), 0, mutex_name.as_ptr()) };
    if mutex == INVALID_HANDLE_VALUE || mutex.is_null() {
        return Acquire::Primary(Guard::none());
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let wait = unsafe { WaitForSingleObject(mutex, 0) };
        if wait == 0 || wait == 0x80 {
            break;
        }
        if wait == 0x102 {
            let pipe = format!(r"\\.\pipe\Nimbo-{encoded}");
            let budget = if updated {
                deadline.saturating_duration_since(Instant::now()).min(Duration::from_millis(250))
            } else {
                Duration::from_secs(2)
            };
            if signal_windows(&pipe, budget) {
                unsafe { CloseHandle(mutex) };
                return Acquire::Secondary;
            }
            if updated && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            unsafe { CloseHandle(mutex) };
            return Acquire::Secondary;
        }
        break;
    }
    let pipe = format!(r"\\.\pipe\Nimbo-{encoded}");
    let pipe_wide = wide(&pipe);
    let first = unsafe {
        CreateNamedPipeW(
            pipe_wide.as_ptr(),
            PIPE_ACCESS_DUPLEX,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
            PIPE_UNLIMITED_INSTANCES,
            4096,
            4096,
            0,
            std::ptr::null(),
        )
    };
    if first != INVALID_HANDLE_VALUE && !first.is_null() {
        let first = first as usize;
        std::thread::spawn(move || {
            use windows_sys::Win32::Storage::FileSystem::ReadFile;
            let mut handle = first;
            loop {
                let connected = unsafe { ConnectNamedPipe(handle as HANDLE, std::ptr::null_mut()) };
                let last_error = unsafe { windows_sys::Win32::Foundation::GetLastError() };
                if connected == 0 && last_error != 535 {
                    unsafe { CloseHandle(handle as HANDLE) };
                    handle = unsafe {
                        CreateNamedPipeW(
                            pipe_wide.as_ptr(),
                            PIPE_ACCESS_DUPLEX,
                            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                            PIPE_UNLIMITED_INSTANCES,
                            4096,
                            4096,
                            0,
                            std::ptr::null(),
                        )
                    } as usize;
                    if handle as HANDLE == INVALID_HANDLE_VALUE || handle == 0 {
                        break;
                    }
                    continue;
                }
                let mut buf = [0u8; 32];
                let mut read = 0u32;
                let ok = unsafe { ReadFile(handle as HANDLE, buf.as_mut_ptr(), 32, &mut read, std::ptr::null_mut()) };
                if ok != 0 && &buf[..read as usize] == b"show\n" {
                    activate();
                }
                unsafe {
                    DisconnectNamedPipe(handle as HANDLE);
                    CloseHandle(handle as HANDLE);
                }
                handle = unsafe {
                    CreateNamedPipeW(
                        pipe_wide.as_ptr(),
                        PIPE_ACCESS_DUPLEX,
                        PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                        PIPE_UNLIMITED_INSTANCES,
                        4096,
                        4096,
                        0,
                        std::ptr::null(),
                    )
                } as usize;
                if handle as HANDLE == INVALID_HANDLE_VALUE || handle == 0 {
                    break;
                }
            }
        });
    }
    Acquire::Primary(Guard { mutex })
}

pub fn acquire(app_id: &str, updated: bool) -> Acquire {
    #[cfg(windows)]
    {
        acquire_windows(app_id, updated)
    }
    #[cfg(unix)]
    {
        acquire_unix(app_id, updated)
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = (app_id, updated);
        Acquire::Primary(Guard::none())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_encoding_is_injective() {
        assert_eq!(encode_id("nimbo"), "nimbo");
        assert_eq!(encode_id("nimbo-dev"), "nimbo-dev");
        assert_ne!(encode_id("nimbo-a_b"), encode_id("nimbo-a-b"));
        assert_eq!(encode_id("nimbo/a b"), "nimbo%2Fa%20b");
    }

    #[cfg(unix)]
    #[test]
    fn hashed_stem_is_stable_and_short() {
        let first = hashed_stem("nimbo-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        assert_eq!(first, hashed_stem("nimbo-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"));
        assert_eq!(first.len(), "instance-".len() + 16);
        assert_ne!(first, hashed_stem("nimbo-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"));
    }

    #[cfg(unix)]
    #[test]
    fn runtime_dir_wins_over_temp_and_storage() {
        let runtime = std::path::PathBuf::from("/run/user/1000");
        let temp = std::path::PathBuf::from("/tmp/user");
        let storage = std::path::PathBuf::from("/home/u/.local/share/nimbo");
        assert_eq!(
            pick_dir(Some(runtime.clone()), Some(temp.clone()), storage.clone(), |_| true),
            runtime
        );
        assert_eq!(pick_dir(None, Some(temp.clone()), storage.clone(), |_| true), temp);
        assert_eq!(
            pick_dir(Some(std::path::PathBuf::from("relative")), None, storage.clone(), |_| true),
            storage
        );
        assert_eq!(pick_dir(Some(runtime), None, storage.clone(), |_| false), storage);
    }

    #[cfg(unix)]
    #[test]
    fn socket_stem_falls_back_to_hash_when_path_is_too_long() {
        let dir = std::path::PathBuf::from("/tmp");
        assert_eq!(socket_stem("nimbo-dev", &dir), "instance-nimbo-dev");
        let long = std::path::PathBuf::from(format!("/tmp/{}", "x".repeat(120)));
        assert_eq!(socket_stem("nimbo-dev", &long), hashed_stem("nimbo-dev"));
    }
}
