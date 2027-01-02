//! "Configurações": abrir com o sistema, ligar ao iniciar e o perfil. Roda em um processo só dela. A página guarda o que a pessoa mudou e,
//! ao salvar, só essas mudanças são gravadas.

use crate::details::CHANGED;
use crate::pane::{Closed, Page, Pane};
use crate::profiles;
use crate::settings;
use crate::wizard::CREATE;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use workmode_core::Server;
use workmode_core::automation::routine::Automation;

/// Argumento que abre esta janela em vez da bandeja.
pub const SETTINGS: &str = "--configuracoes";
/// Abre direto na aba da automação.
pub const AUTOMATION: &str = "--automacao";

/// O que só o sistema sabe fazer.
pub trait System {
    fn opens_at_login(&self) -> bool;
    /// Vale só para a conta atual.
    fn open_at_login(&self, on: bool) -> Result<(), String>;
    /// Pasta em que o assistente grava os perfis.
    fn profiles(&self) -> Option<PathBuf>;
    /// O servidor do Ollama. `None` se ele não existe neste computador ou se ainda não há perfil.
    fn ollama(&self) -> Result<Option<Server>, String>;
    /// Diz quem cuida dele. Muda o início automático.
    fn control_ollama(&self, managed: bool) -> Result<(), String>;
    /// Abre outra janela do Workmode, ou avisa a bandeja, pelo argumento.
    fn start(&self, argument: &str);
}

pub struct Preferences<P, S> {
    pane: Pane<P>,
    system: S,
    file: PathBuf,
    /// A aba em que a janela abre.
    tab: &'static str,
}

impl<P: Page, S: System> Preferences<P, S> {
    pub fn new(pane: Pane<P>, system: S, file: PathBuf, tab: &'static str) -> Self {
        Self { pane, system, file, tab }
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
        // Perguntar leva cerca de um segundo: só ao abrir e depois de mudar
        let mut ollama = self.ollama();
        loop {
            let mut screen = self.screen(&draft);
            screen["ollama"] = ollama.clone();
            screen["result"] = result.take();
            // Ao voltar para a janela sem novidade, redesenhar só tiraria o foco do lugar
            if screen != shown {
                self.pane.show(&screen);
                shown = screen;
            }
            let answer = self.pane.wait(&["focus", "pick", "new", "activate", "ollama", "save"])?;
            if answer["draft"].is_object() {
                draft = answer["draft"].clone();
            }
            match answer["kind"].as_str() {
                Some("pick") => {
                    if let Some(path) = self.pane.pick_profile() {
                        result = self.activate(&path);
                    }
                    shown = Value::Null;
                }
                Some("activate") => {
                    result = self.activate(Path::new(answer["path"].as_str().unwrap_or_default()));
                    shown = Value::Null;
                }
                // O início automático voltou, e a pessoa pediu para tirá-lo de novo
                Some("ollama") => {
                    result = match self.control_ollama(true) {
                        Ok(()) => json!({ "tone": "ok", "text": "O Ollama não inicia mais com o sistema." }),
                        Err(error) => json!({ "tone": "error", "text": error }),
                    };
                    ollama = self.ollama();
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
                    ollama = self.ollama();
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
        let profiles = profiles::known(&self.file, self.system.profiles().as_deref());
        let profiles: Vec<_> = profiles
            .iter()
            .map(|known| {
                json!({
                    "path": known.path.to_string_lossy(),
                    "name": known.name(),
                    "current": known.current,
                    "summary": known.profile.as_ref().ok().map(profiles::summary),
                    "error": known.profile.as_ref().err(),
                })
            })
            .collect();
        json!({
            "kind": "settings",
            "tab": self.tab,
            "windows": cfg!(windows),
            "saved": {
                "startup": self.system.opens_at_login(),
                "turnOn": saved.turn_on,
                "automation": saved.automation,
            },
            "draft": draft,
            "profiles": profiles,
        })
    }

    /// `choice`: "workmode" ou "system". Vazio quando o Ollama não inicia sozinho e ninguém cuida dele.
    fn ollama(&self) -> Value {
        match self.system.ollama() {
            Ok(None) => Value::Null,
            Ok(Some(server)) => json!({
                "choice": match (server.managed, server.at_login) {
                    (true, _) => "workmode",
                    (false, true) => "system",
                    (false, false) => "",
                },
                "cameBack": server.came_back(),
                "systemWide": server.system_wide,
                "refusal": server.refusal,
            }),
            Err(error) => json!({ "choice": "", "refusal": error }),
        }
    }

    /// A preferência só é gravada se o sistema aceitou.
    fn control_ollama(&self, managed: bool) -> Result<(), String> {
        self.system.control_ollama(managed)?;
        settings::save_ollama(&self.file, managed)
    }

    /// Vale na hora, sem esperar o "Salvar": é um clique só.
    fn activate(&self, path: &Path) -> Value {
        let result = profiles::choose(&self.file, path);
        if result.is_ok() {
            self.system.start(CHANGED);
        }
        result.unwrap_or_else(|error| json!({ "tone": "error", "text": error }))
    }

    fn save(&self, draft: &Value) -> Result<(), String> {
        if draft["automation"].is_object() {
            let automation: Automation = serde_json::from_value(draft["automation"].clone())
                .map_err(|_| "as regras da automação vieram em um formato que não dá para usar")?;
            settings::save_automation(&self.file, &automation)?;
        }
        if let Some(on) = draft["turnOn"].as_bool() {
            settings::save_turn_on(&self.file, on)?;
        }
        if let Some(choice) = draft["ollama"].as_str() {
            self.control_ollama(choice == "workmode")?;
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
