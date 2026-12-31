use crate::model::{Store, validate_store};
use crate::settings::BackupInterval;
use chrono::NaiveDateTime;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const APP_QUALIFIER: &str = "";
pub const APP_ORGANIZATION: &str = "";
pub const APP_NAME: &str = "The planner of doom and despair";
pub const DATA_FILE: &str = "data.json";
pub const DATA_VERSION: u32 = 1;
pub const BACKUP_DIR: &str = "backups";
pub const THEME_DIR: &str = "themes";
pub const LOG_DIR: &str = "logs";
pub const LOCK_FILE: &str = "planner.lock";
pub const BACKUP_TIME_FORMAT: &str = "%Y-%m-%d-%H%M%S";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppDirs {
    pub default_data: PathBuf,
    pub local: PathBuf,
}

impl AppDirs {
    pub fn discover() -> Result<Self, String> {
        let project = ProjectDirs::from(APP_QUALIFIER, APP_ORGANIZATION, APP_NAME)
            .ok_or_else(|| "could not determine the app data folder".to_owned())?;
        let default_data = project.data_dir().to_path_buf();
        let local = project.data_local_dir().to_path_buf();
        Ok(Self {
            default_data,
            local,
        })
    }

    pub fn data_folder(&self, configured: Option<&Path>) -> PathBuf {
        configured
            .map(Path::to_path_buf)
            .unwrap_or_else(|| self.default_data.clone())
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.local.join(BACKUP_DIR)
    }

    pub fn themes_dir(&self) -> PathBuf {
        self.local.join(THEME_DIR)
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.local.join(LOG_DIR)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    Missing,
    Unreadable(String),
    NewerVersion(u32),
}

#[derive(Clone, Debug)]
pub struct Loaded {
    pub store: Store,
    pub hash: u64,
}

#[derive(Serialize, Deserialize)]
struct DataFile {
    version: u32,
    tasks: Vec<crate::model::Task>,
}

pub fn fnv1a_hash(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

pub fn encode_store(store: &Store) -> io::Result<Vec<u8>> {
    let file = DataFile {
        version: DATA_VERSION,
        tasks: store.tasks.clone(),
    };
    let mut bytes = serde_json::to_vec_pretty(&file)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    bytes.push(b'\n');
    Ok(bytes)
}

pub fn parse_data_bytes(bytes: &[u8]) -> Result<Store, LoadError> {
    let value: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|error| LoadError::Unreadable(format!("invalid JSON: {error}")))?;
    let version = value
        .get("version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| LoadError::Unreadable("missing version".to_owned()))?;
    if version > u64::from(DATA_VERSION) {
        return Err(LoadError::NewerVersion(version as u32));
    }
    if version != u64::from(DATA_VERSION) {
        return Err(LoadError::Unreadable(format!(
            "unsupported version {version}"
        )));
    }
    let file: DataFile = serde_json::from_value(value)
        .map_err(|error| LoadError::Unreadable(format!("invalid data file: {error}")))?;
    if file.version != DATA_VERSION {
        return Err(LoadError::Unreadable("version mismatch".to_owned()));
    }
    let mut store = Store { tasks: file.tasks };
    validate_store(&store).map_err(LoadError::Unreadable)?;
    store.normalize_positions();
    Ok(store)
}

pub fn load_data(path: &Path) -> Result<Loaded, LoadError> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(LoadError::Missing),
        Err(error) => return Err(LoadError::Unreadable(error.to_string())),
    };
    let hash = fnv1a_hash(&bytes);
    let store = parse_data_bytes(&bytes)?;
    Ok(Loaded { store, hash })
}

/// Atomically write `store` to `path`: temp file in the same folder, fsync,
/// then rename over the target.
pub fn write_data(path: &Path, store: &Store) -> io::Result<u64> {
    let bytes = encode_store(store)?;
    write_bytes_atomic(path, &bytes)?;
    Ok(fnv1a_hash(&bytes))
}

pub fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    if !parent.as_os_str().is_empty() {
        fs::create_dir_all(parent)?;
    }
    let temp_name = format!(
        ".{}.tmp-{}",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(DATA_FILE),
        Uuid::new_v4()
    );
    let temp_path = parent.join(temp_name);
    let result = (|| -> io::Result<()> {
        let mut file = File::create(&temp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp_path, path)?;
        #[cfg(unix)]
        {
            if let Ok(directory) = File::open(parent) {
                let _ = directory.sync_all();
            }
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    result
}

pub fn timestamp_name(now: NaiveDateTime) -> String {
    now.format(BACKUP_TIME_FORMAT).to_string()
}

fn unique_timestamped_path(dir: &Path, prefix: &str, now: NaiveDateTime) -> PathBuf {
    let base = format!("{prefix}-{}", timestamp_name(now));
    let mut candidate = dir.join(format!("{base}.json"));
    let mut counter = 1;
    while candidate.exists() {
        candidate = dir.join(format!("{base}-{counter}.json"));
        counter += 1;
    }
    candidate
}

pub fn parse_backup_time(name: &str) -> Option<NaiveDateTime> {
    if !name.starts_with("data-") || !name.ends_with(".json") {
        return None;
    }
    let middle = &name["data-".len()..name.len() - ".json".len()];
    const STAMP_LEN: usize = 17;
    if middle.len() < STAMP_LEN {
        return None;
    }
    let (stamp, suffix) = middle.split_at(STAMP_LEN);
    if !suffix.is_empty() {
        let digits = suffix.strip_prefix('-')?;
        if digits.is_empty() || !digits.chars().all(|ch| ch.is_ascii_digit()) {
            return None;
        }
    }
    NaiveDateTime::parse_from_str(stamp, BACKUP_TIME_FORMAT).ok()
}

/// List regular data backups (never `unsaved-*` or bad-file copies), oldest
/// first.
pub fn list_backups(backups_dir: &Path) -> io::Result<Vec<(NaiveDateTime, PathBuf)>> {
    let entries = match fs::read_dir(backups_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut backups = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let Some(time) = parse_backup_time(name) else {
            continue;
        };
        let path = entry.path();
        if path.is_file() {
            backups.push((time, path));
        }
    }
    backups.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    Ok(backups)
}

pub fn backup_due(
    backups_dir: &Path,
    interval: BackupInterval,
    now: NaiveDateTime,
) -> io::Result<bool> {
    let backups = list_backups(backups_dir)?;
    let Some((newest, _)) = backups.last() else {
        return Ok(true);
    };
    if let Some(hours) = interval.hours() {
        let elapsed = now.signed_duration_since(*newest);
        Ok(elapsed >= chrono::Duration::hours(hours))
    } else if let Some(days) = interval.days() {
        let calendar_days = now.date().signed_duration_since(newest.date()).num_days();
        Ok(calendar_days >= days)
    } else {
        Ok(true)
    }
}

/// Copy `data.json` to a backup if a backup is due, then prune old backups to
/// `keep`. Never prunes unless a new backup was created.
pub fn create_backup_if_due(
    data_path: &Path,
    backups_dir: &Path,
    interval: BackupInterval,
    keep: u32,
    now: NaiveDateTime,
) -> io::Result<Option<PathBuf>> {
    if !data_path.exists() {
        return Ok(None);
    }
    if !backup_due(backups_dir, interval, now)? {
        return Ok(None);
    }
    fs::create_dir_all(backups_dir)?;
    let backup_path = unique_timestamped_path(backups_dir, "data", now);
    let bytes = fs::read(data_path)?;
    write_bytes_atomic(&backup_path, &bytes)?;
    prune_backups(backups_dir, keep.max(1) as usize)?;
    Ok(Some(backup_path))
}

fn prune_backups(backups_dir: &Path, keep: usize) -> io::Result<()> {
    let backups = list_backups(backups_dir)?;
    if backups.len() <= keep {
        return Ok(());
    }
    let remove_count = backups.len() - keep;
    for (_, path) in backups.into_iter().take(remove_count) {
        match fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

/// Copy an unreadable data file into the local backups folder. These files are
/// never counted or pruned by backup retention.
pub fn copy_bad_file(
    data_path: &Path,
    backups_dir: &Path,
    now: NaiveDateTime,
) -> io::Result<PathBuf> {
    fs::create_dir_all(backups_dir)?;
    let path = unique_timestamped_path(backups_dir, "bad", now);
    let bytes = fs::read(data_path)?;
    write_bytes_atomic(&path, &bytes)?;
    Ok(path)
}

/// Write the current in-memory store as an unsaved recovery backup.
pub fn save_unsaved_copy(
    backups_dir: &Path,
    store: &Store,
    now: NaiveDateTime,
) -> io::Result<PathBuf> {
    fs::create_dir_all(backups_dir)?;
    let path = unique_timestamped_path(backups_dir, "unsaved", now);
    let bytes = encode_store(store)?;
    write_bytes_atomic(&path, &bytes)?;
    Ok(path)
}

/// Acquire the single-instance lock file in the local app folder. The returned
/// file must be kept alive for the lifetime of the app.
pub fn acquire_lock(local_dir: &Path) -> Result<File, String> {
    fs::create_dir_all(local_dir).map_err(|error| error.to_string())?;
    let path = local_dir.join(LOCK_FILE);
    let file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(&path)
        .map_err(|error| format!("could not open lock file: {error}"))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(std::fs::TryLockError::WouldBlock) => {
            Err("another copy of the planner is already running".to_owned())
        }
        Err(std::fs::TryLockError::Error(error)) => {
            Err(format!("could not lock the app folder: {error}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Task;
    use chrono::NaiveDate;

    fn temp_dir(label: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("weekly-planner-test-{label}-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn dt(y: i32, m: u32, day: u32, hour: u32, min: u32, sec: u32) -> NaiveDateTime {
        d(y, m, day).and_hms_opt(hour, min, sec).unwrap()
    }

    #[test]
    fn roundtrips_store_and_repairs_positions() {
        let dir = temp_dir("roundtrip");
        let path = dir.join(DATA_FILE);
        let mut task = Task::new("hello", Some(d(2026, 12, 30)), 5);
        task.note = "line 1\nline 2".to_owned();
        let store = Store { tasks: vec![task] };
        write_data(&path, &store).unwrap();
        let loaded = load_data(&path).unwrap();
        assert_eq!(loaded.store.tasks[0].title, "hello");
        assert_eq!(loaded.store.tasks[0].note, "line 1\nline 2");
        assert_eq!(loaded.store.tasks[0].position, 0);
        assert_eq!(loaded.store.tasks[0].assigned_date, Some(d(2026, 12, 30)));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn distinguishes_missing_corrupt_and_newer() {
        let dir = temp_dir("errors");
        let path = dir.join(DATA_FILE);
        assert_eq!(load_data(&path).unwrap_err(), LoadError::Missing);
        fs::write(&path, b"{ not json").unwrap();
        assert!(matches!(load_data(&path), Err(LoadError::Unreadable(_))));
        fs::write(&path, br#"{"version":2,"tasks":[]}"#).unwrap();
        assert_eq!(load_data(&path).unwrap_err(), LoadError::NewerVersion(2));
        fs::write(
            &path,
            br#"{"version":1,"tasks":[{"id":"11111111-1111-1111-1111-111111111111","title":"x","note":"","completed":false,"assigned_date":null,"position":0},{"id":"11111111-1111-1111-1111-111111111111","title":"y","note":"","completed":false,"assigned_date":null,"position":1}]}"#,
        )
        .unwrap();
        assert!(matches!(load_data(&path), Err(LoadError::Unreadable(_))));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn writes_atomically_without_leaving_temp_files() {
        let dir = temp_dir("atomic");
        let path = dir.join(DATA_FILE);
        let store = Store {
            tasks: vec![Task::new("a", None, 0)],
        };
        write_data(&path, &store).unwrap();
        let names: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec![DATA_FILE.to_owned()]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn backup_due_honors_calendar_days_and_elapsed_hours() {
        let dir = temp_dir("backups");
        let data_path = dir.join(DATA_FILE);
        let backups = dir.join("backups");
        fs::write(&data_path, b"{}").unwrap();
        let t0 = dt(2026, 12, 1, 23, 0, 0);
        assert!(
            create_backup_if_due(&data_path, &backups, BackupInterval::OneDay, 7, t0)
                .unwrap()
                .is_some()
        );
        // Same calendar day is not due even almost 24h later.
        assert!(
            create_backup_if_due(
                &data_path,
                &backups,
                BackupInterval::OneDay,
                7,
                dt(2026, 12, 1, 23, 59, 0)
            )
            .unwrap()
            .is_none()
        );
        // Next calendar day is due.
        assert!(
            create_backup_if_due(
                &data_path,
                &backups,
                BackupInterval::OneDay,
                7,
                dt(2026, 12, 2, 0, 1, 0)
            )
            .unwrap()
            .is_some()
        );
        // Hours use elapsed time.
        let t1 = dt(2026, 12, 2, 0, 1, 0);
        assert!(
            create_backup_if_due(
                &data_path,
                &backups,
                BackupInterval::OneHour,
                7,
                t1 + chrono::Duration::minutes(30)
            )
            .unwrap()
            .is_none()
        );
        assert!(
            create_backup_if_due(
                &data_path,
                &backups,
                BackupInterval::OneHour,
                7,
                t1 + chrono::Duration::hours(1)
            )
            .unwrap()
            .is_some()
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn keeps_only_configured_number_of_backups_and_ignores_other_files() {
        let dir = temp_dir("retention");
        let data_path = dir.join(DATA_FILE);
        let backups = dir.join("backups");
        fs::create_dir_all(&backups).unwrap();
        fs::write(&data_path, b"{}").unwrap();
        let unsaved = backups.join("unsaved-2026-12-01-000000.json");
        let bad = backups.join("bad-2026-12-01-000000.json");
        fs::write(&unsaved, b"{}").unwrap();
        fs::write(&bad, b"{}").unwrap();
        for day in 1..=10 {
            let now = dt(2026, 12, day, 12, 0, 0);
            create_backup_if_due(&data_path, &backups, BackupInterval::OneDay, 7, now).unwrap();
        }
        let names: Vec<String> = list_backups(&backups)
            .unwrap()
            .into_iter()
            .map(|(_, path)| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names.len(), 7);
        assert!(names[0].starts_with("data-2026-12-04"));
        assert!(names[6].starts_with("data-2026-12-10"));
        assert!(unsaved.exists());
        assert!(bad.exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn backup_due_returns_true_when_none_exist_and_none_written_yet() {
        let dir = temp_dir("due");
        assert!(
            backup_due(
                &dir.join("backups"),
                BackupInterval::OneDay,
                dt(2026, 12, 1, 0, 0, 0)
            )
            .unwrap()
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unsaved_and_bad_copies_use_distinct_names() {
        let dir = temp_dir("copies");
        let backups = dir.join("backups");
        let data_path = dir.join(DATA_FILE);
        fs::write(&data_path, b"bad bytes").unwrap();
        let now = dt(2026, 12, 1, 12, 0, 0);
        let bad = copy_bad_file(&data_path, &backups, now).unwrap();
        assert_eq!(fs::read(&bad).unwrap(), b"bad bytes");
        let store = Store {
            tasks: vec![Task::new("a", None, 0)],
        };
        let unsaved = save_unsaved_copy(&backups, &store, now).unwrap();
        assert!(
            unsaved
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("unsaved-")
        );
        assert_eq!(
            parse_data_bytes(&fs::read(&unsaved).unwrap()).unwrap(),
            store
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
