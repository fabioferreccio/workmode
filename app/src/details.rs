//! "Detalhes": o que está aberto e quanto ocupa, com as ações que cabem no momento. Roda em um processo só dela. Com a janela
//! aberta, a página pede uma consulta nova de tempos em tempos, e ela nunca segura uma distro que ia parar sozinha (decisão 0025). A página
//! só desenha e pergunta; quem confere é o `core`.

use crate::desk::{NoProfile, Open, gigabytes, read_profile};
use crate::operation::{self, Asker};
use crate::pane::{Closed, Page, Pane};
use crate::preferences::{AUTOMATION, SETTINGS};
use crate::profiles;
use crate::settings;
use crate::wizard::PREPARE;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use workmode_core::environment::single::{self, Target};
use workmode_core::memory::programs::{self, Place, Way};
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
        let mut result = Value::Null;
        loop {
            self.progress("Consultando o ambiente");
            let (mut screen, mut seen) = match self.look() {
                Ok((screen, seen)) => (screen, Some(seen)),
                Err(error) => (problem(error), None),
            };
            let shown = result.take();
            screen["result"] = shown.clone();
            self.pane.show(&screen);
            let answer = loop {
                let answer = self.pane.wait(&ANSWERS)?;
                if answer["kind"] != "tick" {
                    break answer;
                }
                // Sem resposta, a tela fica como está, e a hora dela diz de quando é
                let fresh = seen.as_mut().and_then(|seen| self.look_again(seen).ok());
                self.pane.show(&match fresh {
                    Some(mut screen) => {
                        screen["result"] = shown.clone();
                        json!({ "kind": "fresh", "screen": screen })
                    }
                    None => json!({ "kind": "same" }),
                });
            };
            let text = |key: &str| answer[key].as_str().unwrap_or_default().to_string();
            let outcome = match answer["kind"].as_str() {
                Some("on") => self.operate(Command::On),
                Some("pause") => self.operate(Command::Pause),
                Some("off") => self.operate(Command::Off),
                Some("reclaim") => self.reclaim(),
                Some("compact") => self.compact(),
                Some("stop") => self.one(&Target::Container { name: text("name") }),
                Some("unload") => self.one(&Target::Model { name: text("name") }),
                Some("end") => {
                    let place = if answer["place"] == "environment" { Place::Environment } else { Place::Computer };
                    self.one(&Target::Program { place, name: text("name") })
                }
                Some("server") => self.one(&Target::Server { on: answer["on"] == true }),
                Some("profile") => profiles::choose(&self.settings, Path::new(&text("path"))),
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
                        let text = format!("Não foi possível abrir o terminal: {error}.");
                        result = json!({ "tone": "error", "text": text });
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
            result = outcome.unwrap_or_else(|error| json!({ "tone": "error", "text": error }));
        }
    }

    fn progress(&self, text: &str) {
        self.pane.show(&json!({ "kind": "progress", "text": text }));
    }

    fn profile(&self) -> Result<(PathBuf, Profile), String> {
        read_profile(&self.settings).map_err(|problem| problem.or(NO_PROFILE))
    }

    /// A consulta automática: sem aviso de andamento e, quase sempre, só com o que é rápido.
    fn look_again(&self, seen: &mut Seen) -> Result<Value, String> {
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

    fn look(&self) -> Result<(Value, Seen), Problem> {
        let (path, profile) = read_profile(&self.settings)?;
        let platform = (self.open)(&profile)?;
        // Só confere e solta: entrar na distro enquanto outro programa a desliga poderia ligá-la de novo
        drop(platform.lock()?);
        let now = platform.query()?;
        self.progress("Vendo quem mais ocupa memória");
        let seen = Seen::new(platform.as_ref(), now)?;
        Ok((self.screen(&path, &profile, &seen), seen))
    }

    fn screen(&self, path: &Path, profile: &Profile, seen: &Seen) -> Value {
        let mut screen = view(profile, seen);
        screen["profile"] = json!(profiles::name(path));
        screen["profiles"] = self.profiles(profile);
        screen["automation"] = json!(settings::read(&self.settings).automation.summary());
        screen
    }

    fn profiles(&self, now: &Profile) -> Value {
        let all = profiles::known(&self.settings, self.profiles.as_deref());
        let item = |known: &profiles::Known| {
            let other = known.profile.as_ref().ok()?;
            Some(json!({
                "path": known.path.to_string_lossy(),
                "name": known.name(),
                "current": known.current,
                "change": profiles::change(Some(now), other),
            }))
        };
        all.iter().filter_map(item).collect()
    }

    /// A pergunta já foi feita na página. O `core` confere o alvo de novo, com a trava na mão.
    fn one(&self, target: &Target) -> Result<Value, String> {
        let (_, profile) = self.profile()?;
        let mut platform = (self.open)(&profile)?;
        self.progress(&format!("Em andamento: {target}"));
        let done = single::run(platform.as_mut(), &profile, target)?;
        Ok(json!({ "tone": if done.left == 0 { "ok" } else { "warning" }, "text": single::done(target, &done) }))
    }

    fn compact(&self) -> Result<Value, String> {
        let (_, profile) = self.profile()?;
        let mut platform = (self.open)(&profile)?;
        let result = disk::compact(platform.as_mut(), &mut |step| self.progress(&format!("Disco do WSL: {step}")))?;
        let freed = result.freed_mb();
        Ok(json!({
            "tone": "ok",
            "text": text::compacted(&result),
            // A aba do disco mostra o antes e o depois em destaque
            "compacted": {
                "before": size(result.before.mb),
                "after": size(result.after.mb),
                "freed": if freed == 0 { "Nada a devolver".into() } else { format!("{} devolvidos ao {}", size(freed), result.after.drive) },
            },
        }))
    }

    /// Sem pergunta: nada é fechado. O texto que explica fica ao lado do botão.
    fn reclaim(&self) -> Result<Value, String> {
        let (_, profile) = self.profile()?;
        let mut platform = (self.open)(&profile)?;
        let result = reclaim::run(platform.as_mut(), &mut |step| self.progress(&format!("Liberando memória: {step}")))?;
        let mut shown = reclaimed(&result);
        shown["note"] = json!(text::reclaim_note(platform.glance().is_ok_and(|now| now.distro == Distro::Native)));
        Ok(shown)
    }

    /// Vazio quando a pessoa desistiu.
    fn operate(&self, command: Command) -> Result<Value, String> {
        let (_, profile) = self.profile()?;
        let mut platform = (self.open)(&profile)?;
        let text = operation::run(command, platform.as_mut(), &profile, Limit::NONE, &mut Person(self))?;
        Ok(text.map_or(Value::Null, |text| json!({ "tone": "ok", "text": text })))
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
        self.0.pane.show(&json!({ "kind": "confirm", "lines": lines }));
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

fn problem(problem: Problem) -> Value {
    let (error, no_profile) = match problem {
        Problem::NoProfile => (NO_PROFILE.into(), true),
        Problem::Other(error) => (error, false),
    };
    json!({ "kind": "details", "state": "problem", "label": "Atenção", "error": error, "noProfile": no_profile })
}

/// Antes e depois, e o que foi feito em cada etapa.
fn reclaimed(result: &Reclaimed) -> Value {
    let mut changes = vec![];
    if let Some((before, after)) = result.before.zip(result.after) {
        let mut add = |title: &str, before: u64, after: u64| {
            let sign = if after < before { "−" } else { "+" };
            changes.push(json!({
                "title": title,
                "before": size(before),
                "after": size(after),
                "change": format!("{sign}{}", size(after.abs_diff(before))),
            }));
        };
        if before.vm_resident_mb > 0 {
            add("Memória da VM", before.vm_resident_mb, after.vm_resident_mb);
        }
        add("Memória livre no PC", before.available_mb, after.available_mb);
    }
    json!({
        "tone": if result.failed() || result.nothing() { "warning" } else { "ok" },
        "text": match (result.failed(), changes.is_empty()) {
            _ if result.nothing() => "Nada foi liberado",
            (true, _) => "Memória liberada em parte",
            (false, true) => "Memória liberada, mas não foi possível medir o resultado",
            (false, false) => "Memória liberada",
        },
        "changes": changes,
        "steps": text::reclaim_steps(result),
    })
}

fn heavy(ranking: &Ranking, native: bool) -> Value {
    let list = |title: &str, place: Place, origin: &str, empty: &str, items: &[Heavy]| {
        let item = |item: &Heavy| {
            // Contêiner de mesmo nome que um programa não pode virar o outro: cada um leva a própria ação
            let action = match item.way {
                Some(Way::End) => "end",
                Some(Way::Stop) => "stop",
                None => "",
            };
            json!({ "name": item.name, "detail": size(item.mb), "action": action, "mb": item.mb })
        };
        let items: Vec<_> = items.iter().map(item).collect();
        // Só no Windows há o pedido de fechar que deixa salvar
        let windows = place == Place::Computer && !native;
        let note = programs::END_NOTE.split_inclusive(". ").take(if windows { 2 } else { 1 }).collect::<String>();
        let note = format!("{}{}.", note[..1].to_uppercase(), note[1..].trim_end_matches(['.', ' ']));
        json!({ "title": title, "place": place, "origin": origin, "empty": empty, "items": items, "endNote": note })
    };
    let (inside, outside) = if native { ("no ambiente", "no resto do PC") } else { ("no WSL", "no Windows") };
    let computer = if native { "No resto do PC" } else { "No Windows" };
    json!({
        "lists": [
            list(if native { "No ambiente" } else { "No ambiente (WSL)" }, Place::Environment, inside, "Nada em execução", &ranking.environment),
            list(computer, Place::Computer, outside, "Sem medida", &ranking.computer),
        ],
        "cache": ranking.cache_mb.map(|mb| format!("Cache do Linux que pode ser liberado: cerca de {}", size(mb))),
        "problems": ranking.problems.iter().map(|problem| format!("Atenção: {problem}.")).collect::<Vec<_>>(),
        "hint": text::reclaim_hint(native),
    })
}

fn view(profile: &Profile, seen: &Seen) -> Value {
    let Seen { now, usage, .. } = seen;
    let state = now.state(profile);
    let native = now.distro == Distro::Native;
    let notes = now.notes(profile, usage);
    let containers = now.containers.iter().map(|container| {
        let about = seen.about.iter().find(|(name, _)| *name == container.name).map(|(_, about)| about);
        json!({ "name": container.name, "detail": about, "foreign": !profile.owns(container) })
    });
    let models = now.models.iter().map(|name| {
        let model = seen.loaded.iter().find(|model| model.name == *name);
        let detail = model.map(|model| match model.vram_mb {
            0 => format!("{} de memória", size(model.mb)),
            vram => format!("{} VRAM", size(vram)),
        });
        json!({ "name": name, "detail": detail })
    });
    let sessions = now.sessions.iter().map(|s| json!({ "name": s.name, "detail": kind(s.kind) }));
    let calm = (state == State::Off && now.containers.is_empty() && now.models.is_empty() && usage.vm_resident_mb == 0)
        .then_some("Ambiente desligado. A memória que ele usava está livre.");
    json!({
        "kind": "details",
        "state": state,
        "label": text::state(state),
        "notes": notes.iter().map(|note| format!("Atenção: {note}.")).collect::<Vec<_>>(),
        // Ligado, mas pela metade: as observações dizem o que o "on" resolve, e o rodapé só traz pausar e desligar
        "incomplete": state == State::On && !notes.is_empty(),
        "offers": state.offers(),
        "terminal": native || state != State::Off,
        "meters": [used(profile, usage, &seen.ranking, state), free(usage), video(&seen.vram)],
        "heavy": heavy(&seen.ranking, native),
        // No Linux nativo o Workmode não as lê: dizer "nenhuma" seria falso
        "sessions": (!native).then(|| sessions.collect::<Vec<_>>()),
        "containers": containers.collect::<Vec<_>>(),
        "models": models.collect::<Vec<_>>(),
        "ollama": ollama(&seen.server),
        "services": now.services,
        "otherDistros": now.other_distros,
        "disk": virtual_disk(now.distro, &seen.disk),
        "calm": calm,
    })
}

/// O servidor do Ollama. Vazio se ele não existe neste computador.
fn ollama(server: &Result<Option<Server>, String>) -> Value {
    match server {
        Ok(Some(server)) => json!({
            "running": server.running,
            "refusal": server.refusal.as_ref().map(|text| sentence(text)),
            "stopNote": single::STOP_NOTE,
        }),
        Ok(None) => Value::Null,
        Err(error) => json!({ "running": false, "unknown": true, "refusal": error }),
    }
}

fn sentence(text: &str) -> String {
    format!("{}{}.", text[..1].to_uppercase(), &text[1..])
}

/// A aba do disco. `refusal` é o motivo de não compactar agora; `mustBeOff`, quando desligar resolve.
fn virtual_disk(distro: Distro, disk: &Result<Option<Disk>, String>) -> Value {
    match disk {
        Ok(None) => json!({ "refusal": sentence(disk::NATIVE) }),
        Err(error) => json!({ "refusal": error }),
        Ok(Some(disk)) => json!({
            "path": disk.path,
            "size": size(disk.mb),
            "drive": disk.drive,
            "free": size(disk.free_mb),
            "mustBeOff": distro == Distro::Running,
            "refusal": disk::refusal(distro, disk).map(sentence),
        }),
    }
}

/// A memória do ambiente. A da VM tem o limite do perfil; no Linux, é a soma dos contêineres, sem limite.
fn used(profile: &Profile, usage: &Usage, ranking: &Ranking, state: State) -> Value {
    if let Some(containers) = usage.containers_mb {
        let value = format!("{} GB", gigabytes(containers));
        return json!({ "title": "Memória dos contêineres", "value": value, "caption": "Soma dos que estão rodando" });
    }
    let (title, value) = ("Memória da VM", format!("{} GB", gigabytes(usage.vm_resident_mb)));
    let caption = match ranking.cache_mb {
        _ if state == State::Off => "Ambiente desligado".into(),
        Some(mb) if mb > 0 => format!("Cerca de {} de cache liberável", size(mb)),
        _ => String::new(),
    };
    let Some(limit) = profile.wsl.as_ref().and_then(|wsl| wsl.memory_mb()).filter(|limit| *limit > 0) else {
        return json!({ "title": title, "value": value, "caption": caption });
    };
    let percent = (usage.vm_resident_mb * 100 / limit).min(100);
    json!({
        "title": title, "value": value, "total": format!("/ {} GB", limit / 1024), "caption": caption, "percent": percent,
        "tone": tone(percent),
    })
}

fn free(usage: &Usage) -> Value {
    let (title, value) = ("Memória livre no PC", format!("{} GB", gigabytes(usage.available_mb)));
    if usage.total_mb == 0 {
        return json!({ "title": title, "value": value, "caption": "Disponível para uso" });
    }
    json!({
        "title": title, "value": value, "total": format!("de {} GB", gigabytes(usage.total_mb)), "caption": "Disponível para uso",
        // A barra acompanha o número ao lado: quanto mais cheia, mais memória livre
        "percent": (usage.available_mb * 100 / usage.total_mb).min(100), "tone": "info",
    })
}

/// Sem placa, o cartão continua no lugar, neutro.
fn video(vram: &Vram) -> Value {
    let title = "GPU / VRAM (NVIDIA)";
    let Some((used, total)) = vram.total() else {
        let caption = vram
            .problem
            .as_ref()
            .map_or("Nenhuma GPU NVIDIA detectada".into(), |error| format!("Não respondeu: {error}"));
        return json!({ "title": title, "value": "Indisponível", "caption": caption, "muted": true });
    };
    let percent = (used * 100 / total).min(100);
    json!({
        "title": title, "value": format!("{} GB", gigabytes(used)), "total": format!("/ {} GB", gigabytes(total)), "percent": percent,
        "tone": tone(percent),
        "caption": match vram.recoverable_mb {
            0 => "Nenhum modelo carregado".into(),
            mb => format!("{} recuperáveis ao descarregar", size(mb)),
        },
    })
}

fn tone(percent: u64) -> &'static str {
    match percent {
        0..70 => "ok",
        70..90 => "warning",
        _ => "error",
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
