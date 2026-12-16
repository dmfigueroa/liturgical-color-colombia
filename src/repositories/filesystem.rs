use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::domain::calendar::StoredLiturgicalCalendar;
use crate::providers::BoxFuture;

use super::{CalendarCacheRepository, RepositoryError};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
pub struct FilesystemCalendarCacheRepository {
    file_path: PathBuf,
}

impl FilesystemCalendarCacheRepository {
    #[must_use]
    pub fn new(data_dir: impl AsRef<Path>) -> Self {
        Self {
            file_path: data_dir.as_ref().join("calendar.json"),
        }
    }

    #[must_use]
    pub fn file_path(&self) -> &Path {
        &self.file_path
    }
}

fn load_blocking(path: &Path) -> Result<Option<StoredLiturgicalCalendar>, RepositoryError> {
    let raw = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(RepositoryError::Io(err)),
    };
    let calendar = serde_json::from_str(&raw)?;
    Ok(Some(calendar))
}

fn open_temp_file(path: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);

    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }

    options.open(path)
}

fn save_blocking(path: &Path, calendar: &StoredLiturgicalCalendar) -> Result<(), RepositoryError> {
    let mut payload = serde_json::to_vec_pretty(calendar)?;
    payload.push(b'\n');

    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;

    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("calendar.json");
    let temp_path = parent.join(format!(
        "{file_name}.{}.{millis}.{seq}.tmp",
        std::process::id()
    ));

    let write_result = (|| -> std::io::Result<()> {
        let mut file = open_temp_file(&temp_path)?;
        file.write_all(&payload)?;
        file.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_result {
        let _ = fs::remove_file(&temp_path);
        return Err(RepositoryError::Io(err));
    }

    if let Err(err) = fs::rename(&temp_path, path) {
        let _ = fs::remove_file(&temp_path);
        return Err(RepositoryError::Io(err));
    }

    let dir = File::open(parent)?;
    dir.sync_all()?;

    Ok(())
}

impl CalendarCacheRepository for FilesystemCalendarCacheRepository {
    fn load(&self) -> BoxFuture<'_, Result<Option<StoredLiturgicalCalendar>, RepositoryError>> {
        let path = self.file_path.clone();
        Box::pin(async move { tokio::task::spawn_blocking(move || load_blocking(&path)).await? })
    }

    fn save(
        &self,
        calendar: StoredLiturgicalCalendar,
    ) -> BoxFuture<'_, Result<(), RepositoryError>> {
        let path = self.file_path.clone();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || save_blocking(&path, &calendar)).await?
        })
    }
}
