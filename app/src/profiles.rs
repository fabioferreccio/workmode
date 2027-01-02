//! Os perfis que a pessoa pode escolher, iguais no cabeçalho de "Detalhes" e na aba "Perfis".

use crate::settings;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use workmode_core::Profile;

/// Um perfil conhecido, ou o motivo de não abrir.
pub struct Known {
    pub path: PathBuf,
    pub current: bool,
    pub profile: Result<Profile, String>,
}

impl Known {
    pub fn name(&self) -> String {
        name(&self.path)
    }
}

pub fn name(path: &Path) -> String {
    path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

/// O atual, os usados antes e os da pasta em que o assistente grava. Entre os que têm problema, só o atual aparece.
pub fn known(settings: &Path, folder: Option<&Path>) -> Vec<Known> {
    let saved = settings::read(settings);
    let files = folder.and_then(|folder| fs::read_dir(folder).ok()).into_iter().flatten().flatten();
    let created = files.map(|file| file.path()).filter(|path| path.extension().is_some_and(|name| name == "json"));
    let mut all: Vec<Known> = vec![];
    for path in saved.profile.iter().chain(&saved.recent).cloned().chain(created) {
        let current = saved.profile.as_ref() == Some(&path);
        if all.iter().any(|known| known.path == path) {
            continue;
        }
        let profile = workmode_platform::load_profile(&path);
        // Na pasta pode haver outro JSON
        if profile.is_ok() || current {
            all.push(Known { path, current, profile });
        }
    }
    // A ordem não pode mudar só porque a pessoa escolheu outro
    all.sort_by_cached_key(|known| (known.name(), known.path.clone()));
    all
}

/// O que identifica o perfil em uma linha.
pub fn summary(profile: &Profile) -> String {
    let count = profile.lifecycle.compose_files.len();
    let files = match count {
        0 => "sem contêineres próprios".into(),
        1 => "1 arquivo do Compose".into(),
        _ => format!("{count} arquivos do Compose"),
    };
    match &profile.wsl {
        Some(wsl) => format!("{} · até {} · {files}", wsl.distro, wsl.memory.replace("GB", " GB")),
        None => files,
    }
}

/// O que a pessoa precisa saber antes de trocar. Trocar só muda qual perfil o Workmode usa: nada é ligado, parado nem reinstalado.
pub fn change(from: Option<&Profile>, to: &Profile) -> String {
    let (Some(old), Some(new)) = (from.and_then(|from| from.wsl.as_ref()), &to.wsl) else { return SAME.into() };
    if old.distro != new.distro {
        return format!(
            "Ele usa outra distro, {}. A distro {} continua ligada até você a desligar com o perfil dela.",
            new.distro, old.distro
        );
    }
    if old.memory != new.memory {
        return format!(
            "O limite de memória dele é {}, e não {}. O novo limite só vale depois de preparar este computador de novo e reiniciar o \
             ambiente.",
            new.memory.replace("GB", " GB"),
            old.memory.replace("GB", " GB")
        );
    }
    SAME.into()
}

const SAME: &str = "O que está aberto continua como está.";

/// Passa a usar este perfil. Confere antes: o arquivo pode ter mudado desde que foi mostrado.
pub fn choose(settings: &Path, path: &Path) -> Result<Value, String> {
    let before = settings::load(settings).and_then(|path| workmode_platform::load_profile(&path).ok());
    let profile = workmode_platform::load_profile(path)?;
    settings::save(settings, path)?;
    let text = format!("Perfil em uso: {}. {}", name(path), change(before.as_ref(), &profile));
    Ok(json!({ "tone": "ok", "text": text }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_troca_diz_o_que_muda_de_recursos() {
        let text = include_str!("../../config/primary.example.json");
        let (now, mut other) = (Profile::parse(text).unwrap(), Profile::parse(text).unwrap());
        assert!(change(Some(&now), &other).contains("continua como está"));
        other.wsl.as_mut().unwrap().memory = "8GB".into();
        let text = change(Some(&now), &other);
        assert!(text.contains("é 8 GB, e não 12 GB") && text.contains("reiniciar o ambiente"), "{text}");
        other.wsl.as_mut().unwrap().distro = "Outra".into();
        assert!(change(Some(&now), &other).contains("outra distro, Outra"));
        assert!(summary(&now).contains("12 GB"), "{}", summary(&now));
    }
}
