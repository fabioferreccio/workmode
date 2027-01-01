//! "Detalhes": o que está aberto e quanto ocupa, com as ações que cabem no momento. Roda em um processo só dela e só consulta quando a
//! pessoa abre, atualiza ou age: em laço, impediria a distro de parar sozinha.

use crate::desk::{Open, gigabytes, read_profile};
use crate::operation::{self, Asker};
use crate::pane::{Closed, Page, Pane};
use crate::preferences::SETTINGS;
use crate::wizard::PREPARE;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use workmode_core::reclaim::{self, Reclaimed};
use workmode_core::text::{self, Limit};
use workmode_core::{Command, Distro, Heavy, Profile, Ranking, SessionKind, Snapshot, State, Usage};

/// Argumento que abre esta janela em vez da bandeja.
pub const DETAILS: &str = "--detalhes";
/// Avisa a bandeja aberta, se houver, de que algo mudou.
pub const CHANGED: &str = "--mudou";

pub struct Details<P> {
    pane: Pane<P>,
    open: Open,
    /// Onde a bandeja lembra o perfil.
    settings: PathBuf,
    /// Abre outra janela do Workmode, ou avisa a bandeja, pelo argumento.
    start: Box<dyn Fn(&str)>,
}

impl<P: Page> Details<P> {
    pub fn new(pane: Pane<P>, open: Open, settings: PathBuf, start: Box<dyn Fn(&str)>) -> Self {
        Self { pane, open, settings, start }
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
            let mut screen = self.look().unwrap_or_else(|error| problem(&error));
            screen["result"] = result.take();
            self.pane.show(&screen);
            let answer = self.pane.wait(&["refresh", "prepare", "settings", "reclaim", "on", "pause", "off"])?;
            let command = match answer["kind"].as_str() {
                Some("on") => Command::On,
                Some("pause") => Command::Pause,
                Some("off") => Command::Off,
                Some("reclaim") => {
                    let outcome = self.reclaim();
                    (self.start)(CHANGED);
                    if self.pane.is_closed() {
                        return Err(Closed);
                    }
                    result = outcome.unwrap_or_else(|error| json!({ "tone": "error", "text": error }));
                    continue;
                }
                Some("prepare") => {
                    (self.start)(PREPARE);
                    return Ok(());
                }
                Some("settings") => {
                    (self.start)(SETTINGS);
                    continue;
                }
                _ => continue,
            };
            let outcome = self.operate(command);
            (self.start)(CHANGED);
            if self.pane.is_closed() {
                return Err(Closed);
            }
            result = match outcome {
                Ok(Some(text)) => json!({ "tone": "ok", "text": text }),
                Ok(None) => Value::Null,
                Err(error) => json!({ "tone": "error", "text": error }),
            };
        }
    }

    fn progress(&self, text: &str) {
        self.pane.show(&json!({ "kind": "progress", "text": text }));
    }

    fn profile(&self) -> Result<(PathBuf, Profile), String> {
        read_profile(&self.settings).map_err(|problem| problem.unwrap_or_else(|| NO_PROFILE.into()))
    }

    fn look(&self) -> Result<Value, String> {
        let (path, profile) = self.profile()?;
        let platform = (self.open)(&profile)?;
        // Só confere e solta: entrar na distro enquanto outro programa a desliga poderia ligá-la de novo
        drop(platform.lock()?);
        let now = platform.query()?;
        let usage = platform.measure()?;
        self.progress("Vendo quem mais ocupa memória");
        Ok(view(&path, &profile, &now, &usage, &platform.model_sizes(), &platform.ranking()))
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

    fn operate(&self, command: Command) -> Result<Option<String>, String> {
        let (_, profile) = self.profile()?;
        let mut platform = (self.open)(&profile)?;
        operation::run(command, platform.as_mut(), &profile, Limit::NONE, &mut Person(self))
    }
}

struct Person<'a, P>(&'a Details<P>);

impl<P: Page> Asker for Person<'_, P> {
    fn progress(&mut self, text: &str) {
        self.0.progress(text);
    }

    fn confirm(&mut self, lines: &[String]) -> bool {
        self.0.pane.show(&json!({ "kind": "confirm", "lines": lines }));
        self.0.pane.wait(&["confirm", "cancel"]).is_ok_and(|answer| answer["kind"] == "confirm")
    }
}

const NO_PROFILE: &str = "Ainda não há um perfil escolhido. Prepare este computador para criar um, ou escolha um que já existe nas configurações.";

fn problem(error: &str) -> Value {
    json!({ "kind": "details", "state": "problem", "label": "Atenção", "error": error, "noProfile": error == NO_PROFILE })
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

fn size(megabytes: u64) -> String {
    if megabytes < 1000 { format!("{megabytes} MB") } else { format!("{} GB", gigabytes(megabytes)) }
}

fn heavy(ranking: &Ranking, native: bool) -> Value {
    let list = |title: &str, empty: &str, items: &[Heavy]| {
        let items: Vec<_> = items.iter().map(|item| json!({ "name": item.name, "detail": size(item.mb) })).collect();
        json!({ "title": title, "empty": empty, "items": items })
    };
    let computer = if native { "No resto do PC" } else { "No Windows" };
    json!({
        "lists": [
            list("No ambiente", "Nada em execução", &ranking.environment),
            list(computer, "Sem medida", &ranking.computer),
        ],
        "cache": ranking.cache_mb.map(|mb| format!("Cache do Linux que pode ser liberado: cerca de {}", size(mb))),
        "problems": ranking.problems.iter().map(|problem| format!("Atenção: {problem}.")).collect::<Vec<_>>(),
        "hint": text::reclaim_hint(native),
    })
}

fn view(
    path: &Path,
    profile: &Profile,
    now: &Snapshot,
    usage: &Usage,
    sizes: &[(String, u64)],
    ranking: &Ranking,
) -> Value {
    let state = now.state(profile);
    let notes = now.notes(profile, usage);
    let mut lists = vec![];
    let mut add = |title: &str, empty: &str, items: Vec<Value>| {
        // Desligado, lista vazia é o esperado. Nos outros casos, dizer que não há nada evita a dúvida
        if !items.is_empty() || (!empty.is_empty() && state != State::Off) {
            lists.push(json!({ "title": title, "empty": empty, "items": items }));
        }
    };
    let plain = |names: &[String]| names.iter().map(|name| json!({ "name": name })).collect::<Vec<_>>();
    let containers = now.containers.iter().map(|container| json!({ "name": container.name })).collect();
    add("Contêineres ativos", "Nenhum contêiner em execução", containers);
    // No Linux nativo o Workmode não as lê: dizer "nenhuma" seria falso
    if now.distro != Distro::Native {
        let sessions = now.sessions.iter().map(|s| json!({ "name": s.name, "detail": kind(s.kind) })).collect();
        add("Sessões e agentes abertos", "Nenhuma sessão aberta", sessions);
    }
    add("Serviços da conta", "", plain(&now.services));
    let models = now.models.iter().map(|name| {
        let size = sizes.iter().find(|(model, _)| model == name).map(|(_, mb)| format!("{} GB", gigabytes(*mb)));
        json!({ "name": name, "detail": size })
    });
    add("Modelos do Ollama na memória", "Nenhum modelo carregado", models.collect());
    add("Outras distros ligadas", "", plain(&now.other_distros));
    let calm = (state == State::Off && lists.is_empty() && usage.vm_resident_mb == 0)
        .then_some("Ambiente desligado. A memória que ele usava está livre.");
    json!({
        "kind": "details",
        "state": state,
        "label": text::state(state),
        "profile": path.file_stem().map(|name| name.to_string_lossy()),
        "notes": notes.iter().map(|note| format!("Atenção: {note}.")).collect::<Vec<_>>(),
        // Ligado, mas pela metade: as observações dizem o que o "on" resolve, e o rodapé só traz pausar e desligar
        "incomplete": state == State::On && !notes.is_empty(),
        "offers": state.offers(),
        "used": used(profile, usage),
        "free": {
            "title": "Memória livre no PC",
            "value": format!("{} GB", gigabytes(usage.available_mb)),
            "caption": match usage.total_mb {
                0 => "disponíveis para uso".into(),
                total => format!("de {} GB, disponíveis para uso", gigabytes(total)),
            },
        },
        "heavy": heavy(ranking, now.distro == Distro::Native),
        "lists": lists,
        "calm": calm,
    })
}

/// A memória do ambiente. A da VM tem o limite do perfil; no Linux, é a soma dos contêineres, sem limite.
fn used(profile: &Profile, usage: &Usage) -> Value {
    if let Some(containers) = usage.containers_mb {
        let value = format!("{} GB", gigabytes(containers));
        return json!({ "title": "Memória dos contêineres", "value": value, "caption": "soma dos que estão rodando" });
    }
    let (title, value) = ("Memória da VM", format!("{} GB", gigabytes(usage.vm_resident_mb)));
    let Some(limit) = profile.wsl.as_ref().and_then(|wsl| wsl.memory_mb()).filter(|limit| *limit > 0) else {
        return json!({ "title": title, "value": value, "caption": "" });
    };
    let percent = (usage.vm_resident_mb * 100 / limit).min(100);
    let tone = match percent {
        0..70 => "ok",
        70..90 => "warning",
        _ => "error",
    };
    let caption = format!("de {} GB do perfil", limit / 1024);
    json!({ "title": title, "value": value, "caption": caption, "percent": percent, "tone": tone })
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
