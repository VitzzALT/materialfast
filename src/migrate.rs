use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

const OLD_ID: &str = "tubefast";
const NEW_ID: &str = "nimbo";
const MARKER: &str = ".nimbo-migrated";
const CLAIM: &str = ".nimbo-claim";
const MARKER_VERSION: &str = "1";
const APP_RON: &str = "app.ron";
const SKIPPED_SUFFIXES: [&str; 3] = [".lock", ".tmp", ".partial"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Migrated,
    AlreadyThere,
    NoSource,
    Locked,
    SuspectDestination,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Report {
    pub outcome: Outcome,
    pub skipped: Vec<PathBuf>,
}

impl Report {
    fn new(outcome: Outcome) -> Self {
        Self {
            outcome,
            skipped: Vec::new(),
        }
    }
}

enum DestState {
    Absent,
    Empty,
    Valid,
    Suspect,
}

fn id_pair(current: &str) -> Option<(String, String)> {
    let suffix = current.strip_prefix(NEW_ID).or_else(|| current.strip_prefix(OLD_ID))?;
    let name_valid = match suffix.strip_prefix('-') {
        None => suffix.is_empty(),
        Some(name) => !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
    };
    name_valid.then(|| (format!("{OLD_ID}{suffix}"), format!("{NEW_ID}{suffix}")))
}

pub fn profile_dirs() -> Option<(PathBuf, PathBuf)> {
    let (old_id, new_id) = id_pair(crate::app_id())?;
    Some((eframe::storage_dir(&old_id)?, eframe::storage_dir(&new_id)?))
}

fn dest_name(dir: &Path) -> String {
    dir.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| NEW_ID.to_owned())
}

fn lock_path_for(new_dir: &Path) -> Option<PathBuf> {
    Some(new_dir.parent()?.join(format!(".{}.migrate-lock", dest_name(new_dir))))
}

fn staging_dir(new_dir: &Path) -> Option<PathBuf> {
    Some(new_dir.parent()?.join(format!(".{}.partial", dest_name(new_dir))))
}

fn try_acquire_lock(new_dir: &Path) -> Result<Option<File>, String> {
    let parent = new_dir.parent().ok_or_else(|| format!("no parent for {}", new_dir.display()))?;
    fs::create_dir_all(parent).map_err(|error| format!("could not create {}: {error}", parent.display()))?;
    let path = lock_path_for(new_dir).ok_or_else(|| format!("no parent for {}", new_dir.display()))?;
    let mut options = OpenOptions::new();
    options.write(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options
        .open(&path)
        .map_err(|error| format!("could not open {}: {error}", path.display()))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(format!("could not lock {}: {error}", path.display())),
    }
}

pub fn migrate(old_dir: &Path, new_dir: &Path) -> Result<Report, String> {
    if !old_dir.is_dir() {
        return Ok(Report::new(Outcome::NoSource));
    }
    let _guard = match try_acquire_lock(new_dir)? {
        Some(guard) => guard,
        None => return Ok(Report::new(Outcome::Locked)),
    };
    match dir_is_empty(old_dir) {
        Ok(true) => return Ok(Report::new(Outcome::NoSource)),
        Ok(false) => {}
        Err(error) => return Err(error),
    }
    match inspect_destination(new_dir)? {
        DestState::Valid => return Ok(Report::new(Outcome::AlreadyThere)),
        DestState::Suspect => return Ok(Report::new(Outcome::SuspectDestination)),
        DestState::Absent | DestState::Empty => {}
    }

    let parent = new_dir
        .parent()
        .ok_or_else(|| format!("no parent for {}", new_dir.display()))?
        .to_path_buf();
    clean_staging(&parent, new_dir)?;
    discard_stale_claim(new_dir)?;
    let staging = staging_dir(new_dir).ok_or_else(|| format!("no parent for {}", new_dir.display()))?;

    let mut skipped = Vec::new();
    let copied = copy_tree(old_dir, &staging, &mut skipped)
        .and_then(|()| write_marker(&staging, old_dir, new_dir))
        .and_then(|()| validate_staging(&staging, new_dir));
    if let Err(error) = copied {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    let outcome = match publish(&staging, new_dir) {
        Ok(outcome) => outcome,
        Err(error) => {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }
    };
    Ok(Report { outcome, skipped })
}

fn remove_path(path: &Path) -> Result<(), String> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("could not stat {}: {error}", path.display())),
    };
    let result = if metadata.file_type().is_symlink() || !metadata.is_dir() {
        fs::remove_file(path)
    } else {
        fs::remove_dir_all(path)
    };
    result.map_err(|error| format!("could not remove {}: {error}", path.display()))
}

fn clean_staging(parent: &Path, new_dir: &Path) -> Result<(), String> {
    let dest = dest_name(new_dir);
    let exact = format!(".{dest}.partial");
    let prefix = format!(".{dest}.partial-");
    let entries = fs::read_dir(parent).map_err(|error| format!("could not read {}: {error}", parent.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("could not read {}: {error}", parent.display()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == exact || name.starts_with(&prefix) {
            let path = entry.path();
            remove_path(&path)?;
            if fs::symlink_metadata(&path).is_ok() {
                return Err(format!("could not clean stale staging {}", path.display()));
            }
        }
    }
    Ok(())
}

fn inspect_destination(new_dir: &Path) -> Result<DestState, String> {
    let metadata = match fs::symlink_metadata(new_dir) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(DestState::Absent),
        Err(error) => return Err(format!("could not stat {}: {error}", new_dir.display())),
    };
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Ok(DestState::Suspect);
    }
    if dest_is_effectively_empty(new_dir)? {
        return Ok(DestState::Empty);
    }
    if valid_destination(new_dir) {
        Ok(DestState::Valid)
    } else {
        Ok(DestState::Suspect)
    }
}

fn valid_destination(dir: &Path) -> bool {
    let Ok(marker) = fs::read_to_string(dir.join(MARKER)) else {
        return false;
    };
    if !marker_valid(&marker, &dest_name(dir)) {
        return false;
    }
    match fs::symlink_metadata(dir.join(APP_RON)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => true,
        Ok(_) => app_ron_valid(&dir.join(APP_RON)),
        Err(_) => false,
    }
}

fn marker_valid(text: &str, expected_destination: &str) -> bool {
    let (mut version, mut origin, mut destination) = (None, None, None);
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            return false;
        };
        match key {
            "version" => version = Some(value),
            "origin" => origin = Some(value),
            "destination" => destination = Some(value),
            _ => return false,
        }
    }
    version == Some(MARKER_VERSION)
        && destination == Some(expected_destination)
        && origin.is_some_and(|origin| origin == OLD_ID || origin.strip_prefix(OLD_ID).is_some_and(|suffix| suffix.starts_with('-')))
}

fn write_marker(dir: &Path, old_dir: &Path, new_dir: &Path) -> Result<(), String> {
    let path = dir.join(MARKER);
    let text = format!(
        "version={MARKER_VERSION}\norigin={}\ndestination={}\n",
        dest_name(old_dir),
        dest_name(new_dir)
    );
    fs::write(&path, text).map_err(|error| format!("could not write {}: {error}", path.display()))?;
    sync_file(&path)
}

fn validate_staging(staging: &Path, new_dir: &Path) -> Result<(), String> {
    if fs::symlink_metadata(staging.join(APP_RON)).is_ok() && !app_ron_valid(&staging.join(APP_RON)) {
        return Err(format!("{} failed validation", staging.join(APP_RON).display()));
    }
    let marker =
        fs::read_to_string(staging.join(MARKER)).map_err(|error| format!("could not read {}: {error}", staging.join(MARKER).display()))?;
    if !marker_valid(&marker, &dest_name(new_dir)) {
        return Err(format!("{} failed validation", staging.join(MARKER).display()));
    }
    Ok(())
}

fn app_ron_valid(path: &Path) -> bool {
    fs::read_to_string(path).is_ok_and(|text| ron_string_map_valid(&text))
}

fn skip_ws(bytes: &[u8], at: &mut usize) {
    while *at < bytes.len() && bytes[*at].is_ascii_whitespace() {
        *at += 1;
    }
}

fn parse_ron_string(bytes: &[u8], at: &mut usize) -> bool {
    if *at >= bytes.len() || bytes[*at] != b'"' {
        return false;
    }
    *at += 1;
    while *at < bytes.len() {
        match bytes[*at] {
            b'\\' => {
                *at += 1;
                if *at >= bytes.len() {
                    return false;
                }
                *at += 1;
            }
            b'"' => {
                *at += 1;
                return true;
            }
            0..=0x1f => return false,
            _ => *at += 1,
        }
    }
    false
}

fn ron_string_map_valid(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut at = 0;
    skip_ws(bytes, &mut at);
    if at >= bytes.len() || bytes[at] != b'{' {
        return false;
    }
    at += 1;
    skip_ws(bytes, &mut at);
    if at < bytes.len() && bytes[at] == b'}' {
        at += 1;
        skip_ws(bytes, &mut at);
        return at == bytes.len();
    }
    loop {
        if !parse_ron_string(bytes, &mut at) {
            return false;
        }
        skip_ws(bytes, &mut at);
        if at >= bytes.len() || bytes[at] != b':' {
            return false;
        }
        at += 1;
        skip_ws(bytes, &mut at);
        if !parse_ron_string(bytes, &mut at) {
            return false;
        }
        skip_ws(bytes, &mut at);
        if at < bytes.len() && bytes[at] == b',' {
            at += 1;
            skip_ws(bytes, &mut at);
            if at < bytes.len() && bytes[at] == b'}' {
                at += 1;
                break;
            }
            continue;
        }
        if at < bytes.len() && bytes[at] == b'}' {
            at += 1;
            break;
        }
        return false;
    }
    skip_ws(bytes, &mut at);
    at == bytes.len()
}

fn dir_is_empty(dir: &Path) -> Result<bool, String> {
    let mut entries = fs::read_dir(dir).map_err(|error| format!("could not read {}: {error}", dir.display()))?;
    Ok(entries.next().is_none())
}

fn sync_file(path: &Path) -> Result<(), String> {
    let attempt = || -> io::Result<()> {
        match OpenOptions::new().write(true).open(path) {
            Ok(file) => file.sync_all(),
            Err(_) => File::open(path)?.sync_all(),
        }
    };
    attempt().map_err(|error| format!("could not sync {}: {error}", path.display()))
}

fn sync_dir(path: &Path) {
    #[cfg(unix)]
    if let Ok(file) = File::open(path) {
        let _ = file.sync_all();
    }
    #[cfg(not(unix))]
    let _ = path;
}

fn copy_tree(source: &Path, target: &Path, skipped: &mut Vec<PathBuf>) -> Result<(), String> {
    fs::create_dir_all(target).map_err(|error| format!("could not create {}: {error}", target.display()))?;
    copy_permissions(source, target)?;
    let entries = fs::read_dir(source).map_err(|error| format!("could not read {}: {error}", source.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("could not read {}: {error}", source.display()))?;
        let from = entry.path();
        let to = target.join(entry.file_name());
        let kind = entry
            .file_type()
            .map_err(|error| format!("could not stat {}: {error}", from.display()))?;
        if kind.is_symlink() {
            skipped.push(from);
            continue;
        }
        if kind.is_dir() {
            copy_tree(&from, &to, skipped)?;
            continue;
        }
        if !kind.is_file() {
            skipped.push(from);
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if SKIPPED_SUFFIXES.iter().any(|suffix| name.ends_with(suffix)) {
            skipped.push(from);
            continue;
        }
        fs::copy(&from, &to).map_err(|error| format!("could not copy {}: {error}", from.display()))?;
        sync_file(&to)?;
        copy_permissions(&from, &to)?;
    }
    sync_dir(target);
    Ok(())
}

#[cfg(target_os = "linux")]
fn rename_no_replace(from: &Path, to: &Path) -> io::Result<()> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, "path contains NUL");
    let c_from = CString::new(from.as_os_str().as_bytes()).map_err(|_| invalid())?;
    let c_to = CString::new(to.as_os_str().as_bytes()).map_err(|_| invalid())?;
    let copied = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            c_from.as_ptr(),
            libc::AT_FDCWD,
            c_to.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if copied == 0 {
        return Ok(());
    }
    Err(io::Error::last_os_error())
}

#[cfg(target_os = "linux")]
fn no_replace_unavailable(error: &io::Error) -> bool {
    matches!(error.raw_os_error(), Some(38) | Some(22) | Some(95))
}

fn publish_into_empty(staging: &Path, new_dir: &Path) -> Result<(), String> {
    let mut entries: Vec<(PathBuf, PathBuf)> = Vec::new();
    let read = fs::read_dir(staging).map_err(|error| format!("could not read {}: {error}", staging.display()))?;
    for entry in read {
        let entry = entry.map_err(|error| format!("could not read {}: {error}", staging.display()))?;
        let name = entry.file_name();
        entries.push((entry.path(), new_dir.join(name)));
    }
    entries.sort_by_key(|(_, to)| to.file_name().is_some_and(|name| name == MARKER));
    let mut moved: Vec<PathBuf> = Vec::new();
    for (from, to) in &entries {
        if let Err(error) = fs::rename(from, to) {
            for moved_path in &moved {
                let _ = remove_path(moved_path);
            }
            return Err(format!("could not move {} into {}: {error}", from.display(), to.display()));
        }
        moved.push(to.clone());
    }
    let _ = fs::remove_dir(staging);
    Ok(())
}

fn create_claim(new_dir: &Path) -> Result<Option<PathBuf>, String> {
    let claim = new_dir.join(CLAIM);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    match options.open(&claim) {
        Ok(file) => {
            file.sync_all()
                .map_err(|error| format!("could not sync {}: {error}", claim.display()))?;
            Ok(Some(claim))
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(None),
        Err(error) => Err(format!("could not create {}: {error}", claim.display())),
    }
}

fn dest_is_effectively_empty(new_dir: &Path) -> Result<bool, String> {
    let entries = fs::read_dir(new_dir).map_err(|error| format!("could not read {}: {error}", new_dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("could not read {}: {error}", new_dir.display()))?;
        if entry.file_name().to_string_lossy() != CLAIM {
            return Ok(false);
        }
    }
    Ok(true)
}

fn discard_stale_claim(new_dir: &Path) -> Result<(), String> {
    let claim = new_dir.join(CLAIM);
    if fs::symlink_metadata(&claim).is_err() {
        return Ok(());
    }
    if dest_is_effectively_empty(new_dir)? {
        remove_path(&claim)?;
        if fs::symlink_metadata(&claim).is_ok() {
            return Err(format!("could not clean stale claim {}", claim.display()));
        }
    }
    Ok(())
}

fn claim_and_publish(staging: &Path, new_dir: &Path) -> Result<Outcome, String> {
    let token = match create_claim(new_dir) {
        Ok(Some(token)) => token,
        Ok(None) => {
            let _ = fs::remove_dir_all(staging);
            return match inspect_destination(new_dir)? {
                DestState::Valid => Ok(Outcome::AlreadyThere),
                _ => Ok(Outcome::SuspectDestination),
            };
        }
        Err(error) => return Err(error),
    };
    if let Err(error) = copy_permissions(staging, new_dir) {
        let _ = fs::remove_file(&token);
        return Err(error);
    }
    match publish_into_empty(staging, new_dir) {
        Ok(()) => {
            sync_dir(new_dir);
            if let Some(parent) = new_dir.parent() {
                sync_dir(parent);
            }
            let _ = fs::remove_file(&token);
            Ok(Outcome::Migrated)
        }
        Err(error) => {
            let _ = fs::remove_file(&token);
            Err(error)
        }
    }
}

fn publish_by_claim(staging: &Path, new_dir: &Path) -> Result<Outcome, String> {
    match fs::create_dir(new_dir) {
        Ok(()) => claim_and_publish(staging, new_dir),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => match inspect_destination(new_dir)? {
            DestState::Valid => {
                let _ = fs::remove_dir_all(staging);
                Ok(Outcome::AlreadyThere)
            }
            DestState::Suspect => {
                let _ = fs::remove_dir_all(staging);
                Ok(Outcome::SuspectDestination)
            }
            DestState::Empty => claim_and_publish(staging, new_dir),
            DestState::Absent => Err(format!("destination {} vanished during publication", new_dir.display())),
        },
        Err(error) => Err(format!("could not claim {}: {error}", new_dir.display())),
    }
}

fn publish(staging: &Path, new_dir: &Path) -> Result<Outcome, String> {
    #[cfg(target_os = "linux")]
    {
        match rename_no_replace(staging, new_dir) {
            Ok(()) => {
                if let Some(parent) = new_dir.parent() {
                    sync_dir(parent);
                }
                return Ok(Outcome::Migrated);
            }
            Err(error) if no_replace_unavailable(&error) => {
                return Err(format!("RENAME_NOREPLACE is unavailable for {}: {error}", new_dir.display()));
            }
            Err(_) => {}
        }
    }
    publish_by_claim(staging, new_dir)
}

#[cfg(unix)]
fn copy_permissions(source: &Path, target: &Path) -> Result<(), String> {
    let permissions = fs::metadata(source)
        .map_err(|error| format!("could not stat {}: {error}", source.display()))?
        .permissions();
    fs::set_permissions(target, permissions).map_err(|error| format!("could not set permissions on {}: {error}", target.display()))?;
    Ok(())
}

#[cfg(not(unix))]
fn copy_permissions(_source: &Path, _target: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);
    const VALID_RON: &str = "{\n    \"window\": \"geometry\",\n}\n";

    fn scratch(name: &str) -> PathBuf {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("nimbo-migrate-{name}-{}-{unique}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn sample_tree(root: &Path) {
        write(&root.join("app.ron"), VALID_RON);
        write(&root.join("session.bin"), "secret-session");
        write(&root.join(".hidden"), "hidden");
        write(&root.join("translations").join("abc.PT-BR.json"), "[]");
        write(&root.join("signin-profile").join("Cookies"), "cookies");
    }

    fn outcome(old: &Path, new: &Path) -> Outcome {
        migrate(old, new).unwrap().outcome
    }

    #[test]
    fn id_pair_accepts_both_ids_and_rejects_invalid_suffixes() {
        let pair = |old: &str, new: &str| Some((old.to_owned(), new.to_owned()));
        assert_eq!(id_pair("tubefast"), pair("tubefast", "nimbo"));
        assert_eq!(id_pair("nimbo"), pair("tubefast", "nimbo"));
        assert_eq!(id_pair("tubefast-dev"), pair("tubefast-dev", "nimbo-dev"));
        assert_eq!(id_pair("nimbo-dev"), pair("tubefast-dev", "nimbo-dev"));
        assert_eq!(id_pair("tubefast-work_1"), pair("tubefast-work_1", "nimbo-work_1"));
        assert_eq!(id_pair("nimbo-work_1"), pair("tubefast-work_1", "nimbo-work_1"));
        assert_eq!(id_pair("tubefast-a-b-c"), pair("tubefast-a-b-c", "nimbo-a-b-c"));
        assert_eq!(id_pair("nimbo-a-b-c"), pair("tubefast-a-b-c", "nimbo-a-b-c"));
        assert_eq!(id_pair("other"), None);
        assert_eq!(id_pair("materialfast"), None);
        assert_eq!(id_pair("nimbox"), None);
        assert_eq!(id_pair("tubefastx"), None);
        assert_eq!(id_pair("nimbo-"), None);
        assert_eq!(id_pair("tubefast-"), None);
        assert_eq!(id_pair("nimbo-two words"), None);
        assert_eq!(id_pair("tubefast-dev!"), None);
        assert_eq!(id_pair("nimbo-é"), None);
    }

    #[test]
    fn ron_map_validation_accepts_well_formed_and_rejects_torn_files() {
        assert!(ron_string_map_valid(VALID_RON));
        assert!(ron_string_map_valid("{}"));
        assert!(ron_string_map_valid("{\"a\": \"b\\\"}still a string\", \"c\": \"d\"}"));
        assert!(!ron_string_map_valid(""));
        assert!(!ron_string_map_valid("{\n    \"window\": \"geometry\",\n"));
        assert!(!ron_string_map_valid("{\"window\": \"unterminated"));
        assert!(!ron_string_map_valid("{\"window\" \"geometry\"}"));
        assert!(!ron_string_map_valid("{\"window\": \"geometry\"} trailing"));
        assert!(!ron_string_map_valid("saved"));
    }

    #[test]
    fn first_migration_copies_the_whole_tree_and_keeps_the_source() {
        let base = scratch("first");
        let old = base.join("tubefast-dev");
        let new = base.join("nimbo-dev");
        sample_tree(&old);

        assert_eq!(outcome(&old, &new), Outcome::Migrated);

        assert_eq!(fs::read_to_string(new.join("app.ron")).unwrap(), VALID_RON);
        assert_eq!(fs::read_to_string(new.join("session.bin")).unwrap(), "secret-session");
        assert_eq!(fs::read_to_string(new.join(".hidden")).unwrap(), "hidden");
        assert_eq!(fs::read_to_string(new.join("translations").join("abc.PT-BR.json")).unwrap(), "[]");
        assert_eq!(fs::read_to_string(new.join("signin-profile").join("Cookies")).unwrap(), "cookies");
        let marker = fs::read_to_string(new.join(MARKER)).unwrap();
        assert!(marker.contains("version=1"));
        assert!(marker.contains("origin=tubefast-dev"));
        assert!(marker.contains("destination=nimbo-dev"));
        assert_eq!(fs::read_to_string(old.join("app.ron")).unwrap(), VALID_RON);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn repeating_the_migration_never_overwrites_newer_data() {
        let base = scratch("again");
        let old = base.join("tubefast");
        let new = base.join("nimbo");
        sample_tree(&old);
        assert_eq!(outcome(&old, &new), Outcome::Migrated);

        write(&new.join("app.ron"), "{\n    \"window\": \"newer\",\n}\n");
        write(&old.join("app.ron"), VALID_RON);

        assert_eq!(outcome(&old, &new), Outcome::AlreadyThere);
        assert!(fs::read_to_string(new.join("app.ron")).unwrap().contains("newer"));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_valid_existing_destination_is_recognized() {
        let base = scratch("validdest");
        let old = base.join("tubefast");
        let new = base.join("nimbo");
        sample_tree(&old);
        write(&new.join("app.ron"), VALID_RON);
        write_marker(&new, &old, &new).unwrap();

        assert_eq!(outcome(&old, &new), Outcome::AlreadyThere);
        assert_eq!(fs::read_to_string(new.join("app.ron")).unwrap(), VALID_RON);
        assert!(!new.join("session.bin").exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_destination_without_a_valid_marker_is_suspect_and_untouched() {
        let base = scratch("suspectnomarker");
        let old = base.join("tubefast");
        let new = base.join("nimbo");
        sample_tree(&old);
        write(&new.join("keep.txt"), "do not touch");

        assert_eq!(outcome(&old, &new), Outcome::SuspectDestination);
        assert_eq!(fs::read_to_string(new.join("keep.txt")).unwrap(), "do not touch");
        assert!(!new.join("app.ron").exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_destination_with_an_invalid_marker_is_suspect_and_untouched() {
        let base = scratch("suspectbadmarker");
        let old = base.join("tubefast");
        let new = base.join("nimbo");
        sample_tree(&old);
        write(&new.join("app.ron"), VALID_RON);
        write(&new.join(MARKER), "nonsense\n");

        assert_eq!(outcome(&old, &new), Outcome::SuspectDestination);
        assert_eq!(fs::read_to_string(new.join(MARKER)).unwrap(), "nonsense\n");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn an_invalid_source_app_ron_is_never_published() {
        let base = scratch("badron");
        let old = base.join("tubefast");
        let new = base.join("nimbo");
        write(&old.join("app.ron"), "{\"window\": \"unterminated");
        write(&old.join("session.bin"), "secret-session");

        assert!(migrate(&old, &new).is_err());
        assert!(!new.exists());
        assert_eq!(fs::read_to_string(old.join("session.bin")).unwrap(), "secret-session");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_missing_or_empty_source_is_a_noop() {
        let base = scratch("nosource");
        let old = base.join("tubefast");
        let new = base.join("nimbo");

        assert_eq!(outcome(&old, &new), Outcome::NoSource);
        assert!(!new.exists());

        fs::create_dir_all(&old).unwrap();
        assert_eq!(outcome(&old, &new), Outcome::NoSource);
        assert!(!new.exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn orphan_staging_from_earlier_attempts_is_cleaned_under_lock() {
        let base = scratch("orphans");
        let old = base.join("tubefast");
        let new = base.join("nimbo");
        sample_tree(&old);
        fs::create_dir_all(&new).unwrap();
        write(&base.join(".nimbo.partial").join("junk.txt"), "interrupted");
        write(&base.join(".nimbo.partial-999999").join("junk.txt"), "interrupted");

        assert_eq!(outcome(&old, &new), Outcome::Migrated);
        assert_eq!(fs::read_to_string(new.join("app.ron")).unwrap(), VALID_RON);
        assert!(!new.join("junk.txt").exists());
        assert!(!base.join(".nimbo.partial").exists());
        assert!(!base.join(".nimbo.partial-999999").exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[cfg(unix)]
    #[test]
    fn a_staging_cleanup_failure_aborts_without_touching_source_or_destination() {
        use std::os::unix::fs::PermissionsExt;

        let base = scratch("cleanfail");
        let old = base.join("tubefast");
        let new = base.join("nimbo");
        sample_tree(&old);
        let staging = base.join(".nimbo.partial");
        write(&staging.join("junk.txt"), "interrupted");
        fs::set_permissions(&staging, fs::Permissions::from_mode(0o500)).unwrap();

        assert!(migrate(&old, &new).is_err());
        assert!(!new.exists());
        assert_eq!(fs::read_to_string(old.join("app.ron")).unwrap(), VALID_RON);

        fs::set_permissions(&staging, fs::Permissions::from_mode(0o700)).unwrap();
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn lock_and_temp_files_are_skipped_but_suffix_directories_are_copied() {
        let base = scratch("locks");
        let old = base.join("tubefast");
        let new = base.join("nimbo");
        write(&old.join("app.ron"), VALID_RON);
        write(&old.join("session.lock"), "");
        write(&old.join("deepl.lock"), "");
        write(&old.join("session.tmp"), "staged");
        write(&old.join("app.partial"), "staged");
        write(&old.join("cache.tmp").join("inner.txt"), "kept");
        write(&old.join("data.lock").join("inner.txt"), "kept");

        let report = migrate(&old, &new).unwrap();
        assert_eq!(report.outcome, Outcome::Migrated);
        assert!(new.join("app.ron").exists());
        assert_eq!(fs::read_to_string(new.join("cache.tmp").join("inner.txt")).unwrap(), "kept");
        assert_eq!(fs::read_to_string(new.join("data.lock").join("inner.txt")).unwrap(), "kept");
        assert!(!new.join("session.lock").exists());
        assert!(!new.join("deepl.lock").exists());
        assert!(!new.join("session.tmp").exists());
        assert!(!new.join("app.partial").exists());
        assert!(report.skipped.contains(&old.join("session.lock")));
        assert!(report.skipped.contains(&old.join("session.tmp")));
        assert!(report.skipped.contains(&old.join("app.partial")));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_held_lock_blocks_the_same_profile_but_not_other_profiles() {
        let base = scratch("locked");
        let old = base.join("tubefast");
        let new = base.join("nimbo");
        sample_tree(&old);
        let holder = File::create(lock_path_for(&new).unwrap()).unwrap();
        holder.try_lock().unwrap();

        assert_eq!(outcome(&old, &new), Outcome::Locked);
        assert!(!new.exists());

        let old_dev = base.join("tubefast-dev");
        let new_dev = base.join("nimbo-dev");
        sample_tree(&old_dev);
        assert_eq!(outcome(&old_dev, &new_dev), Outcome::Migrated);

        drop(holder);
        assert_eq!(outcome(&old, &new), Outcome::Migrated);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn profiles_migrate_independently() {
        let base = scratch("profiles");
        let old_default = base.join("tubefast");
        let old_dev = base.join("tubefast-dev");
        let new_default = base.join("nimbo");
        let new_dev = base.join("nimbo-dev");
        write(&old_default.join("app.ron"), VALID_RON);
        write(&old_dev.join("app.ron"), VALID_RON);

        assert_eq!(outcome(&old_default, &new_default), Outcome::Migrated);
        assert_eq!(outcome(&old_dev, &new_dev), Outcome::Migrated);
        assert!(new_default.join(MARKER).exists());
        assert!(new_dev.join(MARKER).exists());
        let _ = fs::remove_dir_all(&base);
    }

    fn prepared_staging(base: &Path) -> PathBuf {
        let staging = base.join(".nimbo.partial");
        write(&staging.join("app.ron"), VALID_RON);
        write_marker(&staging, &base.join("tubefast"), &base.join("nimbo")).unwrap();
        staging
    }

    #[test]
    fn publish_never_overwrites_a_destination_created_concurrently() {
        let base = scratch("publishvalid");
        let new = base.join("nimbo");
        write(&new.join("app.ron"), VALID_RON);
        write_marker(&new, &base.join("tubefast"), &new).unwrap();
        let staging = prepared_staging(&base);

        assert_eq!(publish(&staging, &new).unwrap(), Outcome::AlreadyThere);
        assert!(!staging.exists());
        assert_eq!(fs::read_to_string(new.join("app.ron")).unwrap(), VALID_RON);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn publish_into_a_suspect_destination_leaves_it_untouched() {
        let base = scratch("publishsuspect");
        let new = base.join("nimbo");
        write(&new.join("keep.txt"), "do not touch");
        let staging = prepared_staging(&base);

        assert_eq!(publish(&staging, &new).unwrap(), Outcome::SuspectDestination);
        assert!(!staging.exists());
        assert_eq!(fs::read_to_string(new.join("keep.txt")).unwrap(), "do not touch");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn publish_into_an_empty_destination_moves_the_marker_last() {
        let base = scratch("publishempty");
        let new = base.join("nimbo");
        fs::create_dir_all(&new).unwrap();
        let staging = prepared_staging(&base);

        assert_eq!(publish(&staging, &new).unwrap(), Outcome::Migrated);
        assert!(new.join("app.ron").exists());
        assert!(new.join(MARKER).exists());
        assert!(!staging.exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[cfg(unix)]
    #[test]
    fn publishing_into_a_preexisting_empty_destination_keeps_the_same_directory() {
        use std::os::unix::fs::MetadataExt;

        let base = scratch("publishinode");
        let new = base.join("nimbo");
        fs::create_dir_all(&new).unwrap();
        let inode = fs::metadata(&new).unwrap().ino();
        let staging = prepared_staging(&base);

        assert_eq!(publish(&staging, &new).unwrap(), Outcome::Migrated);
        assert_eq!(fs::metadata(&new).unwrap().ino(), inode);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn claim_publication_creates_an_absent_destination() {
        let base = scratch("claimabsent");
        let new = base.join("nimbo");
        let staging = prepared_staging(&base);

        assert_eq!(publish_by_claim(&staging, &new).unwrap(), Outcome::Migrated);
        assert!(new.join("app.ron").exists());
        assert!(new.join(MARKER).exists());
        assert!(!staging.exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn claim_publication_classifies_a_concurrently_created_destination() {
        let base = scratch("claimvalid");
        let new = base.join("nimbo");
        write(&new.join("app.ron"), VALID_RON);
        write_marker(&new, &base.join("tubefast"), &new).unwrap();
        let staging = prepared_staging(&base);

        assert_eq!(publish_by_claim(&staging, &new).unwrap(), Outcome::AlreadyThere);
        assert!(!staging.exists());
        let _ = fs::remove_dir_all(&base);

        let base = scratch("claimsuspect");
        let new = base.join("nimbo");
        write(&new.join("keep.txt"), "do not touch");
        let staging = prepared_staging(&base);

        assert_eq!(publish_by_claim(&staging, &new).unwrap(), Outcome::SuspectDestination);
        assert_eq!(fs::read_to_string(new.join("keep.txt")).unwrap(), "do not touch");
        assert!(!staging.exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_claim_token_held_by_another_publisher_blocks_publication_without_being_removed() {
        let base = scratch("claimheld");
        let new = base.join("nimbo");
        fs::create_dir_all(&new).unwrap();
        write(&new.join(CLAIM), "");
        let staging = prepared_staging(&base);

        assert_eq!(publish_by_claim(&staging, &new).unwrap(), Outcome::SuspectDestination);
        assert!(new.join(CLAIM).exists());
        assert!(!new.join("app.ron").exists());
        assert!(!staging.exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn entrywise_failure_removes_only_the_claim_token_it_created() {
        let base = scratch("claimrollback");
        let new = base.join("nimbo");
        let staging = base.join(".nimbo.partial");
        write(&staging.join("a.txt"), "ours");
        write(&staging.join("b.txt"), "ours");
        write(&staging.join(MARKER), "marker");
        write(&new.join("b.txt").join("keep.txt"), "pre-existing");

        assert!(claim_and_publish(&staging, &new).is_err());
        assert!(!new.join(CLAIM).exists());
        assert_eq!(fs::read_to_string(new.join("b.txt").join("keep.txt")).unwrap(), "pre-existing");
        assert!(!new.join("a.txt").exists());
        assert!(!new.join(MARKER).exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn entrywise_failure_rolls_back_without_touching_preexisting_entries() {
        let base = scratch("rollback");
        let new = base.join("nimbo");
        let staging = base.join(".nimbo.partial");
        write(&staging.join("a.txt"), "ours");
        write(&staging.join("b.txt"), "ours");
        write(&staging.join(MARKER), "marker");
        write(&new.join("b.txt").join("keep.txt"), "pre-existing");

        assert!(publish_into_empty(&staging, &new).is_err());
        assert_eq!(fs::read_to_string(new.join("b.txt").join("keep.txt")).unwrap(), "pre-existing");
        assert!(!new.join("a.txt").exists());
        assert!(!new.join(MARKER).exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn two_publishers_racing_to_one_destination_produce_exactly_one_winner() {
        for round in 0..8 {
            let base = scratch(&format!("race{round}"));
            let new = base.join("nimbo");
            let mut stagings = Vec::new();
            for name in [".staging-a", ".staging-b"] {
                let staging = base.join(name);
                write(&staging.join("app.ron"), VALID_RON);
                write_marker(&staging, &base.join("tubefast"), &new).unwrap();
                stagings.push(staging);
            }
            let (left, right) = (&stagings[0], &stagings[1]);
            let outcomes = std::thread::scope(|scope| {
                let first = scope.spawn(|| publish(left, &new));
                let second = scope.spawn(|| publish(right, &new));
                [first.join().unwrap(), second.join().unwrap()]
            });
            let mut migrated = 0;
            for outcome in outcomes {
                match outcome.unwrap() {
                    Outcome::Migrated => migrated += 1,
                    Outcome::AlreadyThere | Outcome::SuspectDestination => {}
                    other => panic!("unexpected race outcome: {other:?}"),
                }
            }
            assert_eq!(migrated, 1, "round {round}");
            assert!(valid_destination(&new), "round {round}");
            assert!(!new.join(CLAIM).exists(), "round {round}");
            assert!(!stagings[0].exists());
            assert!(!stagings[1].exists());
            let _ = fs::remove_dir_all(&base);
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn only_kernel_and_filesystem_limits_count_as_no_replace_unavailable() {
        assert!(no_replace_unavailable(&io::Error::from_raw_os_error(38)));
        assert!(no_replace_unavailable(&io::Error::from_raw_os_error(22)));
        assert!(no_replace_unavailable(&io::Error::from_raw_os_error(95)));
        assert!(!no_replace_unavailable(&io::Error::from_raw_os_error(17)));
        assert!(!no_replace_unavailable(&io::Error::from_raw_os_error(39)));
    }

    #[cfg(unix)]
    #[test]
    fn claim_publication_preserves_the_staging_root_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let base = scratch("claimperms");
        let new = base.join("nimbo");
        fs::create_dir_all(&new).unwrap();
        let staging = prepared_staging(&base);
        fs::set_permissions(&staging, fs::Permissions::from_mode(0o700)).unwrap();

        assert_eq!(publish_by_claim(&staging, &new).unwrap(), Outcome::Migrated);
        assert_eq!(fs::metadata(&new).unwrap().permissions().mode() & 0o777, 0o700);
        assert!(!new.join(CLAIM).exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[cfg(unix)]
    #[test]
    fn unix_permissions_are_preserved_and_symlinks_are_skipped_and_reported() {
        use std::os::unix::fs::PermissionsExt;

        let base = scratch("perms");
        let old = base.join("tubefast");
        let new = base.join("nimbo");
        write(&old.join("app.ron"), VALID_RON);
        write(&old.join("session.bin"), "secret-session");
        fs::set_permissions(old.join("session.bin"), fs::Permissions::from_mode(0o600)).unwrap();
        fs::set_permissions(&old, fs::Permissions::from_mode(0o700)).unwrap();
        std::os::unix::fs::symlink(old.join("session.bin"), old.join("link.bin")).unwrap();

        let report = migrate(&old, &new).unwrap();
        assert_eq!(report.outcome, Outcome::Migrated);
        assert_eq!(fs::metadata(new.join("session.bin")).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(fs::metadata(&new).unwrap().permissions().mode() & 0o777, 0o700);
        assert!(!new.join("link.bin").exists());
        assert!(report.skipped.contains(&old.join("link.bin")));
        let _ = fs::remove_dir_all(&base);
    }
}
