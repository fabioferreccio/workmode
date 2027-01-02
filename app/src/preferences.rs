//! "Configurações": abrir com o sistema, ligar ao iniciar e o perfil. Roda em um processo só dela. A página guarda o que a pessoa mudou e,
//! ao salvar, só essas mudanças são gravadas.

use crate::details::CHANGED;
use crate::pane::{Closed, Page, Pane};
use crate::profiles;
use crate::screens::{self, OllamaChoice, Outcome, Saved, Screen, Tone, UpdateAnswer};
use crate::settings;
use crate::wizard::CREATE;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use workmode_core::automation::routine::Automation;
use workmode_core::updates::{self, Update};
use workmode_core::{Releases, Server};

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
    /// As versões publicadas. Só é usada quando a pessoa pede.
    fn releases(&self) -> Box<dyn Releases>;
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
        let mut result = None;
        let mut shown = Value::Null;
        let mut update: Option<Result<Update, String>> = None;
        let mut checked = false;
        // Perguntar leva cerca de um segundo: só ao abrir e depois de mudar
        let mut ollama = self.ollama();
        loop {
            let screen =
                self.screen(&draft, ollama.clone(), update.as_ref(), std::mem::take(&mut checked), result.take());
            // Ao voltar para a janela sem novidade, redesenhar só tiraria o foco do lugar
            let mut now = json!(screen);
            now["checked"] = false.into();
            if now != shown {
                self.pane.show(&screen);
                shown = now;
            }
            let answer = self.pane.wait(&[
                "focus",
                "pick",
                "new",
                "activate",
                "ollama",
                "save",
                "checkUpdate",
                "openRelease",
            ])?;
            if answer["draft"].is_object() {
                draft = answer["draft"].clone();
            }
            match answer["kind"].as_str() {
                Some("pick") => {
                    if let Some(path) = self.pane.pick_profile() {
                        result = Some(self.activate(&path));
                    }
                    shown = Value::Null;
                }
                Some("activate") => {
                    result = Some(self.activate(Path::new(answer["path"].as_str().unwrap_or_default())));
                    shown = Value::Null;
                }
                // O início automático voltou, e a pessoa pediu para tirá-lo de novo
                Some("ollama") => {
                    result = Some(match self.control_ollama(true) {
                        Ok(()) => Outcome::ok("O Ollama não inicia mais com o sistema."),
                        Err(error) => Outcome::error(error),
                    });
                    ollama = self.ollama();
                    shown = Value::Null;
                }
                // Vale o que está marcado na tela, mesmo sem salvar
                Some("checkUpdate") => {
                    self.pane.show(&Screen::Progress { text: "Consultando o GitHub…".into() });
                    let saved = || settings::read(&self.file).prereleases;
                    let prereleases = draft["prereleases"].as_bool().unwrap_or_else(saved);
                    update = Some(updates::check(self.system.releases().as_ref(), prereleases));
                    checked = true;
                    shown = Value::Null;
                }
                // A página não diz qual: vale a que a consulta achou
                Some("openRelease") => {
                    let release = update.as_ref().and_then(|found| found.as_ref().ok()?.available.as_ref());
                    if let Some(Err(error)) = release.map(|found| self.system.releases().open_page(found.version)) {
                        result = Some(Outcome::error(error));
                        shown = Value::Null;
                    }
                }
                Some("new") => self.system.start(CREATE),
                Some("save") => {
                    result = Some(match self.save(&draft) {
                        Ok(()) => {
                            draft = json!({});
                            Outcome::ok("Alterações salvas.")
                        }
                        Err(error) => Outcome::error(error),
                    });
                    ollama = self.ollama();
                    // Mesmo com erro, parte pode ter sido gravada
                    self.system.start(CHANGED);
                    shown = Value::Null;
                }
                _ => {}
            }
        }
    }

    fn screen(
        &self,
        draft: &Value,
        ollama: Option<OllamaChoice>,
        update: Option<&Result<Update, String>>,
        checked: bool,
        result: Option<Outcome>,
    ) -> Screen {
        let saved = settings::read(&self.file);
        Screen::Settings(Box::new(screens::Settings {
            tab: self.tab,
            windows: cfg!(windows),
            saved: Saved {
                startup: self.system.opens_at_login(),
                turn_on: saved.turn_on,
                prereleases: saved.prereleases,
                automation: saved.automation,
            },
            draft: draft.clone(),
            profiles: profiles::known(&self.file, self.system.profiles().as_deref()),
            ollama,
            installed: updates::installed(),
            update: update.map(answer),
            checked,
            result,
        }))
    }

    /// Vazio se o Ollama não existe neste computador.
    fn ollama(&self) -> Option<OllamaChoice> {
        match self.system.ollama() {
            Ok(server) => server.map(|server| OllamaChoice {
                choice: match (server.managed, server.at_login) {
                    (true, _) => "workmode",
                    (false, true) => "system",
                    (false, false) => "",
                },
                came_back: server.came_back(),
                system_wide: server.system_wide,
                refusal: server.refusal,
            }),
            Err(error) => Some(OllamaChoice { refusal: Some(error), ..OllamaChoice::default() }),
        }
    }

    /// A preferência só é gravada se o sistema aceitou.
    fn control_ollama(&self, managed: bool) -> Result<(), String> {
        self.system.control_ollama(managed)?;
        settings::save_ollama(&self.file, managed)
    }

    /// Vale na hora, sem esperar o "Salvar": é um clique só.
    fn activate(&self, path: &Path) -> Outcome {
        let result = profiles::choose(&self.file, path);
        if result.is_ok() {
            self.system.start(CHANGED);
        }
        result.unwrap_or_else(Outcome::error)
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
        if let Some(included) = draft["prereleases"].as_bool() {
            settings::save_prereleases(&self.file, included)?;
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

fn answer(update: &Result<Update, String>) -> UpdateAnswer {
    match update {
        Ok(update) => UpdateAnswer {
            tone: if update.available.is_some() { Tone::Info } else { Tone::Ok },
            text: update.summary(),
            notes: update.available.as_ref().map(|release| release.notes.clone()),
        },
        Err(error) => {
            UpdateAnswer { tone: Tone::Error, text: format!("Não deu para verificar: {error}."), notes: None }
        }
    }
}

#[cfg(test)]
#[path = "preferences_tests.rs"]
mod tests;
