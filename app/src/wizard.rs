//! "Preparar este computador…": as telas, em ordem. Roda em um processo só dela, que acaba com a janela. O que instalar, em que ordem e
//! quando parar é decisão do `core`.

use crate::pane::{Closed, Page, Pane};
use crate::screens::{Screen, Tone};
use crate::settings;
use serde_json::Value;
use std::path::{Path, PathBuf};
use workmode_core::preparation::draft::{self, Answers, Computer, System};
use workmode_core::preparation::setup::{self, End, Host, Report, Talk};
use workmode_core::{Command, Consent, Finish, Mode, Platform, Prepared, Profile, text};

/// Argumento que abre esta janela em vez da bandeja.
pub const PREPARE: &str = "--preparar";
/// O mesmo, já com o perfil escolhido. É o que o Windows usa depois de reiniciar.
pub const RESUME: &str = "--continuar";

/// Direto nas perguntas de um perfil novo.
pub const CREATE: &str = "--criar";

/// Por onde começar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    Welcome,
    Create,
    /// Com o perfil já escolhido, depois de reiniciar.
    Resume,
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

pub struct Wizard<P, G> {
    pane: Pane<P>,
    ground: G,
    /// Onde a bandeja lembra o perfil.
    settings: PathBuf,
}

impl<P: Page, G: Ground> Wizard<P, G> {
    pub fn new(pane: Pane<P>, ground: G, settings: PathBuf) -> Self {
        Self { pane, ground, settings }
    }

    pub fn run(mut self, start: Start) {
        _ = self.screens(start);
        self.pane.close();
    }

    fn screens(&mut self, start: Start) -> Result<(), Closed> {
        // A página avisa quando pode receber a primeira tela
        self.pane.wait(&["ready"])?;
        // O que ficou agendado era da tentativa anterior: quem fecha agora desiste dela
        let mut problem = self.ground.cancel_resume().err();
        let mut path = self.saved().filter(|_| start == Start::Resume && problem.is_none());
        let mut create = start == Start::Create;
        loop {
            let chosen = match path.take() {
                Some(path) => path,
                None => self.choose(problem.take(), std::mem::take(&mut create))?,
            };
            loop {
                let (screen, scheduled) = self.prepare(&chosen);
                if self.pane.is_closed() {
                    return Err(Closed);
                }
                self.pane.show(&screen);
                let answer = self.pane.wait(&["retry", "back", "forget"])?;
                match answer["kind"].as_str() {
                    Some("retry") => {}
                    Some("forget") if scheduled => {
                        let text = match self.ground.cancel_resume() {
                            Ok(()) => "Nada ficou agendado. Abra esta janela de novo quando quiser continuar.".into(),
                            Err(error) => error,
                        };
                        self.pane.show(&end("Continuação cancelada", Tone::Ok, &[text], &[], &[]));
                        self.pane.wait(&[])?;
                    }
                    _ => break,
                }
            }
        }
    }

    fn saved(&self) -> Option<PathBuf> {
        settings::load(&self.settings).filter(|path| path.is_file())
    }

    /// Usar um perfil que existe ou criar um. Só devolve um perfil que abre.
    /// `create`: já começa nas perguntas.
    fn choose(&self, mut problem: Option<String>, mut create: bool) -> Result<PathBuf, Closed> {
        let standard = self.ground.default_profile().ok().filter(|path| path.is_file());
        let existing = self.saved().or(standard);
        loop {
            let path = if std::mem::take(&mut create) {
                self.create()?
            } else {
                self.pane.show(&Screen::Welcome {
                    existing: existing.as_ref().map(|path| path.display().to_string()),
                    windows: cfg!(windows),
                    error: problem.take(),
                });
                let answer = self.pane.wait(&["use", "pick", "new"])?;
                match answer["kind"].as_str() {
                    Some("use") => existing.clone(),
                    Some("pick") => self.pane.pick_profile(),
                    _ => self.create()?,
                }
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
        self.pane.busy("Vendo como é este computador.");
        let computer = match self.ground.computer() {
            Ok(computer) => computer,
            Err(error) => {
                self.pane.show(&end("Não deu para começar", Tone::Error, &[error], &[], &["back"]));
                self.pane.wait(&["back"])?;
                return Ok(None);
            }
        };
        let (mut mode, mut answers, mut errors) = (Mode::Primary, Answers::new(), vec![]);
        loop {
            self.pane.show(&Screen::Form {
                windows: computer.system == System::Windows,
                secondary: mode == Mode::Secondary,
                questions: draft::questions(&computer, mode),
                answers: answers.clone(),
                errors: std::mem::take(&mut errors),
            });
            let answer = self.pane.wait(&["mode", "save", "back"])?;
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

    /// Prepara e liga. Devolve a última tela e se há uma continuação agendada.
    fn prepare(&mut self, path: &Path) -> (Screen, bool) {
        let result = workmode_platform::load_profile(path).and_then(|profile| {
            let mut host = self.ground.host(path, &profile)?;
            Ok((setup::prepare(host.as_mut(), self, &profile)?, profile))
        });
        let (finish, profile) = match result {
            Ok(result) => result,
            Err(error) => {
                return (end("Não foi possível continuar", Tone::Error, &[error], &[], &["retry", "back"]), false);
            }
        };
        let lines = text::setup_end(&finish);
        match finish {
            End::Cancelled => (end("Você parou a preparação", Tone::Warning, &lines, &[], &["back"]), false),
            End::Stuck { why, left } => {
                let last = lines.last().cloned().unwrap_or_default();
                (end("Ainda falta algo", Tone::Warning, &[why, last], &left, &["retry", "back"]), false)
            }
            End::Restart { not_scheduled } => {
                let scheduled = not_scheduled.is_none();
                let buttons: &[&'static str] = if scheduled { &["forget"] } else { &[] };
                (end("Falta reiniciar o Windows", Tone::Warning, &lines, &[], buttons), scheduled)
            }
            End::Ready { left } => {
                let screen = match self.turn_on(&profile) {
                    Ok(()) => {
                        let text =
                            "O ambiente está ligado. Daqui em diante, use o ícone do Workmode ao lado do relógio.";
                        end("Tudo pronto", Tone::Ok, &[text.into()], &left, &[])
                    }
                    Err(error) => {
                        let text = format!("O computador está preparado, mas o ambiente não ligou: {error}");
                        end("Não foi possível ligar", Tone::Error, &[text], &left, &["retry"])
                    }
                };
                (screen, false)
            }
        }
    }

    fn turn_on(&self, profile: &Profile) -> Result<(), String> {
        self.pane.busy("Ligando o ambiente.");
        let mut platform = self.ground.platform(profile)?;
        let prepared = Prepared::new(Command::On, platform.as_ref(), profile)?;
        if prepared.is_nothing() {
            return Ok(());
        }
        let mut progress = |step: workmode_core::Step| self.pane.busy(&format!("Ligando o ambiente: {step}."));
        match prepared.run(platform.as_mut(), Consent::NotAsked, &mut progress)? {
            Finish::Done { .. } => Ok(()),
            Finish::Failed { error, .. } => Err(error),
            Finish::Changed => Err(text::CHANGED.into()),
        }
    }
}

impl<P: Page, G: Ground> Talk for Wizard<P, G> {
    fn step(&mut self, text: &str) {
        self.pane.busy(text);
    }

    fn review(&mut self, report: &Report) -> Option<Vec<String>> {
        self.pane.show(&Screen::Review { items: setup::shown(&report.items), manual: report.manual });
        let answer = self.pane.wait(&["apply", "back"]).ok()?;
        if answer["kind"] == "back" {
            return None;
        }
        // Só nomes que estavam na lista
        let chosen = answer["overwrite"].as_array().into_iter().flatten().filter_map(Value::as_str);
        Some(chosen.filter(|name| report.items.iter().any(|item| item.name == *name)).map(String::from).collect())
    }

    fn cancelled(&self) -> bool {
        self.pane.is_closed()
    }
}

fn end(title: &str, tone: Tone, lines: &[String], left: &[setup::Item], buttons: &[&'static str]) -> Screen {
    let (title, lines) = (title.into(), lines.to_vec());
    Screen::End { title, tone, lines, items: setup::shown(left), buttons: buttons.to_vec() }
}

#[cfg(test)]
#[path = "wizard_tests.rs"]
mod tests;
