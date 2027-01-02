//! O comportamento da bandeja. Roda em uma thread só dela: enquanto uma consulta ou um diálogo está aberto, nada mais acontece.

use crate::details::DETAILS;
use crate::operation::{self, Asker};
use crate::preferences::SETTINGS;
use crate::projects::PROJECTS;
use crate::settings;
use crate::wizard::PREPARE;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use workmode_core::automation::routine::{Act, Clock, Routine};
use workmode_core::text::{self, Limit};
use workmode_core::{Command, Look, Platform, Prepared, Profile, State, Usage, Watch};
use workmode_core::{Folder, Tool};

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
    /// As ações que cabem no estado. Só elas aparecem.
    pub offers: &'static [Command],
    /// Há um perfil válido: sem ele, não há o que consultar.
    pub ready: bool,
    /// Dá para abrir um terminal sem ligar nada.
    pub terminal: bool,
    /// Há uma operação em andamento: nada pode ser clicado, nem "Sair".
    pub busy: bool,
}

/// O que o sistema precisa oferecer à bandeja.
pub trait Screen {
    /// `false` se não conseguiu desenhar: a próxima atualização tenta de novo.
    fn show(&self, menu: &Menu) -> bool;
    /// Mostra um texto, sem esperar a pessoa fechar.
    fn tell(&self, text: &str);
    /// Mostra o que será encerrado e espera a decisão. Só o botão "Desligar" é `true`; Enter, Esc e fechar são "não".
    fn confirm_off(&self, text: &str) -> bool;
    /// Abre uma janela do Workmode, pelo argumento dela, sem esperar por ela.
    fn open(&self, window: &str);
    fn quit(&self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Run(Command),
    Terminal,
    Projects,
    Details,
    Settings,
    Prepare,
    /// Uma janela terminou algo: o perfil ou o estado podem ter mudado.
    Prepared,
    Quit,
}

pub type Open = Box<dyn Fn(&Profile) -> Result<Box<dyn Platform>, String> + Send>;

/// O tempo desde um instante qualquer e o relógio da parede.
pub type Time = Box<dyn Fn() -> (Duration, Option<Clock>) + Send>;

pub struct Desk<S> {
    screen: S,
    open: Open,
    settings: PathBuf,
    watch: Watch,
    shown: Option<Menu>,
    routine: Routine,
    time: Time,
    /// Já disse que a automação por falta de uso não funciona aqui.
    complained: bool,
}

impl<S: Screen> Desk<S> {
    pub fn new(screen: S, open: Open, settings: PathBuf) -> Self {
        let start = Instant::now();
        let time = Box::new(move || (start.elapsed(), workmode_platform::clock()));
        let (watch, routine) = (Watch::default(), Routine::default());
        Self { screen, open, settings, watch, shown: None, routine, time, complained: false }
    }

    pub fn with_time(self, time: Time) -> Self {
        Self { time, ..self }
    }

    /// Atende os cliques e, sem nenhum, atualiza a cada intervalo. Termina quando não houver mais quem clique.
    pub fn run(&mut self, clicks: &Receiver<Click>, every: Duration) {
        self.start();
        loop {
            match clicks.recv_timeout(every) {
                Ok(click) => {
                    self.click(click);
                    // Cliques feitos enquanto este era atendido não valem: a pessoa ainda não tinha visto o resultado.
                    // O aviso de outra janela vale sempre
                    if clicks.try_iter().filter(|click| *click == Click::Prepared).count() > 0 {
                        self.click(Click::Prepared);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    self.refresh();
                    self.automate();
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    pub fn start(&mut self) {
        // Primeiro uso: a janela também oferece usar um perfil que já existe
        if settings::load(&self.settings).is_none() {
            self.screen.open(PREPARE);
        }
        self.refresh();
    }

    /// Aberta pelo sistema, ao entrar na conta. Só fala se algo der errado, uma vez, e não insiste.
    pub fn turn_on_if_asked(&mut self) {
        if !settings::read(&self.settings).turn_on {
            return;
        }
        if let Err(error) = self.operate(Command::On) {
            self.screen.tell(&format!("O ambiente não ligou sozinho ao iniciar o computador.\n\n{error}"));
        }
    }

    /// Depois de cada atualização sem ninguém clicando. Relê as preferências: outra janela ou a CLI pode ter mudado.
    pub fn automate(&mut self) {
        let rules = settings::read(&self.settings).automation;
        let face = self.shown.as_ref().filter(|menu| menu.ready).map(|menu| menu.face);
        let fits = |act| face == Some(Face::On) || (face == Some(Face::Paused) && act == Act::Off);
        if !rules.idle.on && !rules.daily.on {
            self.routine = Routine::default();
            return;
        }
        let Ok(profile) = self.profile() else { return };
        // Com outra operação em andamento, pergunta de novo na próxima
        let Ok(mut platform) = self.platform(&profile).and_then(|it| it.lock().map(drop).map(|()| it)) else { return };
        let (now, clock) = (self.time)();
        let daily = clock.is_some_and(|clock| self.routine.daily(&rules.daily, clock)) && fits(rules.daily.act);
        let mut idle = Ok(false);
        if rules.idle.on && fits(rules.idle.act) {
            idle = platform
                .keyboard_idle()
                .and_then(|keyboard| self.routine.idle(&rules.idle, now, keyboard, || platform.processor_used()));
        } else {
            self.routine.rest();
        }
        let (act, why) = match idle {
            _ if daily => (rules.daily.act, format!("Horário da rotina: {}.", rules.daily.time)),
            Ok(true) => (rules.idle.act, format!("{} minutos sem uso.", rules.idle.minutes)),
            Ok(false) => return,
            Err(error) => {
                if !std::mem::replace(&mut self.complained, true) {
                    self.screen.tell(&format!("A pausa por falta de uso não está funcionando: {error}."));
                }
                return;
            }
        };
        let mut progress = |text: &str| self.show_busy(text.into());
        let result = operation::alone(act, rules.off_with_sessions, platform.as_mut(), &profile, LIMIT, &mut progress);
        self.refresh_fully();
        match result {
            Ok(Some(text)) => self.screen.tell(&format!("{why}\n\n{text}")),
            Ok(None) => {}
            Err(error) => self.screen.tell(&format!("{why} A ação automática não terminou.\n\n{error}")),
        }
    }

    pub fn click(&mut self, click: Click) {
        match click {
            Click::Run(command) => {
                let text = self.operate(command).unwrap_or_else(Some);
                // O resultado aparece com o menu já certo
                self.refresh_fully();
                if let Some(text) = text {
                    self.screen.tell(&text);
                }
            }
            Click::Terminal => {
                if let Err(error) = self.open_terminal() {
                    self.screen.tell(&format!("Não foi possível abrir o terminal: {error}."));
                }
            }
            Click::Projects => self.screen.open(PROJECTS),
            Click::Details => self.screen.open(DETAILS),
            Click::Settings => self.screen.open(SETTINGS),
            Click::Prepare => self.screen.open(PREPARE),
            Click::Prepared => {
                self.watch = Watch::default();
                self.refresh_fully();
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
        let menu = match self.profile() {
            Err(problem) => {
                self.watch = Watch::default();
                Menu {
                    face: if problem == NoProfile::NotChosen { Face::Off } else { Face::Problem },
                    headline: "Escolha um perfil".into(),
                    notes: if let NoProfile::Invalid(why) = problem { vec![why] } else { vec![] },
                    offers: &[],
                    ready: false,
                    terminal: false,
                    busy: false,
                }
            }
            Ok(profile) => {
                match self.platform(&profile).and_then(|platform| self.watch.look(look, platform.as_ref(), &profile)) {
                    Ok(view) => Menu {
                        face: view.state.into(),
                        headline: headline(text::state(view.state), &view.usage),
                        notes: view.notes,
                        offers: view.state.offers(),
                        ready: true,
                        // No Linux nativo não há distro para acordar
                        terminal: view.state != State::Off || view.usage.containers_mb.is_some(),
                        busy: false,
                    },
                    Err(error) => Menu {
                        face: Face::Problem,
                        headline: "Não foi possível consultar".into(),
                        notes: vec![first_line(&error)],
                        // Sem saber o estado, nenhuma some: quem recusa o que não cabe é o `core`
                        offers: &[Command::On, Command::Pause, Command::Off],
                        ready: true,
                        terminal: false,
                        busy: false,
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

    /// Devolve o texto do resultado; `None` quando a pessoa desistiu.
    fn operate(&mut self, command: Command) -> Result<Option<String>, String> {
        let profile = self.profile().map_err(|problem| problem.or("Escolha um perfil."))?;
        let mut platform = self.platform(&profile)?;
        operation::run(command, platform.as_mut(), &profile, LIMIT, self)
    }

    fn open_terminal(&self) -> Result<(), String> {
        let profile = self.profile().map_err(|problem| problem.or("escolha um perfil"))?;
        self.platform(&profile)?.open(&Folder::root(), Tool::Terminal)
    }

    fn show_busy(&mut self, headline: String) {
        let before = self.shown.as_ref().map(|menu| (menu.face, menu.offers, menu.terminal));
        let (face, offers, terminal) = before.unwrap_or((Face::Off, &[], false));
        self.show(Menu { face, headline, notes: vec![], offers, ready: true, terminal, busy: true });
    }

    /// Para quando não há onde mostrar o ícone: explica e, já que a pessoa abriu o Workmode, mostra o estado.
    pub fn without_icon(&mut self) -> String {
        format!("{NO_ICON}\n\nAgora:\n{}", self.status())
    }

    /// O inventário completo, ou o motivo de não conseguir mostrá-lo.
    fn status(&mut self) -> String {
        let text = self.profile().map_err(|problem| problem.or("Escolha um perfil.")).and_then(|profile| {
            let platform = self.platform(&profile)?;
            // Só confere e solta: a consulta não pode fazer a CLI ser recusada
            drop(platform.lock()?);
            let view = self.watch.look(Look::Full, platform.as_ref(), &profile)?;
            let now = view.snapshot.ok_or("a consulta voltou sem o inventário")?;
            Ok(text::status(&now, &profile, &view.usage, LIMIT).join("\n"))
        });
        text.unwrap_or_else(|error| error)
    }

    fn profile(&self) -> Result<Profile, NoProfile> {
        read_profile(&self.settings).map(|(_, profile)| profile)
    }

    fn platform(&self, profile: &Profile) -> Result<Box<dyn Platform>, String> {
        (self.open)(profile)
    }
}

impl<S: Screen> Asker for Desk<S> {
    fn progress(&mut self, text: &str) {
        self.show_busy(text.into());
    }

    fn confirm(&mut self, _: &Prepared, lines: &[String]) -> bool {
        self.screen.confirm_off(&lines.join("\n"))
    }
}

/// Por que não há um perfil para usar.
#[derive(Debug, PartialEq, Eq)]
pub enum NoProfile {
    /// Nunca escolheu. Não é um problema.
    NotChosen,
    Invalid(String),
}

impl NoProfile {
    /// O motivo ou, para quem nunca escolheu, este texto.
    pub fn or(self, never: &str) -> String {
        match self {
            Self::NotChosen => never.into(),
            Self::Invalid(why) => why,
        }
    }
}

/// Relido a cada uso, para valer o que está no arquivo agora.
pub fn read_profile(settings: &Path) -> Result<(PathBuf, Profile), NoProfile> {
    let path = settings::load(settings).ok_or(NoProfile::NotChosen)?;
    let profile = workmode_platform::load_profile(&path).map_err(|error| NoProfile::Invalid(first_line(&error)))?;
    Ok((path, profile))
}

fn headline(state: &str, usage: &Usage) -> String {
    let (what, used) = usage.containers_mb.map_or(("VM", usage.vm_resident_mb), |used| ("contêineres", used));
    format!("{state} · {what} {} GB · livres {} GB", gigabytes(used), gigabytes(usage.available_mb))
}

pub fn gigabytes(megabytes: u64) -> String {
    format!("{:.1}", megabytes as f64 / 1024.0).replace('.', ",")
}

fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or_default().trim_end_matches(':').to_string()
}

#[cfg(test)]
#[path = "desk_tests.rs"]
mod tests;
