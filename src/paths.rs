use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The application keeps everything it owns in one hidden folder so the whole
/// directory can be copied to another computer.
pub fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

pub fn data_dir() -> PathBuf {
    home_dir().join(".one-time-passwords")
}

pub fn accounts_path() -> PathBuf {
    data_dir().join("accounts.toml")
}

pub fn settings_path() -> PathBuf {
    data_dir().join("settings.toml")
}

pub fn user_locales_dir() -> PathBuf {
    data_dir().join("locales")
}

pub fn ensure_data_dir() -> io::Result<()> {
    let dir = data_dir();
    fs::create_dir_all(&dir)?;
    restrict_directory(&dir)?;
    Ok(())
}

/// Writes a file with owner-only permissions. Used for both the internal
/// account database and user-requested exports, because both contain secrets.
pub fn write_private(path: &Path, contents: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "one-time-passwords".to_string());
    let temporary = path.with_file_name(format!(".{file_name}.tmp"));
    fs::write(&temporary, contents)?;
    restrict_file(&temporary)?;
    fs::rename(&temporary, path)?;
    Ok(())
}

/// A friendly path for the interface, with the home folder shortened to `~`.
pub fn display_path(path: &Path) -> String {
    let home = home_dir();
    match path.strip_prefix(&home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

#[cfg(unix)]
fn restrict_directory(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn restrict_directory(_path: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(unix)]
fn restrict_file(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn restrict_file(_path: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_folder_is_hidden_in_home() {
        assert_eq!(data_dir(), home_dir().join(".one-time-passwords"));
        assert!(accounts_path().starts_with(data_dir()));
        assert!(settings_path().starts_with(data_dir()));
    }

    #[test]
    fn display_path_shortens_home() {
        let home = home_dir();
        assert_eq!(display_path(&home), "~");
        assert_eq!(
            display_path(&home.join(".one-time-passwords")),
            "~/.one-time-passwords"
        );
        assert_eq!(display_path(Path::new("/tmp")), "/tmp");
    }

    #[test]
    fn private_write_replaces_file() {
        let dir =
            std::env::temp_dir().join(format!("one-time-passwords-test-{}", std::process::id()));
        let path = dir.join("accounts.toml");
        write_private(&path, b"first").unwrap();
        write_private(&path, b"second").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"second");
        let _ = fs::remove_dir_all(&dir);
    }
}
