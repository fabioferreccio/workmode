//! O comportamento da bandeja. Roda em uma thread só dela: enquanto uma consulta ou um diálogo está aberto, nada mais acontece.

use crate::settings;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;
use workmode_core::text::{self, Limit};
use workmode_core::{Command, Consent, Finish, Look, Platform, Prepared, Profile, State, Usage, Watch};

/// O item que abre a bandeja junto com a conta, como aparece no menu.
pub const OPEN_AT_LOGIN: &str = if cfg!(windows) { "Abrir com o Windows" } else { "Abrir ao entrar na conta" };

const NO_ICON: &str = "\
Este ambiente gráfico não está mostrando ícones na barra, e a bandeja do Workmode depende deles.

No GNOME, ative a extensão \"AppIndicator and KStatusNotifierItem Support\" (\"Ubuntu AppIndicators\", no Ubuntu) e abra o \
Workmode de novo. Sem o ícone, use o comando workmode em um terminal: ele faz tudo o que a bandeja faz.";

/// Quantos itens de cada lista cabem em um diálogo do sistema.
const LIMIT: Limit = Limit(15);

/// O desenho do ícone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    On,
    Paused,
    Off,
    /// O perfil ou a consulta falhou; o motivo está no menu.
    Problem,
}

impl From<State> for Face {
    fn from(state: State) -> Self {
        match state {
            State::On => Self::On,
            State::Paused => Self::Paused,
            State::Off => Self::Off,
        }
    }
}

/// O que o menu mostra. Itens fixos, como "Sair", não estão aqui.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu {
    pub face: Face,
    /// Primeira linha e dica do ícone.
    pub headline: String,
    pub notes: Vec<String>,
    /// Há um perfil válido: sem ele, não há o que consultar.
    pub ready: bool,
    /// Há uma operação em andamento: nada pode ser clicado, nem "Sair".
    pub busy: bool,
    pub opens_with_windows: bool,
}

/// O que o sistema precisa oferecer à bandeja.
pub trait Screen {
    /// `false` se não conseguiu desenhar: a próxima atualização tenta de novo.
    fn show(&self, menu: &Menu) -> bool;
    /// Mostra um texto, sem esperar a pessoa fechar.
    fn tell(&self, text: &str);
    /// Mostra o que será encerrado e espera a decisão. Só o botão "Desligar" é `true`; Enter, Esc e fechar são "não".
    fn confirm_off(&self, text: &str) -> bool;
    fn pick_profile(&self) -> Option<PathBuf>;
    /// Abre a janela que cria o perfil e prepara o computador, sem esperar por ela.
    fn prepare(&self);
    fn opens_with_windows(&self) -> bool;
    /// Vale só para a conta atual.
    fn open_with_windows(&self, on: bool) -> Result<(), String>;
    fn quit(&self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Run(Command),
    Details,
    ChooseProfile,
    Prepare,
    /// A preparação terminou: o perfil ou o estado podem ter mudado.
    Prepared,
    ToggleOpenWithWindows,
    Quit,
}

pub type Open = Box<dyn Fn(&Profile) -> Result<Box<dyn Platform>, String> + Send>;

pub struct Desk<S> {
    screen: S,
    open: Open,
    settings: PathBuf,
    watch: Watch,
    shown: Option<Menu>,
}

impl<S: Screen> Desk<S> {
    pub fn new(screen: S, open: Open, settings: PathBuf) -> Self {
        Self { screen, open, settings, watch: Watch::default(), shown: None }
    }

    /// Atende os cliques e, sem nenhum, atualiza a cada intervalo. Termina quando não houver mais quem clique.
    pub fn run(&mut self, clicks: &Receiver<Click>, every: Duration) {
        self.start();
        loop {
            match clicks.recv_timeout(every) {
                Ok(click) => {
                    self.click(click);
                    // Cliques feitos enquanto este era atendido não valem: a pessoa ainda não tinha visto o resultado
                    while clicks.try_recv().is_ok() {}
                }
                Err(RecvTimeoutError::Timeout) => self.refresh(),
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    pub fn start(&mut self) {
        // Primeiro uso: a janela também oferece usar um perfil que já existe
        if settings::load(&self.settings).is_none() {
            self.screen.prepare();
        }
        self.refresh();
    }

    pub fn click(&mut self, click: Click) {
        match click {
            Click::Run(command) => {
                let text = self.operate(command).unwrap_or_else(|error| error);
                // O resultado aparece com o menu já certo
                self.refresh_fully();
                if !text.is_empty() {
                    self.screen.tell(&text);
                }
            }
            Click::Details => self.details(),
            Click::ChooseProfile => {
                self.choose_profile();
                self.refresh();
            }
            Click::Prepare => self.screen.prepare(),
            Click::Prepared => {
                self.watch = Watch::default();
                self.refresh_fully();
            }
            Click::ToggleOpenWithWindows => {
                if let Err(error) = self.screen.open_with_windows(!self.screen.opens_with_windows()) {
                    self.screen.tell(&format!("Não foi possível mudar o \"{OPEN_AT_LOGIN}\": {error}"));
                }
                // O sistema já inverteu a marca ao clicar: redesenha para ela mostrar o que ficou valendo
                self.shown = None;
                self.refresh();
            }
            Click::Quit => self.screen.quit(),
        }
    }

    pub fn refresh(&mut self) {
        self.refresh_with(self.watch.next());
    }

    /// Depois de uma operação pedida aqui, vale entrar na distro para mostrar como ela ficou.
    fn refresh_fully(&mut self) {
        self.refresh_with(Look::Full);
    }

    fn refresh_with(&mut self, look: Look) {
        let opens_with_windows = self.screen.opens_with_windows();
        let menu = match self.profile() {
            Err(problem) => {
                self.watch = Watch::default();
                Menu {
                    // Nunca ter escolhido não é um problema
                    face: if problem.is_some() { Face::Problem } else { Face::Off },
                    headline: "Escolha um perfil".into(),
                    notes: problem.into_iter().collect(),
                    ready: false,
                    busy: false,
                    opens_with_windows,
                }
            }
            Ok(profile) => {
                match self.platform(&profile).and_then(|platform| self.watch.look(look, platform.as_ref(), &profile)) {
                    Ok(view) => Menu {
                        face: view.state.into(),
                        headline: headline(text::state(view.state), &view.usage),
                        notes: view.notes,
                        ready: true,
                        busy: false,
                        opens_with_windows,
                    },
                    Err(error) => Menu {
                        face: Face::Problem,
                        headline: "Não foi possível consultar".into(),
                        notes: vec![first_line(&error)],
                        ready: true,
                        busy: false,
                        opens_with_windows,
                    },
                }
            }
        };
        self.show(menu);
    }

    /// Só redesenha quando muda: trocar o menu com ele aberto o fecharia na cara da pessoa.
    fn show(&mut self, menu: Menu) {
        if self.shown.as_ref() != Some(&menu) {
            self.shown = self.screen.show(&menu).then_some(menu);
        }
    }

    /// Devolve o texto do resultado; vazio quando a pessoa desistiu.
    fn operate(&mut self, command: Command) -> Result<String, String> {
        let profile = self.profile().map_err(|problem| problem.unwrap_or_else(|| "Escolha um perfil.".into()))?;
        self.show_busy(command, "consultando o ambiente");
        let mut platform = self.platform(&profile)?;
        let prepared = Prepared::new(command, platform.as_ref(), &profile)?;
        if prepared.is_nothing() {
            return Ok(text::NOTHING.into());
        }
        let mut consent = Consent::NotAsked;
        if prepared.plan.needs_confirmation {
            self.show_busy(command, "esperando a sua resposta");
            if !self.screen.confirm_off(&text::plan(&prepared, LIMIT).join("\n")) {
                return Ok(String::new());
            }
            consent = Consent::Seen;
        }
        let finish =
            prepared.run(platform.as_mut(), consent, &mut |step| self.show_busy(command, &step.to_string()))?;
        Ok(match finish {
            Finish::Changed => text::CHANGED.into(),
            Finish::Failed { error, .. } => format!("Não terminou: {error}."),
            Finish::Done { memory } => {
                let mut lines = vec![done(command).to_string()];
                lines.extend(text::left_open(&prepared));
                // Avisos do que não estava na pergunta: o "pause" não pergunta nada
                if consent == Consent::NotAsked {
                    lines.extend(text::warnings(&prepared, LIMIT));
                }
                lines.extend(memory.iter().flat_map(text::memory));
                lines.join("\n")
            }
        })
    }

    fn show_busy(&mut self, command: Command, step: &str) {
        let headline = format!("{}: {step}", doing(command));
        let opens_with_windows = self.shown.as_ref().is_some_and(|menu| menu.opens_with_windows);
        let face = self.shown.as_ref().map_or(Face::Off, |menu| menu.face);
        self.show(Menu { face, headline, notes: vec![], ready: true, busy: true, opens_with_windows });
    }

    fn details(&mut self) {
        let text = self.status();
        self.screen.tell(&text);
        self.refresh();
    }

    /// Para quando não há onde mostrar o ícone: explica e, já que a pessoa abriu o Workmode, mostra o estado.
    pub fn without_icon(&mut self) -> String {
        format!("{NO_ICON}\n\nAgora:\n{}", self.status())
    }

    /// O inventário completo, ou o motivo de não conseguir mostrá-lo.
    fn status(&mut self) -> String {
        let text = self.profile().map_err(|problem| problem.unwrap_or_else(|| "Escolha um perfil.".into())).and_then(
            |profile| {
                let platform = self.platform(&profile)?;
                // Só confere e solta: a consulta não pode fazer a CLI ser recusada
                drop(platform.lock()?);
                let view = self.watch.look(Look::Full, platform.as_ref(), &profile)?;
                let now = view.snapshot.ok_or("a consulta voltou sem o inventário")?;
                Ok(text::status(&now, &profile, &view.usage, LIMIT).join("\n"))
            },
        );
        text.unwrap_or_else(|error| error)
    }

    /// Só troca por um perfil que funciona. Cancelar mantém o atual.
    fn choose_profile(&mut self) {
        let Some(path) = self.screen.pick_profile() else { return };
        if let Err(error) = workmode_platform::load_profile(&path).and_then(|_| settings::save(&self.settings, &path)) {
            self.screen.tell(&error);
            return;
        }
        self.watch = Watch::default();
    }

    /// Relido a cada uso, para valer o que está no arquivo agora. `Err(None)` é nunca ter escolhido.
    fn profile(&self) -> Result<Profile, Option<String>> {
        let path = settings::load(&self.settings).ok_or(None)?;
        workmode_platform::load_profile(&path).map_err(|error| Some(first_line(&error)))
    }

    fn platform(&self, profile: &Profile) -> Result<Box<dyn Platform>, String> {
        (self.open)(profile)
    }
}

fn doing(command: Command) -> &'static str {
    match command {
        Command::On => "Ligando",
        Command::Pause => "Pausando",
        Command::Off => "Desligando",
    }
}

fn done(command: Command) -> &'static str {
    match command {
        Command::On => "Ambiente ligado.",
        Command::Pause => "Ambiente pausado.",
        Command::Off => "Ambiente desligado.",
    }
}

fn headline(state: &str, usage: &Usage) -> String {
    let (what, used) = usage.containers_mb.map_or(("VM", usage.vm_resident_mb), |used| ("contêineres", used));
    format!("{state} · {what} {} GB · livres {} GB", gigabytes(used), gigabytes(usage.available_mb))
}

fn gigabytes(megabytes: u64) -> String {
    format!("{:.1}", megabytes as f64 / 1024.0).replace('.', ",")
}

fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or_default().trim_end_matches(':').to_string()
}

#[cfg(test)]
#[path = "desk_tests.rs"]
mod tests;
