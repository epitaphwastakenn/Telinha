#[cfg(not(windows))]
use crate::data_dir;
use crate::server;
use anyhow::Result;

/// The session's secret, in the Windows Credential Manager.
#[cfg(windows)]
mod store {
    use keyring::Entry;

    fn test_file() -> Option<std::path::PathBuf> {
        std::env::var_os("TELINHA_TEST_SESSION").map(Into::into)
    }

    pub fn load() -> Option<String> {
        if let Some(file) = test_file() {
            return std::fs::read_to_string(file).ok().map(|token| token.trim().to_string()).filter(|token| !token.is_empty());
        }
        let account = super::session_account();
        let saved = Entry::new("SealScreen", &account).ok().and_then(|entry| entry.get_password().ok());
        if saved.is_some() || account == "session" || !super::inherits_session() {
            return saved;
        }
        let old = Entry::new("SealScreen", "session").ok()?;
        let token = old.get_password().ok()?;
        save(&token).ok()?;
        let _ = old.delete_credential();
        Some(token)
    }

    pub fn save(token: &str) -> anyhow::Result<()> {
        if let Some(file) = test_file() {
            return Ok(std::fs::write(file, token)?);
        }
        Ok(Entry::new("SealScreen", &super::session_account())?.set_password(token)?)
    }

    pub fn delete() {
        if let Some(file) = test_file() {
            let _ = std::fs::remove_file(file);
            return;
        }
        if let Ok(entry) = Entry::new("SealScreen", &super::session_account()) {
            let _ = entry.delete_credential();
        }
    }

    fn named_file(account: &str) -> Option<std::path::PathBuf> {
        test_file().map(|file| file.with_extension(account.replace([':', '@', '.'], "-")))
    }

    pub fn load_named(account: &str) -> Option<String> {
        if let Some(file) = named_file(account) {
            return std::fs::read_to_string(file).ok().filter(|value| !value.is_empty());
        }
        Entry::new("SealScreen", account).ok().and_then(|entry| entry.get_password().ok())
    }

    pub fn save_named(account: &str, value: &str) -> anyhow::Result<()> {
        if let Some(file) = named_file(account) {
            return Ok(std::fs::write(file, value)?);
        }
        Ok(Entry::new("SealScreen", account)?.set_password(value)?)
    }
}

/// The session's secret, in a file only the app can read (Android keeps each app's
/// files private).
#[cfg(not(windows))]
mod store {
    use std::path::PathBuf;

    fn path() -> PathBuf {
        super::data_dir().join(super::session_account().replace([':', '@'], "-"))
    }

    fn read(path: &std::path::Path) -> Option<String> {
        std::fs::read_to_string(path).ok().map(|token| token.trim().to_string()).filter(|token| !token.is_empty())
    }

    pub fn load() -> Option<String> {
        let saved = read(&path());
        if saved.is_some() || super::session_account() == "session" || !super::inherits_session() {
            return saved;
        }
        let old = super::data_dir().join("session");
        let token = read(&old)?;
        save(&token).ok()?;
        let _ = std::fs::remove_file(old);
        Some(token)
    }

    pub fn save(token: &str) -> anyhow::Result<()> {
        let path = path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, token)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }

    pub fn delete() {
        let _ = std::fs::remove_file(path());
    }

    fn named(account: &str) -> PathBuf {
        super::data_dir().join(account.replace([':', '@'], "-"))
    }

    pub fn load_named(account: &str) -> Option<String> {
        read(&named(account))
    }

    pub fn save_named(account: &str, value: &str) -> anyhow::Result<()> {
        let path = named(account);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, value)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }
}

pub(crate) use store::{delete, load, save};
use store::{load_named, save_named};

fn session_account() -> String {
    match server::current() {
        Some(url) => format!("session@{}", server::host(&url)),
        None => "session".into(),
    }
}

pub fn deploy_token(server: &str) -> Option<String> {
    load_named(&format!("deploy@{}", server::host(server)))
}

pub fn save_deploy_token(server: &str, token: &str) -> Result<()> {
    save_named(&format!("deploy@{}", server::host(server)), token.trim())
}

fn inherits_session() -> bool {
    server::current().is_some_and(|url| server::is_built_in(&url))
}

pub fn adopt_built_in() {
    if inherits_session() {
        let _ = load();
    }
}
