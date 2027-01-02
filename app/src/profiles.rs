//! Os perfis que a pessoa pode escolher, iguais no cabeçalho de "Detalhes" e na aba "Perfis".

use crate::screens::Outcome;
use crate::settings;
use serde::Serialize;
use std::path::{Path, PathBuf};
use workmode_core::Profile;

/// Um perfil na aba "Perfis": o que o identifica ou por que não abre.
#[derive(Debug, Clone, Serialize)]
pub struct Known {
    pub path: String,
    pub name: String,
    pub current: bool,
    pub summary: Option<String>,
    pub error: Option<String>,
}

/// Um perfil para o qual dá para trocar, no cabeçalho de "Detalhes".
#[derive(Debug, Clone, Serialize)]
pub struct Choice {
    pub path: String,
    pub name: String,
    pub current: bool,
    /// O que muda com a troca.
    pub change: String,
}

/// Um perfil conhecido, ou o motivo de não abrir.
struct Found {
    path: PathBuf,
    current: bool,
    profile: Result<Profile, String>,
}

pub fn name(path: &Path) -> String {
    path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

/// O atual, os usados antes e os da pasta em que o assistente grava. Entre os que têm problema, só o atual aparece.
fn find(settings: &Path, folder: Option<&Path>) -> Vec<Found> {
    let saved = settings::read(settings);
    let created = folder.map(workmode_platform::json_files).unwrap_or_default();
    let mut all: Vec<Found> = vec![];
    for path in saved.profile.iter().chain(&saved.recent).cloned().chain(created) {
        let current = saved.profile.as_ref() == Some(&path);
        if all.iter().any(|known| known.path == path) {
            continue;
        }
        let profile = workmode_platform::load_profile(&path);
        // Na pasta pode haver outro JSON
        if profile.is_ok() || current {
            all.push(Found { path, current, profile });
        }
    }
    // A ordem não pode mudar só porque a pessoa escolheu outro
    all.sort_by_cached_key(|known| (name(&known.path), known.path.clone()));
    all
}

/// Todos, para a aba "Perfis".
pub fn known(settings: &Path, folder: Option<&Path>) -> Vec<Known> {
    let known = |found: Found| Known {
        path: found.path.to_string_lossy().into(),
        name: name(&found.path),
        current: found.current,
        summary: found.profile.as_ref().ok().map(summary),
        error: found.profile.err(),
    };
    find(settings, folder).into_iter().map(known).collect()
}

/// Os que abrem, com o que muda ao sair do atual.
pub fn choices(settings: &Path, folder: Option<&Path>, now: &Profile) -> Vec<Choice> {
    let choice = |found: Found| {
        let change = change(Some(now), found.profile.as_ref().ok()?);
        Some(Choice {
            path: found.path.to_string_lossy().into(),
            name: name(&found.path),
            current: found.current,
            change,
        })
    };
    find(settings, folder).into_iter().filter_map(choice).collect()
}

/// O que identifica o perfil em uma linha.
fn summary(profile: &Profile) -> String {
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
fn change(from: Option<&Profile>, to: &Profile) -> String {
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
pub fn choose(settings: &Path, path: &Path) -> Result<Outcome, String> {
    let before = settings::load(settings).and_then(|path| workmode_platform::load_profile(&path).ok());
    let profile = workmode_platform::load_profile(path)?;
    settings::save(settings, path)?;
    Ok(Outcome::ok(format!("Perfil em uso: {}. {}", name(path), change(before.as_ref(), &profile))))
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
