struct EntryLog {
    path: Option<PathBuf>,
    file: Option<File>,
}

impl EntryLog {
    fn open() -> Self {
        Self::open_at(user_data_root().as_deref())
    }

    fn open_at(root: Option<&Path>) -> Self {
        let path = entry_log_path(root);
        let file = path.as_ref().and_then(|path| {
            let directory = path.parent()?;
            fs::create_dir_all(directory).ok()?;
            OpenOptions::new().create(true).append(true).open(path).ok()
        });
        Self { path, file }
    }

    fn stderr(&self) -> Option<File> {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.path.as_ref()?)
            .ok()
    }

    fn write(&mut self, message: impl AsRef<str>) {
        if let Some(file) = &mut self.file {
            let _ = writeln!(file, "[{:?}] {}", SystemTime::now(), message.as_ref());
        }
    }
}

fn entry_log_path(root: Option<&Path>) -> Option<PathBuf> {
    root.map(|root| root.join("logs/entrypoint.log"))
}

#[cfg(test)]
mod log_tests {
    use super::{EntryLog, entry_log_path};
    use std::path::PathBuf;

    #[test]
    fn missing_vapor_root_does_not_create_an_os_temp_log() {
        assert_eq!(entry_log_path(None), None);

        let log = EntryLog::open_at(None);
        assert!(log.path.is_none());
        assert!(log.file.is_none());
        assert!(log.stderr().is_none());
    }

    #[test]
    fn known_vapor_root_places_entrypoint_log_below_root() {
        let root = PathBuf::from("/selected/Vapor Root");
        assert_eq!(
            entry_log_path(Some(&root)),
            Some(root.join("logs/entrypoint.log"))
        );
    }
}
