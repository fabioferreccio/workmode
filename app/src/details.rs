//! "Detalhes": o que está aberto e quanto ocupa, com as ações que cabem no momento. Roda em um processo só dela. Com a janela
//! aberta, a página pede uma consulta nova de tempos em tempos, e ela nunca segura uma distro que ia parar sozinha (decisão 0025). A página
//! só desenha e pergunta; quem confere é o `core`.

use crate::desk::{NoProfile, Open, gigabytes, read_profile};
use crate::operation::{self, Asker};
use crate::pane::{Closed, Page, Pane};
use crate::preferences::{AUTOMATION, SETTINGS};
use crate::profiles;
use crate::screens::{self, HeavyItem, HeavyList, Line, Meter, Outcome, Screen, Tone};
use crate::settings;
use crate::wizard::PREPARE;
use std::path::{Path, PathBuf};
use workmode_core::environment::single::{self, Target};
use workmode_core::memory::programs::{self, Place};
use workmode_core::memory::reclaim::{self, Reclaimed};
use workmode_core::text::{self, Limit, size};
use workmode_core::{
    Command, Disk, Distro, Heavy, Loaded, Platform, Prepared, Profile, Ranking, Server, SessionKind, Snapshot, State,
    Usage, Vram, maintenance::disk,
};
use workmode_core::{Folder, Tool};

/// Argumento que abre esta janela em vez da bandeja.
pub const DETAILS: &str = "--detalhes";
/// Avisa a bandeja aberta, se houver, de que algo mudou.
pub const CHANGED: &str = "--mudou";

/// O ranking, o disco e o servidor do Ollama custam mais e mudam pouco: só uma vez a cada tantas consultas automáticas, cerca de 30 s.
const SLOW: u32 = 6;

pub struct Details<P> {
    pane: Pane<P>,
    open: Open,
    /// Onde a bandeja lembra o perfil.
    settings: PathBuf,
    /// Abre outra janela do Workmode, ou avisa a bandeja, pelo argumento.
    start: Box<dyn Fn(&str)>,
    /// Pasta em que o assistente grava os perfis.
    profiles: Option<PathBuf>,
}

impl<P: Page> Details<P> {
    pub fn new(
        pane: Pane<P>,
        open: Open,
        settings: PathBuf,
        profiles: Option<PathBuf>,
        start: Box<dyn Fn(&str)>,
    ) -> Self {
        Self { pane, open, settings, start, profiles }
    }

    pub fn run(self) {
        _ = self.screens();
        self.pane.close();
    }

    fn screens(&self) -> Result<(), Closed> {
        self.pane.wait(&["ready"])?;
        // O resultado da última ação fica à vista até a próxima
        let mut result: Option<Outcome> = None;
        loop {
            self.progress("Consultando o ambiente");
            let shown = result.take();
            let mut seen = match self.look() {
                Ok((mut screen, seen)) => {
                    screen.result = shown.clone();
                    self.pane.show(&Screen::Details(Box::new(screen)));
                    Some(seen)
                }
                Err(error) => {
                    self.pane.show(&problem(error, shown.clone()));
                    None
                }
            };
            let answer = loop {
                let answer = self.pane.wait(&ANSWERS)?;
                if answer["kind"] != "tick" {
                    break answer;
                }
                // Sem resposta, a tela fica como está, e a hora dela diz de quando é
                let fresh = seen.as_mut().and_then(|seen| self.look_again(seen).ok());
                self.pane.show(&match fresh {
                    Some(mut screen) => {
                        screen.result = shown.clone();
                        Screen::Fresh { screen: Box::new(Screen::Details(Box::new(screen))) }
                    }
                    None => Screen::Same,
                });
            };
            let text = |key: &str| answer[key].as_str().unwrap_or_default().to_string();
            let outcome = match answer["kind"].as_str() {
                Some("on") => self.operate(Command::On),
                Some("pause") => self.operate(Command::Pause),
                Some("off") => self.operate(Command::Off),
                Some("reclaim") => self.reclaim().map(Some),
                Some("compact") => self.compact().map(Some),
                Some("stop") => self.one(&Target::Container { name: text("name") }).map(Some),
                Some("unload") => self.one(&Target::Model { name: text("name") }).map(Some),
                Some("end") => {
                    let place = if answer["place"] == "environment" { Place::Environment } else { Place::Computer };
                    self.one(&Target::Program { place, name: text("name") }).map(Some)
                }
                Some("server") => self.one(&Target::Server { on: answer["on"] == true }).map(Some),
                Some("profile") => profiles::choose(&self.settings, Path::new(&text("path"))).map(Some),
                Some("prepare") => {
                    (self.start)(PREPARE);
                    return Ok(());
                }
                Some("settings") => {
                    (self.start)(SETTINGS);
                    continue;
                }
                Some("terminal") => {
                    let opened = self
                        .profile()
                        .and_then(|(_, profile)| (self.open)(&profile)?.open(&Folder::root(), Tool::Terminal));
                    if let Err(error) = opened {
                        result = Some(Outcome::error(format!("Não foi possível abrir o terminal: {error}.")));
                    }
                    continue;
                }
                Some("automation") => {
                    (self.start)(AUTOMATION);
                    continue;
                }
                _ => continue,
            };
            (self.start)(CHANGED);
            if self.pane.is_closed() {
                return Err(Closed);
            }
            result = outcome.unwrap_or_else(|error| Some(Outcome::error(error)));
        }
    }

    fn progress(&self, text: &str) {
        self.pane.show(&Screen::Progress { text: text.into() });
    }

    fn profile(&self) -> Result<(PathBuf, Profile), String> {
        read_profile(&self.settings).map_err(|problem| problem.or(NO_PROFILE))
    }

    /// A consulta automática: sem aviso de andamento e, quase sempre, só com o que é rápido.
    fn look_again(&self, seen: &mut Seen) -> Result<screens::Details, String> {
        let (path, profile) = self.profile()?;
        let platform = (self.open)(&profile)?;
        drop(platform.lock()?);
        let distro = platform.glance()?.distro;
        // Entrar na distro de tempos em tempos impediria de parar a que ninguém mantém ligada
        let enter = distro != Distro::Running || seen.now.distro != Distro::Running || seen.now.held;
        if enter {
            let before = std::mem::replace(&mut seen.now, platform.query()?);
            seen.age += 1;
            if seen.age >= SLOW || before.distro != seen.now.distro || before.containers != seen.now.containers {
                *seen = Seen::new(platform.as_ref(), seen.now.clone())?;
                return Ok(self.screen(&path, &profile, seen));
            }
        }
        seen.usage = platform.measure()?;
        seen.loaded = platform.loaded();
        seen.vram = Vram::look(platform.as_ref(), &seen.loaded);
        if !enter {
            seen.now.models = seen.loaded.iter().map(|model| model.name.clone()).collect();
        }
        Ok(self.screen(&path, &profile, seen))
    }

    fn look(&self) -> Result<(screens::Details, Seen), Problem> {
        let (path, profile) = read_profile(&self.settings)?;
        let platform = (self.open)(&profile)?;
        // Só confere e solta: entrar na distro enquanto outro programa a desliga poderia ligá-la de novo
        drop(platform.lock()?);
        let now = platform.query()?;
        self.progress("Vendo quem mais ocupa memória");
        let seen = Seen::new(platform.as_ref(), now)?;
        Ok((self.screen(&path, &profile, &seen), seen))
    }

    fn screen(&self, path: &Path, profile: &Profile, seen: &Seen) -> screens::Details {
        screens::Details {
            profile: profiles::name(path),
            profiles: profiles::choices(&self.settings, self.profiles.as_deref(), profile),
            automation: settings::read(&self.settings).automation.summary(),
            ..view(profile, seen)
        }
    }

    /// A pergunta já foi feita na página. O `core` confere o alvo de novo, com a trava na mão.
    fn one(&self, target: &Target) -> Result<Outcome, String> {
        let (_, profile) = self.profile()?;
        let mut platform = (self.open)(&profile)?;
        self.progress(&format!("Em andamento: {target}"));
        let done = single::run(platform.as_mut(), &profile, target)?;
        Ok(Outcome::new(if done.left == 0 { Tone::Ok } else { Tone::Warning }, single::done(target, &done)))
    }

    fn compact(&self) -> Result<Outcome, String> {
        let (_, profile) = self.profile()?;
        let mut platform = (self.open)(&profile)?;
        let result = disk::compact(platform.as_mut(), &mut |step| self.progress(&format!("Disco do WSL: {step}")))?;
        let freed = result.freed_mb();
        let compacted = screens::Compacted {
            before: size(result.before.mb),
            after: size(result.after.mb),
            freed: if freed == 0 {
                "Nada a devolver".into()
            } else {
                format!("{} devolvidos ao {}", size(freed), result.after.drive)
            },
        };
        Ok(Outcome { compacted: Some(compacted), ..Outcome::ok(text::compacted(&result)) })
    }

    /// Sem pergunta: nada é fechado. O texto que explica fica ao lado do botão.
    fn reclaim(&self) -> Result<Outcome, String> {
        let (_, profile) = self.profile()?;
        let mut platform = (self.open)(&profile)?;
        let result = reclaim::run(platform.as_mut(), &mut |step| self.progress(&format!("Liberando memória: {step}")))?;
        let native = platform.glance().is_ok_and(|now| now.distro == Distro::Native);
        Ok(Outcome { note: Some(text::reclaim_note(native).into()), ..reclaimed(&result) })
    }

    /// Vazio quando a pessoa desistiu.
    fn operate(&self, command: Command) -> Result<Option<Outcome>, String> {
        let (_, profile) = self.profile()?;
        let mut platform = (self.open)(&profile)?;
        let text = operation::run(command, platform.as_mut(), &profile, Limit::NONE, &mut Person(self))?;
        Ok(text.map(Outcome::ok))
    }
}

const ANSWERS: [&str; 16] = [
    "tick",
    "server",
    "terminal",
    "refresh",
    "prepare",
    "settings",
    "automation",
    "reclaim",
    "on",
    "pause",
    "off",
    "stop",
    "unload",
    "end",
    "compact",
    "profile",
];

/// Tudo o que uma consulta trouxe.
struct Seen {
    now: Snapshot,
    usage: Usage,
    loaded: Vec<Loaded>,
    vram: Vram,
    ranking: Ranking,
    about: Vec<(String, String)>,
    server: Result<Option<Server>, String>,
    disk: Result<Option<Disk>, String>,
    /// Consultas automáticas desde a última completa.
    age: u32,
}

impl Seen {
    fn new(platform: &dyn Platform, now: Snapshot) -> Result<Self, String> {
        let loaded = platform.loaded();
        Ok(Self {
            usage: platform.measure()?,
            vram: Vram::look(platform, &loaded),
            loaded,
            ranking: platform.ranking(),
            about: platform.about_containers(),
            server: platform.server(),
            disk: platform.disk(),
            now,
            age: 0,
        })
    }
}

struct Person<'a, P>(&'a Details<P>);

impl<P: Page> Asker for Person<'_, P> {
    fn progress(&mut self, text: &str) {
        self.0.progress(text);
    }

    fn confirm(&mut self, _: &Prepared, lines: &[String]) -> bool {
        self.0.pane.show(&Screen::Confirm { lines: lines.to_vec() });
        self.0.pane.wait(&["confirm", "cancel"]).is_ok_and(|answer| answer["kind"] == "confirm")
    }
}

const NO_PROFILE: &str = "Ainda não há um perfil escolhido. Prepare este computador para criar um, ou escolha um que já existe nas configurações.";

/// Por que não dá para mostrar o ambiente. Sem perfil, a tela oferece criar um.
enum Problem {
    NoProfile,
    Other(String),
}

impl From<String> for Problem {
    fn from(error: String) -> Self {
        Self::Other(error)
    }
}

impl From<NoProfile> for Problem {
    fn from(problem: NoProfile) -> Self {
        match problem {
            NoProfile::NotChosen => Self::NoProfile,
            NoProfile::Invalid(why) => Self::Other(why),
        }
    }
}

fn problem(problem: Problem, result: Option<Outcome>) -> Screen {
    let (error, no_profile) = match problem {
        Problem::NoProfile => (NO_PROFILE.into(), true),
        Problem::Other(error) => (error, false),
    };
    Screen::Problem(screens::Problem { state: "problem", label: "Atenção", error, no_profile, result })
}

/// Antes e depois, e o que foi feito em cada etapa.
fn reclaimed(result: &Reclaimed) -> Outcome {
    let mut changes = vec![];
    if let Some((before, after)) = result.before.zip(result.after) {
        let mut add = |title: &str, before: u64, after: u64| {
            let sign = if after < before { "−" } else { "+" };
            changes.push(screens::Change {
                title: title.into(),
                before: size(before),
                after: size(after),
                change: format!("{sign}{}", size(after.abs_diff(before))),
            });
        };
        if before.vm_resident_mb > 0 {
            add("Memória da VM", before.vm_resident_mb, after.vm_resident_mb);
        }
        add("Memória livre no PC", before.available_mb, after.available_mb);
    }
    let tone = if result.failed() || result.nothing() { Tone::Warning } else { Tone::Ok };
    let text = match (result.failed(), changes.is_empty()) {
        _ if result.nothing() => "Nada foi liberado",
        (true, _) => "Memória liberada em parte",
        (false, true) => "Memória liberada, mas não foi possível medir o resultado",
        (false, false) => "Memória liberada",
    };
    Outcome { changes, steps: text::reclaim_steps(result), ..Outcome::new(tone, text) }
}

fn heavy(ranking: &Ranking, native: bool) -> screens::Heavy {
    let list = |title, place, origin, empty, items: &[Heavy]| {
        // Contêiner de mesmo nome que um programa não pode virar o outro: cada um leva a própria ação
        let item =
            |item: &Heavy| HeavyItem { name: item.name.clone(), detail: size(item.mb), action: item.way, mb: item.mb };
        // Só no Windows há o pedido de fechar que deixa salvar
        let windows = place == Place::Computer && !native;
        let note = programs::END_NOTE.split_inclusive(". ").take(if windows { 2 } else { 1 }).collect::<String>();
        let end_note = format!("{}{}.", note[..1].to_uppercase(), note[1..].trim_end_matches(['.', ' ']));
        HeavyList { title, place, origin, empty, items: items.iter().map(item).collect(), end_note }
    };
    let (inside, outside) = if native { ("no ambiente", "no resto do PC") } else { ("no WSL", "no Windows") };
    let environment = if native { "No ambiente" } else { "No ambiente (WSL)" };
    let computer = if native { "No resto do PC" } else { "No Windows" };
    screens::Heavy {
        lists: vec![
            list(environment, Place::Environment, inside, "Nada em execução", &ranking.environment),
            list(computer, Place::Computer, outside, "Sem medida", &ranking.computer),
        ],
        cache: ranking.cache_mb.map(|mb| format!("Cache do Linux que pode ser liberado: cerca de {}", size(mb))),
        problems: ranking.problems.iter().map(|problem| format!("Atenção: {problem}.")).collect(),
        hint: text::reclaim_hint(native).into(),
    }
}

/// O que se lê do ambiente. O perfil e a automação entram em [`Details::screen`].
fn view(profile: &Profile, seen: &Seen) -> screens::Details {
    let Seen { now, usage, .. } = seen;
    let state = now.state(profile);
    let native = now.distro == Distro::Native;
    let notes = now.notes(profile, usage);
    let containers = now.containers.iter().map(|container| screens::Container {
        name: container.name.clone(),
        detail: seen.about.iter().find(|(name, _)| *name == container.name).map(|(_, about)| about.clone()),
        foreign: !profile.owns(container),
    });
    let models = now.models.iter().map(|name| {
        let model = seen.loaded.iter().find(|model| model.name == *name);
        let detail = model.map(|model| match model.vram_mb {
            0 => format!("{} de memória", size(model.mb)),
            vram => format!("{} VRAM", size(vram)),
        });
        Line { name: name.clone(), detail }
    });
    let sessions = now.sessions.iter().map(|s| Line { name: s.name.clone(), detail: Some(kind(s.kind).into()) });
    let calm = (state == State::Off && now.containers.is_empty() && now.models.is_empty() && usage.vm_resident_mb == 0)
        .then_some("Ambiente desligado. A memória que ele usava está livre.");
    screens::Details {
        state,
        label: text::state(state).into(),
        profile: String::new(),
        profiles: vec![],
        automation: None,
        incomplete: state == State::On && !notes.is_empty(),
        notes: notes.iter().map(|note| format!("Atenção: {note}.")).collect(),
        offers: state.offers().to_vec(),
        terminal: native || state != State::Off,
        meters: vec![used(profile, usage, &seen.ranking, state), free(usage), video(&seen.vram)],
        heavy: heavy(&seen.ranking, native),
        sessions: (!native).then(|| sessions.collect()),
        containers: containers.collect(),
        models: models.collect(),
        ollama: ollama(&seen.server),
        services: now.services.clone(),
        other_distros: now.other_distros.clone(),
        disk: virtual_disk(now.distro, &seen.disk),
        calm,
        result: None,
    }
}

/// O servidor do Ollama. Vazio se ele não existe neste computador.
fn ollama(server: &Result<Option<Server>, String>) -> Option<screens::Server> {
    match server {
        Ok(server) => server.as_ref().map(|server| screens::Server {
            running: server.running,
            unknown: false,
            refusal: server.refusal.as_deref().map(sentence),
            stop_note: single::STOP_NOTE,
        }),
        Err(error) => {
            Some(screens::Server { unknown: true, refusal: Some(error.clone()), ..screens::Server::default() })
        }
    }
}

fn sentence(text: &str) -> String {
    format!("{}{}.", text[..1].to_uppercase(), &text[1..])
}

fn virtual_disk(distro: Distro, disk: &Result<Option<Disk>, String>) -> screens::Disk {
    match disk {
        Ok(None) => screens::Disk { refusal: Some(sentence(disk::NATIVE)), ..screens::Disk::default() },
        Err(error) => screens::Disk { refusal: Some(error.clone()), ..screens::Disk::default() },
        Ok(Some(disk)) => screens::Disk {
            path: Some(disk.path.clone()),
            size: Some(size(disk.mb)),
            drive: Some(disk.drive.clone()),
            free: Some(size(disk.free_mb)),
            must_be_off: distro == Distro::Running,
            refusal: disk::refusal(distro, disk).map(sentence),
        },
    }
}

/// A memória do ambiente. A da VM tem o limite do perfil; no Linux, é a soma dos contêineres, sem limite.
fn used(profile: &Profile, usage: &Usage, ranking: &Ranking, state: State) -> Meter {
    if let Some(containers) = usage.containers_mb {
        return meter("Memória dos contêineres", gb(containers), "Soma dos que estão rodando");
    }
    let caption = match ranking.cache_mb {
        _ if state == State::Off => "Ambiente desligado".into(),
        Some(mb) if mb > 0 => format!("Cerca de {} de cache liberável", size(mb)),
        _ => String::new(),
    };
    let plain = meter("Memória da VM", gb(usage.vm_resident_mb), caption);
    let Some(limit) = profile.wsl.as_ref().and_then(|wsl| wsl.memory_mb()).filter(|limit| *limit > 0) else {
        return plain;
    };
    let percent = (usage.vm_resident_mb * 100 / limit).min(100);
    Meter { total: Some(format!("/ {} GB", limit / 1024)), percent: Some(percent), tone: Some(tone(percent)), ..plain }
}

fn free(usage: &Usage) -> Meter {
    let plain = meter("Memória livre no PC", gb(usage.available_mb), "Disponível para uso");
    if usage.total_mb == 0 {
        return plain;
    }
    // A barra acompanha o número ao lado: quanto mais cheia, mais memória livre
    let percent = (usage.available_mb * 100 / usage.total_mb).min(100);
    Meter { total: Some(format!("de {}", gb(usage.total_mb))), percent: Some(percent), tone: Some(Tone::Info), ..plain }
}

/// Sem placa, o cartão continua no lugar, neutro.
fn video(vram: &Vram) -> Meter {
    let title = "GPU / VRAM (NVIDIA)";
    let Some((used, total)) = vram.total() else {
        let caption = vram
            .problem
            .as_ref()
            .map_or("Nenhuma GPU NVIDIA detectada".into(), |error| format!("Não respondeu: {error}"));
        return Meter { muted: true, ..meter(title, "Indisponível".into(), caption) };
    };
    let percent = (used * 100 / total).min(100);
    let caption = match vram.recoverable_mb {
        0 => "Nenhum modelo carregado".into(),
        mb => format!("{} recuperáveis ao descarregar", size(mb)),
    };
    let total = Some(format!("/ {}", gb(total)));
    Meter { total, percent: Some(percent), tone: Some(tone(percent)), ..meter(title, gb(used), caption) }
}

fn meter(title: &'static str, value: String, caption: impl Into<String>) -> Meter {
    Meter { title, value, caption: caption.into(), total: None, percent: None, tone: None, muted: false }
}

fn gb(megabytes: u64) -> String {
    format!("{} GB", gigabytes(megabytes))
}

fn tone(percent: u64) -> Tone {
    match percent {
        0..70 => Tone::Ok,
        70..90 => Tone::Warning,
        _ => Tone::Error,
    }
}

fn kind(kind: SessionKind) -> &'static str {
    match kind {
        SessionKind::Terminal => "terminal",
        SessionKind::Agent => "agente",
        SessionKind::Editor => "editor",
        SessionKind::Other => "outro",
    }
}

#[cfg(test)]
#[path = "details_tests.rs"]
mod tests;
