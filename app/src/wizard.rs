//! "Preparar este computador…": as telas, em ordem. Roda em um processo só dela, que acaba com a janela. O que instalar, em que ordem e
//! quando parar é decisão do `core`.

use crate::settings;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use workmode_core::draft::{self, Answers, Computer, System};
use workmode_core::setup::{self, End, Host, Report, Talk};
use workmode_core::{Command, Consent, Finish, Mode, Platform, Prepared, Profile, text};

/// Argumento que abre esta janela em vez da bandeja.
pub const PREPARE: &str = "--preparar";
/// O mesmo, já com o perfil escolhido. É o que o Windows usa depois de reiniciar.
pub const RESUME: &str = "--continuar";

/// A janela.
pub trait Page {
    fn show(&self, screen: &Value);
    fn pick_profile(&self) -> Option<PathBuf>;
    fn close(&self);
}

/// O computador.
pub trait Ground {
    fn computer(&self) -> Result<Computer, String>;
    fn default_profile(&self) -> Result<PathBuf, String>;
    fn host(&self, path: &Path, profile: &Profile) -> Result<Box<dyn Host>, String>;
    fn platform(&self, profile: &Profile) -> Result<Box<dyn Platform>, String>;
    fn cancel_resume(&self) -> Result<(), String>;
}

pub struct Real;

impl Ground for Real {
    fn computer(&self) -> Result<Computer, String> {
        workmode_platform::computer()
    }
    fn default_profile(&self) -> Result<PathBuf, String> {
        workmode_platform::default_profile()
    }
    fn host(&self, path: &Path, profile: &Profile) -> Result<Box<dyn Host>, String> {
        workmode_platform::setup(path, profile, workmode_platform::Door::Window(RESUME))
    }
    fn platform(&self, profile: &Profile) -> Result<Box<dyn Platform>, String> {
        workmode_platform::open(profile)
    }
    fn cancel_resume(&self) -> Result<(), String> {
        workmode_platform::cancel_resume()
    }
}

/// O que a pessoa fez na página: `{"kind": "...", ...}`.
pub type Messages = Receiver<Value>;

pub struct Wizard<P, G> {
    page: P,
    ground: G,
    /// Onde a bandeja lembra o perfil.
    settings: PathBuf,
    messages: Messages,
    /// A janela foi fechada. Vale mesmo com uma etapa em andamento, que só termina o que já começou.
    closed: Arc<AtomicBool>,
}

/// A pessoa fechou a janela.
struct Closed;

impl<P: Page, G: Ground> Wizard<P, G> {
    pub fn new(page: P, ground: G, settings: PathBuf, messages: Messages, closed: Arc<AtomicBool>) -> Self {
        Self { page, ground, settings, messages, closed }
    }

    /// `resume`: continua com o perfil já escolhido, depois de reiniciar.
    pub fn run(mut self, resume: bool) {
        _ = self.screens(resume);
        self.page.close();
    }

    fn screens(&mut self, resume: bool) -> Result<(), Closed> {
        // A página avisa quando pode receber a primeira tela
        self.wait(&["ready"])?;
        // O que ficou agendado era da tentativa anterior: quem fecha agora desiste dela
        let mut problem = self.ground.cancel_resume().err();
        let mut path = self.saved().filter(|_| resume && problem.is_none());
        loop {
            let chosen = match path.take() {
                Some(path) => path,
                None => self.choose(problem.take())?,
            };
            loop {
                let (screen, scheduled) = self.prepare(&chosen);
                if self.closed.load(Ordering::Relaxed) {
                    return Err(Closed);
                }
                self.page.show(&screen);
                let answer = self.wait(&["retry", "back", "forget"])?;
                match answer["kind"].as_str() {
                    Some("retry") => {}
                    Some("forget") if scheduled => {
                        let text = match self.ground.cancel_resume() {
                            Ok(()) => "Nada ficou agendado. Abra esta janela de novo quando quiser continuar.".into(),
                            Err(error) => error,
                        };
                        self.page.show(&end("Continuação cancelada", "ok", &[text], &[], &[]));
                        self.wait(&[])?;
                    }
                    _ => break,
                }
            }
        }
    }

    fn saved(&self) -> Option<PathBuf> {
        settings::load(&self.settings).filter(|path| path.is_file())
    }

    /// Espera uma destas respostas. Outras são de uma tela que já passou.
    fn wait(&self, kinds: &[&str]) -> Result<Value, Closed> {
        loop {
            let message = self.messages.recv().map_err(|_| Closed)?;
            let kind = message["kind"].as_str().unwrap_or_default();
            if kind == "close" || self.closed.load(Ordering::Relaxed) {
                return Err(Closed);
            }
            if kinds.contains(&kind) {
                return Ok(message);
            }
        }
    }

    /// Usar um perfil que existe ou criar um. Só devolve um perfil que abre.
    fn choose(&self, mut problem: Option<String>) -> Result<PathBuf, Closed> {
        let standard = self.ground.default_profile().ok().filter(|path| path.is_file());
        let existing = self.saved().or(standard);
        loop {
            self.page.show(&json!({
                "kind": "welcome",
                "existing": existing.as_ref().map(|path| path.display().to_string()),
                "windows": cfg!(windows),
                "error": problem.take(),
            }));
            let answer = self.wait(&["use", "pick", "new"])?;
            let path = match answer["kind"].as_str() {
                Some("use") => existing.clone(),
                Some("pick") => self.page.pick_profile(),
                _ => self.create()?,
            };
            let Some(path) = path else { continue };
            let checked = workmode_platform::load_profile(&path)
                .and_then(|profile| self.ground.host(&path, &profile))
                .and_then(|_| settings::save(&self.settings, &path));
            match checked {
                Ok(()) => return Ok(path),
                Err(error) => problem = Some(error),
            }
        }
    }

    /// As perguntas. `None` volta à primeira tela.
    fn create(&self) -> Result<Option<PathBuf>, Closed> {
        self.busy("Vendo como é este computador.");
        let computer = match self.ground.computer() {
            Ok(computer) => computer,
            Err(error) => {
                self.page.show(&end("Não deu para começar", "error", &[error], &[], &["back"]));
                self.wait(&["back"])?;
                return Ok(None);
            }
        };
        let (mut mode, mut answers, mut errors) = (Mode::Primary, Answers::new(), vec![]);
        loop {
            self.page.show(&json!({
                "kind": "form",
                "windows": computer.system == System::Windows,
                "secondary": mode == Mode::Secondary,
                "questions": draft::questions(&computer, mode),
                "answers": answers,
                "errors": errors,
            }));
            let answer = self.wait(&["mode", "save", "back"])?;
            let kind = answer["kind"].as_str().unwrap_or_default();
            if kind == "back" {
                return Ok(None);
            }
            mode = if answer["secondary"] == true { Mode::Secondary } else { Mode::Primary };
            answers = serde_json::from_value(answer["answers"].clone()).unwrap_or_default();
            if kind == "mode" {
                // Os padrões mudam com o tipo da conta; fica só o que a pessoa escreveu e ainda existe
                let keys: Vec<_> = draft::questions(&computer, mode).into_iter().map(|question| question.key).collect();
                answers.retain(|key, _| keys.contains(&key.as_str()));
                errors.clear();
                continue;
            }
            let saved = draft::draft(&computer, mode, &answers).and_then(|text| {
                let path = workmode_platform::free_path(&self.ground.default_profile().map_err(|e| vec![e])?);
                workmode_platform::save_profile(&path, &text).map_err(|e| vec![e])?;
                Ok(path)
            });
            match saved {
                Ok(path) => return Ok(Some(path)),
                Err(list) => errors = list,
            }
        }
    }

    fn busy(&self, text: &str) {
        self.page.show(&json!({ "kind": "busy", "text": text }));
    }

    /// Prepara e liga. Devolve a última tela e se há uma continuação agendada.
    fn prepare(&mut self, path: &Path) -> (Value, bool) {
        let result = workmode_platform::load_profile(path).and_then(|profile| {
            let mut host = self.ground.host(path, &profile)?;
            Ok((setup::prepare(host.as_mut(), self, &profile)?, profile))
        });
        let (finish, profile) = match result {
            Ok(result) => result,
            Err(error) => {
                return (end("Não foi possível continuar", "error", &[error], &[], &["retry", "back"]), false);
            }
        };
        let lines = text::setup_end(&finish);
        match finish {
            End::Cancelled => (end("Você parou a preparação", "warning", &lines, &[], &["back"]), false),
            End::Stuck { why, left } => {
                let last = lines.last().cloned().unwrap_or_default();
                (end("Ainda falta algo", "warning", &[why, last], &left, &["retry", "back"]), false)
            }
            End::Restart { not_scheduled } => {
                let scheduled = not_scheduled.is_none();
                let buttons: &[&str] = if scheduled { &["forget"] } else { &[] };
                (end("Falta reiniciar o Windows", "warning", &lines, &[], buttons), scheduled)
            }
            End::Ready { left } => {
                let screen = match self.turn_on(&profile) {
                    Ok(()) => {
                        let text =
                            "O ambiente está ligado. Daqui em diante, use o ícone do Workmode ao lado do relógio.";
                        end("Tudo pronto", "ok", &[text.into()], &left, &[])
                    }
                    Err(error) => {
                        let text = format!("O computador está preparado, mas o ambiente não ligou: {error}");
                        end("Não foi possível ligar", "error", &[text], &left, &["retry"])
                    }
                };
                (screen, false)
            }
        }
    }

    fn turn_on(&self, profile: &Profile) -> Result<(), String> {
        self.busy("Ligando o ambiente.");
        let mut platform = self.ground.platform(profile)?;
        let prepared = Prepared::new(Command::On, platform.as_ref(), profile)?;
        if prepared.is_nothing() {
            return Ok(());
        }
        let mut progress = |step: workmode_core::Step| self.busy(&format!("Ligando o ambiente: {step}."));
        match prepared.run(platform.as_mut(), Consent::NotAsked, &mut progress)? {
            Finish::Done { .. } => Ok(()),
            Finish::Failed { error, .. } => Err(error),
            Finish::Changed => Err(text::CHANGED.into()),
        }
    }
}

impl<P: Page, G: Ground> Talk for Wizard<P, G> {
    fn step(&mut self, text: &str) {
        self.busy(text);
    }

    fn review(&mut self, report: &Report) -> Option<Vec<String>> {
        self.page.show(&json!({ "kind": "review", "items": setup::shown(&report.items), "manual": report.manual }));
        let answer = self.wait(&["apply", "back"]).ok()?;
        if answer["kind"] == "back" {
            return None;
        }
        // Só nomes que estavam na lista
        let chosen = answer["overwrite"].as_array().into_iter().flatten().filter_map(Value::as_str);
        Some(chosen.filter(|name| report.items.iter().any(|item| item.name == *name)).map(String::from).collect())
    }

    fn cancelled(&self) -> bool {
        self.closed.load(Ordering::Relaxed)
    }
}

fn end(title: &str, tone: &str, lines: &[String], left: &[setup::Item], buttons: &[&str]) -> Value {
    json!({ "kind": "end", "title": title, "tone": tone, "lines": lines, "items": setup::shown(left), "buttons": buttons })
}

#[cfg(test)]
#[path = "wizard_tests.rs"]
mod tests;
