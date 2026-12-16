use std::fs;
use std::io;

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
}
