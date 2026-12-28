//! A bandeja só lembra uma coisa: onde está o perfil.

use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

/// `None` no primeiro uso, ou se o arquivo não puder ser lido: nos dois casos, basta escolher o perfil de novo.
pub fn load(file: &Path) -> Option<PathBuf> {
    let value: Value = serde_json::from_str(&fs::read_to_string(file).ok()?).ok()?;
    value["profile"].as_str().map(PathBuf::from)
}

pub fn save(file: &Path, profile: &Path) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("não foi possível lembrar o perfil escolhido: {e}");
    let profile = profile.to_str().ok_or("o caminho do perfil tem caracteres que não podem ser gravados")?;
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(failed)?;
    }
    fs::write(file, json!({ "profile": profile }).to_string()).map_err(failed)
}
