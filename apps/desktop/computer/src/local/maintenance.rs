//! Maintenance is scoped to the desktop's own folder. Never stop a process by port, name or PID.
use super::{Local, gone};
use rusqlite::{Connection, ErrorCode};
use serde::Deserialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

pub const BACKUP_FOLDER: &str = "Open Workspace Backup";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Maintenance {
    Stop,
    Backup(PathBuf),
    Remove { data: bool },
}

#[derive(Deserialize)]
struct Host {
    stop: String,
}

impl Local {
    pub fn has_host(&self) -> bool {
        self.data().join("local-host.json").is_file()
    }

    /// The launcher holds this SQLite transaction for its entire lifetime, including shutdown.
    /// Only a detached host honors a request. An older host or another client keeps its lock.
    fn exclusive(&self) -> io::Result<Option<Connection>> {
        for path in [
            self.root.clone(),
            self.data(),
            self.data().join("team"),
            self.data().join("lock"),
        ] {
            if path.try_exists()? && redirected(&path.symlink_metadata()?) {
                return Err(io::ErrorKind::InvalidInput.into());
            }
        }
        if !self.data().try_exists()? {
            return Ok(None);
        }
        let lock = Connection::open(self.data().join("lock")).map_err(io::Error::other)?;
        lock.busy_timeout(Duration::ZERO)
            .map_err(io::Error::other)?;
        if let Err(error) = lock.execute_batch("BEGIN EXCLUSIVE") {
            if error.sqlite_error_code() != Some(ErrorCode::DatabaseBusy) {
                return Err(io::Error::other(error));
            }
            let request = self.request_stop()?;
            // Detached hosts check every three seconds and have eight seconds to drain.
            lock.busy_timeout(Duration::from_secs(14))
                .map_err(io::Error::other)?;
            let result = lock.execute_batch("BEGIN EXCLUSIVE");
            if let Some(request) = request {
                let _ = fs::remove_file(request);
            }
            result.map_err(|_| io::ErrorKind::ResourceBusy)?;
        }
        // A crash may have left this behind. Only the lock proves the server has stopped.
        gone(fs::remove_file(self.data().join("local-host.json")))?;
        Ok(Some(lock))
    }

    fn request_stop(&self) -> io::Result<Option<PathBuf>> {
        let file = self.data().join("local-host.json");
        let Ok(bytes) = fs::read(file) else {
            return Ok(None);
        };
        let Ok(host) = serde_json::from_slice::<Host>(&bytes) else {
            return Ok(None);
        };
        if host.stop.len() != 36
            || !host
                .stop
                .bytes()
                .all(|b| b.is_ascii_hexdigit() || b == b'-')
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let path = self.data().join(format!("stop-{}", host.stop));
        fs::File::create_new(&path)?;
        Ok(Some(path))
    }

    /// Dropping the desktop's running handle comes first, so that a live client is never evicted.
    pub fn maintain(&self, action: &Maintenance) -> io::Result<()> {
        let lock = self.exclusive()?;
        match action {
            Maintenance::Stop => Ok(()),
            Maintenance::Backup(parent) => self.backup(parent),
            Maintenance::Remove { data } => {
                // A reinstall must never silently reopen a network listener.
                gone(fs::remove_file(self.team_marker()))?;
                gone(fs::remove_dir_all(self.program()))?;
                gone(fs::remove_dir_all(self.root.join("program.new")))?;
                gone(fs::remove_file(self.about()))?;
                gone(fs::remove_file(self.part()))?;
                if *data {
                    // Windows cannot unlink an open SQLite file. The launcher is gone by now.
                    drop(lock);
                    gone(fs::remove_dir_all(self.data()))?;
                }
                // Never remove unrelated files in the parent, even on an explicit purge.
                let _ = fs::remove_dir(&self.root);
                Ok(())
            }
        }
    }

    /// Reject obvious mistakes before asking anyone to disconnect. Check again under the lock.
    pub fn backup_target(&self, parent: &Path) -> io::Result<PathBuf> {
        let package = crate::Installed::here();
        self.backup_outside(
            parent,
            &ows_client::Store::folder(),
            package.as_ref().map(|installed| installed.root.as_path()),
        )
    }

    /// All three directories can disappear in the same uninstall, including a portable app folder.
    pub(super) fn backup_outside(
        &self,
        parent: &Path,
        client: &Path,
        package: Option<&Path>,
    ) -> io::Result<PathBuf> {
        let parent = fs::canonicalize(parent)?;
        let backup = parent.join(BACKUP_FOLDER);
        if !parent.is_dir() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        for root in [self.root.as_path(), client].into_iter().chain(package) {
            if root.try_exists()? && parent.starts_with(fs::canonicalize(root)?) {
                return Err(io::ErrorKind::InvalidInput.into());
            }
        }
        if backup.try_exists()? {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        Ok(backup)
    }

    /// Make a private, offline copy of the workspace and version note. Nothing at the destination is replaced.
    fn backup(&self, parent: &Path) -> io::Result<()> {
        let backup = self.backup_target(parent)?;
        let data = self.data();
        let workspace = match (data.join("team").is_dir(), data.join("workspace").is_dir()) {
            (true, false) => "team",
            (false, true) => "workspace",
            _ => return Err(io::ErrorKind::InvalidData.into()),
        };
        let mut folder = fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut folder, 0o700);
        folder.recursive(false).create(&backup)?;
        let copy = || {
            copy_tree(&data.join(workspace), &backup.join(workspace), true)?;
            let note = data.join("local.json");
            if note.try_exists()? {
                copy_tree(&note, &backup.join("local.json"), false)?;
            }
            Ok(())
        };
        let result = copy();
        if result.is_err() {
            let _ = fs::remove_dir_all(&backup);
        }
        result
    }
}

fn redirected(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Junctions can also point outside the desktop-owned folder.
        const REPARSE_POINT: u32 = 0x400;
        meta.file_attributes() & REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    meta.is_symlink()
}

fn copy_tree(from: &Path, to: &Path, root: bool) -> io::Result<()> {
    let meta = from.symlink_metadata()?;
    if redirected(&meta) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if meta.is_file() {
        fs::copy(from, to)?;
    } else if meta.is_dir() {
        fs::create_dir(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            if root
                && (entry.file_name() == "team-access.json"
                    || entry.file_name() == "team-access.json.new")
            {
                continue;
            }
            copy_tree(&entry.path(), &to.join(entry.file_name()), false)?;
        }
    } else {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}
