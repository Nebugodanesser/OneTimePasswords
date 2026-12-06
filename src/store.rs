use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::paths;
use crate::totp;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub name: String,
    pub secret: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct AccountsFile {
    accounts: Vec<Account>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExportFile {
    app: String,
    version: u32,
    accounts: Vec<Account>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Imported {
    Export(ExportFile),
    Container(AccountsFile),
    List(Vec<Account>),
}

pub fn load() -> io::Result<Vec<Account>> {
    let path = paths::accounts_path();
    match fs::read_to_string(&path) {
        Ok(text) => match toml::from_str::<AccountsFile>(&text) {
            Ok(file) => Ok(file
                .accounts
                .into_iter()
                .map(|account| Account {
                    name: account.name.trim().to_string(),
                    secret: totp::normalize_secret(&account.secret),
                })
                .collect()),
            Err(error) => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{}: {error}", path.display()),
            )),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

pub fn save(accounts: &[Account]) -> io::Result<()> {
    paths::ensure_data_dir()?;
    let file = AccountsFile {
        accounts: accounts.to_vec(),
    };
    let text = toml::to_string_pretty(&file)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    paths::write_private(&paths::accounts_path(), text.as_bytes())
}

pub fn export(accounts: &[Account], path: &Path) -> io::Result<()> {
    let file = ExportFile {
        app: "OneTimePasswords".to_string(),
        version: 1,
        accounts: accounts.to_vec(),
    };
    let text = serde_json::to_string_pretty(&file)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    paths::write_private(path, text.as_bytes())
}

pub fn import(path: &Path) -> Result<Vec<Account>, String> {
    let text = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let accounts = parse_import_text(&text)?;
    accounts
        .into_iter()
        .map(validate_imported)
        .collect::<Result<Vec<_>, _>>()
}

fn parse_import_text(text: &str) -> Result<Vec<Account>, String> {
    if let Ok(imported) = serde_json::from_str::<Imported>(text) {
        return Ok(match imported {
            Imported::Export(file) => file.accounts,
            Imported::Container(file) => file.accounts,
            Imported::List(accounts) => accounts,
        });
    }

    if let Ok(file) = toml::from_str::<AccountsFile>(text) {
        return Ok(file.accounts);
    }

    Err("the file is not a OneTimePasswords export or accounts.toml".to_string())
}

fn validate_imported(account: Account) -> Result<Account, String> {
    let name = account.name.trim().to_string();
    if name.is_empty() {
        return Err("an account has no name".to_string());
    }
    let secret = totp::normalize_secret(&account.secret);
    totp::validate_secret(&secret).map_err(|error| format!("{name}: {error}"))?;
    Ok(Account { name, secret })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<Account> {
        vec![
            Account {
                name: "GitHub".to_string(),
                secret: "L6M2Q6LTRO5YVJIR".to_string(),
            },
            Account {
                name: "GitLab".to_string(),
                secret: "GEZDGNBVGY3TQOJQ".to_string(),
            },
        ]
    }

    #[test]
    fn toml_roundtrip_keeps_accounts() {
        let text = toml::to_string_pretty(&AccountsFile { accounts: sample() }).unwrap();
        let parsed: AccountsFile = toml::from_str(&text).unwrap();
        assert_eq!(parsed.accounts, sample());
    }

    #[test]
    fn json_export_is_importable() {
        let dir =
            std::env::temp_dir().join(format!("one-time-passwords-export-{}", std::process::id()));
        let path = dir.join("export.json");
        export(&sample(), &path).unwrap();
        let imported = import(&path).unwrap();
        assert_eq!(imported, sample());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn plain_accounts_toml_is_importable() {
        let text = r#"
[[accounts]]
name = "GitHub"
secret = "l6m2 q6lt-ro5y vjir"
"#;
        let accounts = parse_import_text(text).unwrap();
        assert_eq!(accounts.len(), 1);
        let account = validate_imported(accounts.into_iter().next().unwrap()).unwrap();
        assert_eq!(account.secret, "L6M2Q6LTRO5YVJIR");
    }

    #[test]
    fn plain_json_list_is_importable() {
        let text = r#"[{"name":"GitHub","secret":"L6M2Q6LTRO5YVJIR"}]"#;
        let accounts = parse_import_text(text).unwrap();
        assert_eq!(accounts.len(), 1);
    }

    #[test]
    fn invalid_import_is_rejected() {
        assert!(parse_import_text("not a database").is_err());
        assert!(
            validate_imported(Account {
                name: " ".to_string(),
                secret: "L6M2Q6LTRO5YVJIR".to_string(),
            })
            .is_err()
        );
        assert!(
            validate_imported(Account {
                name: "Broken".to_string(),
                secret: "not base32!".to_string(),
            })
            .is_err()
        );
    }
}
