//! Explicit desktop saves use a same-directory replacement with stale-file detection.
use super::{Config, ConfigError, MAX_BYTES};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

pub struct ConfigFile {
    path: PathBuf,
    original: Option<Vec<u8>>,
}

fn read(path: &Path) -> Result<Option<Vec<u8>>, ConfigError> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.is_file() => {}
        Ok(_) => return Err(ConfigError::Io(io::ErrorKind::InvalidInput)),
        Err(e) => return Err(e.into()),
    }
    let mut data = Vec::new();
    fs::File::open(path)?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut data)?;
    if data.len() > MAX_BYTES {
        return Err(ConfigError::TooLarge);
    }
    Ok(Some(data))
}

impl ConfigFile {
    pub fn open(path: PathBuf, allow_new: bool) -> Result<(Self, Config), ConfigError> {
        let original = read(&path)?;
        let mut cfg = match &original {
            Some(data) => {
                Config::from_toml(std::str::from_utf8(data).map_err(|_| ConfigError::InvalidToml)?)?
            }
            None if allow_new => Config::default(),
            None => return Err(ConfigError::Io(io::ErrorKind::NotFound)),
        };
        cfg.base = path.parent().unwrap_or(Path::new(".")).to_owned();
        Ok((Self { path, original }, cfg))
    }

    pub fn save(&mut self, cfg: &Config) -> Result<(), ConfigError> {
        let bytes = cfg.to_toml()?.into_bytes();
        let dir = self
            .path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(dir)?;
        // Serialize cooperating writers, then compare exact bytes, including comments.
        let mut lock = self.path.as_os_str().to_owned();
        lock.push(".lock");
        let guard = fs::File::create_new(&lock)?;
        let result = (|| -> Result<(), ConfigError> {
            if read(&self.path)? != self.original {
                return Err(ConfigError::Io(io::ErrorKind::AlreadyExists));
            }
            let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
            tmp.write_all(&bytes)?;
            tmp.as_file().sync_all()?;
            if self.original.is_some() {
                if self.path.metadata()?.permissions().readonly() {
                    return Err(ConfigError::Io(io::ErrorKind::PermissionDenied));
                }
                tmp.persist(&self.path).map_err(|e| e.error)?;
            } else {
                tmp.persist_noclobber(&self.path).map_err(|e| e.error)?;
            }
            self.original = Some(bytes);
            Ok(())
        })();
        drop(guard);
        let _ = fs::remove_file(lock);
        result
    }
}

#[test]
fn stale_draft_cannot_replace_an_external_edit() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.toml");
    let (mut file, cfg) = ConfigFile::open(path.clone(), true).unwrap();
    file.save(&cfg).unwrap();
    file.save(&cfg).unwrap();
    fs::write(&path, "# another writer").unwrap();
    assert!(file.save(&cfg).is_err());
    assert_eq!(fs::read_to_string(path).unwrap(), "# another writer");
}

#[test]
fn gui_drafts_keep_old_fields_and_validate_instance_references() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let (mut store, original) = ConfigFile::open(path.clone(), true).unwrap();
    let mut ui = original.workbench().clone();
    ui.language = "zh".into();
    ui.light_ui = true;
    ui.commands.push(crate::QuickCommand {
        group: "tools".into(),
        label: "check".into(),
        text: "echo ok".into(),
        icon: String::new(),
    });
    let mut profile = crate::SessionProfile::local();
    profile.id = Some("saved-1".into());
    let mut another = profile.clone();
    another.name = "copy".into();
    assert!(
        original
            .revised(ui.clone(), vec![profile.clone(), another], false)
            .is_err()
    );
    let draft = original.revised(ui, vec![profile], false).unwrap();
    store.save(&draft).unwrap();
    let loaded = Config::load(path).unwrap();
    assert!(loaded.workbench().light_ui);
    assert_eq!(loaded.workbench().commands.len(), 1);
    assert_eq!(loaded.sessions()[0].reference(), "id/saved-1");
    assert_eq!(loaded.theme_name(), original.theme_name());
}
