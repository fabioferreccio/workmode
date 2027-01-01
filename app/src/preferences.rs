//! "Configurações": abrir com o sistema, ligar ao iniciar e o perfil. Roda em um processo só dela. A página guarda o que a pessoa mudou e,
//! ao salvar, só essas mudanças são gravadas.

use crate::details::CHANGED;
use crate::pane::{Closed, Page, Pane};
use crate::settings;
use crate::wizard::CREATE;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

/// Argumento que abre esta janela em vez da bandeja.
pub const SETTINGS: &str = "--configuracoes";

/// O que só o sistema sabe fazer.
pub trait System {
    fn opens_at_login(&self) -> bool;
    /// Vale só para a conta atual.
    fn open_at_login(&self, on: bool) -> Result<(), String>;
    /// Pasta em que o assistente grava os perfis.
    fn profiles(&self) -> Option<PathBuf>;
    /// Abre outra janela do Workmode, ou avisa a bandeja, pelo argumento.
    fn start(&self, argument: &str);
}

pub struct Preferences<P, S> {
    pane: Pane<P>,
    system: S,
    file: PathBuf,
}

impl<P: Page, S: System> Preferences<P, S> {
    pub fn new(pane: Pane<P>, system: S, file: PathBuf) -> Self {
        Self { pane, system, file }
    }

    pub fn run(self) {
        _ = self.screens();
        self.pane.close();
    }

    fn screens(&self) -> Result<(), Closed> {
        self.pane.wait(&["ready"])?;
        // O que a pessoa mudou e ainda não salvou: só os campos mudados
        let mut draft = json!({});
        let mut result = Value::Null;
        let mut shown = Value::Null;
        loop {
            let mut screen = self.screen(&draft);
            screen["result"] = result.take();
            // Ao voltar para a janela sem novidade, redesenhar só tiraria o foco do lugar
            if screen != shown {
                self.pane.show(&screen);
                shown = screen;
            }
            let answer = self.pane.wait(&["focus", "pick", "new", "save"])?;
            if answer["draft"].is_object() {
                draft = answer["draft"].clone();
            }
            match answer["kind"].as_str() {
                Some("pick") => {
                    if let Some(path) = self.pane.pick_profile() {
                        match workmode_platform::load_profile(&path) {
                            Ok(_) => draft["profile"] = json!(path.to_string_lossy()),
                            Err(error) => result = json!({ "tone": "error", "text": error }),
                        }
                    }
                    shown = Value::Null;
                }
                Some("new") => self.system.start(CREATE),
                Some("save") => {
                    result = match self.save(&draft) {
                        Ok(()) => {
                            draft = json!({});
                            json!({ "tone": "ok", "text": "Alterações salvas." })
                        }
                        Err(error) => json!({ "tone": "error", "text": error }),
                    };
                    // Mesmo com erro, parte pode ter sido gravada
                    self.system.start(CHANGED);
                    shown = Value::Null;
                }
                _ => {}
            }
        }
    }

    fn screen(&self, draft: &Value) -> Value {
        let saved = settings::read(&self.file);
        let mut paths: Vec<PathBuf> = draft["profile"].as_str().map(PathBuf::from).into_iter().collect();
        paths.extend(saved.profile.iter().chain(&saved.recent).cloned());
        paths.extend(self.created());
        let mut profiles: Vec<Value> = vec![];
        for path in &paths {
            let text = path.to_string_lossy();
            let error = workmode_platform::load_profile(path).err();
            // Na pasta pode haver outro JSON: só entra o que funciona. Entre os usados, só o atual aparece com problema
            let current = saved.profile.as_ref() == Some(path);
            if (error.is_some() && !current) || profiles.iter().any(|item| item["path"] == *text) {
                continue;
            }
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            profiles.push(json!({ "path": text, "name": name, "error": error }));
        }
        // A ordem não pode mudar só porque a pessoa escolheu outro
        profiles
            .sort_by(|a, b| (a["name"].as_str(), a["path"].as_str()).cmp(&(b["name"].as_str(), b["path"].as_str())));
        json!({
            "kind": "settings",
            "windows": cfg!(windows),
            "saved": {
                "startup": self.system.opens_at_login(),
                "turnOn": saved.turn_on,
                "profile": saved.profile.map(|path| path.to_string_lossy().into_owned()),
            },
            "draft": draft,
            "profiles": profiles,
        })
    }

    /// Os que o assistente criou.
    fn created(&self) -> Vec<PathBuf> {
        let files = self.system.profiles().and_then(|folder| fs::read_dir(folder).ok()).into_iter().flatten().flatten();
        files.map(|file| file.path()).filter(|path| path.extension().is_some_and(|name| name == "json")).collect()
    }

    fn save(&self, draft: &Value) -> Result<(), String> {
        if let Some(path) = draft["profile"].as_str().map(Path::new) {
            // Pode ter mudado desde que foi mostrado
            workmode_platform::load_profile(path)?;
            settings::save(&self.file, path)?;
        }
        if let Some(on) = draft["turnOn"].as_bool() {
            settings::save_turn_on(&self.file, on)?;
        }
        let wanted = draft["startup"].as_bool();
        // Ligada, é sempre refeita: a de uma versão anterior não diz que a abertura foi automática, e a pasta pode ter mudado
        if wanted.is_some() || self.system.opens_at_login() {
            let on = wanted.unwrap_or(true);
            self.system
                .open_at_login(on)
                .map_err(|error| format!("Não foi possível mudar a abertura automática: {error}"))?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "preferences_tests.rs"]
mod tests;
