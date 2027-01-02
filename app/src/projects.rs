//! "Projetos": os repositórios Git da pessoa e um clique para abrir o lazygit ou um terminal em cada um. Roda em um processo só dela. Lê ao
//! abrir, a pedido e ao voltar de algo que abriu; nunca sozinha, para não segurar a distro (decisão 0029).

use crate::desk::{Open, read_profile};
use crate::details::CHANGED;
use crate::operation::{self, Asker};
use crate::pane::{Closed, Page, Pane};
use crate::preferences::SETTINGS;
use crate::profiles;
use crate::screens::{self, Area, Count, Outcome, Row, Screen, Tone};
use crate::wizard::PREPARE;
use std::path::PathBuf;
use workmode_core::projects::{self, GitState, Head, Project};
use workmode_core::text::{self, Limit};
use workmode_core::{Command, Distro, Platform, Prepared, Profile, Projects, State, Tool};

/// Argumento que abre esta janela em vez da bandeja.
pub const PROJECTS: &str = "--projetos";

const NO_PROFILE: &str = "Ainda não há um perfil escolhido. Prepare este computador para criar um, ou escolha um que já existe nas \
                          configurações.";

pub struct Window<P> {
    pane: Pane<P>,
    open: Open,
    /// Onde a bandeja lembra o perfil.
    settings: PathBuf,
    /// Abre outra janela do Workmode, ou avisa a bandeja, pelo argumento.
    start: Box<dyn Fn(&str)>,
}

impl<P: Page> Window<P> {
    pub fn new(pane: Pane<P>, open: Open, settings: PathBuf, start: Box<dyn Fn(&str)>) -> Self {
        Self { pane, open, settings, start }
    }

    pub fn run(self) {
        _ = self.screens();
        self.pane.close();
    }

    fn screens(&self) -> Result<(), Closed> {
        self.pane.wait(&["ready"])?;
        let mut result = None;
        // Algo foi aberto desde a última leitura: ao voltar, o estado pode ser outro
        let (mut quiet, mut opened) = (false, false);
        let mut read = Projects::default();
        loop {
            if !quiet {
                self.progress("Lendo os projetos em ~/projetos");
            }
            let mut screen = self.look(&mut read);
            screen.quiet = std::mem::take(&mut quiet);
            screen.result = result.take();
            self.pane.show(&Screen::Projects(Box::new(screen.clone())));
            loop {
                let answer = self.pane.wait(&["focus", "refresh", "open", "on", "settings", "prepare"])?;
                match answer["kind"].as_str() {
                    Some("focus") if opened => (quiet, opened) = (true, false),
                    Some("focus") => continue,
                    Some("open") => {
                        let tool = if answer["tool"] == "lazygit" { Tool::Lazygit } else { Tool::Terminal };
                        match self.launch(&read, answer["path"].as_str().unwrap_or_default(), tool) {
                            Ok(()) => opened = true,
                            Err(error) => {
                                screen.quiet = true;
                                screen.result =
                                    Some(Outcome::error(format!("Não foi possível abrir o {tool}: {error}.")));
                                self.pane.show(&Screen::Projects(Box::new(screen.clone())));
                            }
                        }
                        continue;
                    }
                    Some("on") => {
                        result = self.turn_on().unwrap_or_else(|error| Some(Outcome::error(error)));
                        (self.start)(CHANGED);
                    }
                    Some("settings") => {
                        (self.start)(SETTINGS);
                        // Dali pode voltar com um perfil escolhido
                        opened = true;
                        continue;
                    }
                    Some("prepare") => {
                        (self.start)(PREPARE);
                        return Ok(());
                    }
                    _ => {}
                }
                break;
            }
            if self.pane.is_closed() {
                return Err(Closed);
            }
        }
    }

    fn progress(&self, text: &str) {
        self.pane.show(&Screen::Progress { text: text.into() });
    }

    fn profile(&self) -> Result<(PathBuf, Profile), (String, bool)> {
        read_profile(&self.settings).map_err(|problem| {
            let never = problem == crate::desk::NoProfile::NotChosen;
            (problem.or(NO_PROFILE), never)
        })
    }

    /// Só abre o que estava na última lista. A pasta é conferida de novo ao abrir.
    fn launch(&self, read: &Projects, path: &str, tool: Tool) -> Result<(), String> {
        let project = read.projects.iter().find(|project| project.folder.path() == path);
        let project = project.ok_or("o projeto não está mais na lista")?;
        let (_, profile) = self.profile().map_err(|(error, _)| error)?;
        (self.open)(&profile)?.open(&project.folder, tool)
    }

    fn turn_on(&self) -> Result<Option<Outcome>, String> {
        let (_, profile) = self.profile().map_err(|(error, _)| error)?;
        let mut platform = (self.open)(&profile)?;
        let text = operation::run(Command::On, platform.as_mut(), &profile, Limit::NONE, &mut Person(self))?;
        Ok(text.map(Outcome::ok))
    }

    fn look(&self, read: &mut Projects) -> screens::Projects {
        *read = Projects::default();
        let mut screen = screens::Projects::default();
        let (path, profile) = match self.profile() {
            Ok(found) => found,
            Err((error, never)) => return screens::Projects { problem: Some(error), no_profile: never, ..screen },
        };
        screen.profile = profiles::name(&path);
        let seen = (self.open)(&profile).and_then(|platform| {
            // Só confere e solta: entrar na distro enquanto outro programa a desliga poderia ligá-la de novo
            drop(platform.lock()?);
            self.read(platform.as_ref(), &profile, &mut screen)
        });
        match seen {
            Ok(Some(all)) => {
                fill(&mut screen, &all);
                *read = all;
            }
            Ok(None) => {
                screen.off = true;
                (screen.state, screen.label) = (Some(State::Off), text::state(State::Off).into());
            }
            Err(error) => screen.problem = Some(format!("Não foi possível ler os projetos: {error}.")),
        }
        screen
    }

    /// `None` com a distro desligada: nada entra nela.
    fn read(
        &self,
        platform: &dyn Platform,
        profile: &Profile,
        screen: &mut screens::Projects,
    ) -> Result<Option<Projects>, String> {
        if !matches!(platform.glance()?.distro, Distro::Running | Distro::Native) {
            return Ok(None);
        }
        // Só informa: sem o Docker, por exemplo, a lista continua valendo
        if let Ok(now) = platform.query() {
            let state = now.state(profile);
            (screen.state, screen.label) = (Some(state), text::state(state).into());
        }
        projects::list(platform).map(Some)
    }
}

struct Person<'a, P>(&'a Window<P>);

impl<P: Page> Asker for Person<'_, P> {
    fn progress(&mut self, text: &str) {
        self.0.progress(text);
    }
    /// Ligar não encerra nada, e por isso não pergunta.
    fn confirm(&mut self, _: &Prepared, _: &[String]) -> bool {
        false
    }
}

fn fill(screen: &mut screens::Projects, all: &Projects) {
    let unreadable = all.projects.iter().filter(|project| matches!(project.state, GitState::Unreadable { .. })).count();
    screen.total = all.projects.len();
    screen.changed = all.projects.iter().filter(|project| project.changed()).count();
    screen.conflicts = all.projects.iter().filter(|project| project.in_conflict()).count();
    screen.lazygit = all.lazygit;
    if !all.lazygit && screen.total > 0 {
        let text = "O lazygit não está instalado no ambiente. O terminal continua disponível.";
        screen.notes.push(text.into());
    }
    match unreadable {
        0 => {}
        1 => screen.notes.push("Um projeto não pôde ser lido. O motivo está na linha dele.".into()),
        many => screen.notes.push(format!("{many} projetos não puderam ser lidos. O motivo está na linha de cada um.")),
    }
    for project in &all.projects {
        if screen.areas.last().is_none_or(|area| area.name != project.area) {
            let title = if project.area.is_empty() { "Raiz" } else { &project.area };
            screen.areas.push(Area { name: project.area.clone(), title: title.into(), projects: vec![] });
        }
        screen.areas.last_mut().expect("acabou de entrar").projects.push(row(project));
    }
}

fn row(project: &Project) -> Row {
    let mut row = Row {
        name: project.name.clone(),
        path: project.folder.path().into(),
        head: String::new(),
        loose: false,
        tone: Tone::Error,
        changed: project.changed(),
        conflict: project.in_conflict(),
        counts: vec![],
        summary: text::git_state(&project.state),
    };
    let GitState::Read { head, changes } = &project.state else {
        return Row { tone: Tone::Info, ..row };
    };
    (row.head, row.loose) = match head {
        Head::Branch(name) => (name.clone(), false),
        Head::Commit(id) => (format!("commit solto {id}"), true),
    };
    if !project.in_conflict() {
        row.tone = if project.changed() { Tone::Warning } else { Tone::Ok };
    }
    let counts = [
        ("", changes.conflicts, Tone::Error, "em conflito", "em conflito"),
        ("~", changes.modified, Tone::Warning, "alterado", "alterados"),
        ("+", changes.staged, Tone::Ok, "preparado", "preparados"),
        ("?", changes.untracked, Tone::Info, "novo", "novos"),
    ];
    for (sign, number, tone, one, many) in counts.into_iter().filter(|(_, number, ..)| *number > 0) {
        let text = if sign.is_empty() { format!("Conflito ({number})") } else { format!("{sign}{number}") };
        row.counts.push(Count { text, label: format!("{number} {}", if number == 1 { one } else { many }), tone });
    }
    row
}

#[cfg(test)]
#[path = "projects_tests.rs"]
mod tests;
