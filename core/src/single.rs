//! Uma ação em uma coisa só: parar um contêiner, descarregar um modelo ou encerrar um programa. Quem age confere de novo, com a trava na
//! mão, se o alvo ainda existe e ainda pode ser encerrado (decisão 0021).

use crate::plan::count;
use crate::{Action, Platform, Profile, gpu, ollama};
use serde::Serialize;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Place {
    /// Dentro da distro; no Linux nativo, o que é do perfil, o Docker e os agentes.
    Environment,
    /// O resto do computador.
    Computer,
}

/// O que dá para fazer com um item do ranking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Way {
    /// Encerrar o programa.
    End,
    /// Parar o contêiner.
    Stop,
}

/// Programa da própria conta que pode ser encerrado, com todos os processos de mesmo nome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Program {
    pub place: Place,
    pub name: String,
    pub processes: usize,
    pub mb: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Target {
    Container {
        name: String,
    },
    Model {
        name: String,
    },
    Program {
        place: Place,
        name: String,
    },
    /// O servidor do Ollama inteiro.
    Server {
        on: bool,
    },
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Container { name } => write!(f, "parar o contêiner {name}"),
            Self::Model { name } => write!(f, "descarregar o modelo {name} do Ollama"),
            Self::Program { name, .. } => write!(f, "encerrar {name}"),
            Self::Server { on: true } => Action::StartServer.fmt(f),
            Self::Server { on: false } => Action::StopServer.fmt(f),
        }
    }
}

/// Quantos processos receberam o pedido e quantos continuam abertos.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ended {
    pub asked: usize,
    pub left: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    /// Processos que não fecharam: o programa pode estar perguntando se é para salvar.
    pub left: usize,
    /// Só ao descarregar um modelo, com placa NVIDIA.
    pub vram_freed_mb: Option<u64>,
}

/// Os programas com este nome, sem diferenciar maiúsculas.
pub fn programs(platform: &dyn Platform, name: &str) -> Result<Vec<Program>, String> {
    let mut all = platform.programs()?;
    all.retain(|program| program.name.to_lowercase() == name.to_lowercase());
    if all.is_empty() {
        return Err(format!(
            "{name} não está aberto na sua conta ou é parte do sistema, que o Workmode não encerra. Nada foi alterado"
        ));
    }
    Ok(all)
}

/// O que a pessoa lê antes de confirmar. É erro se não há mais o que fazer.
pub fn describe(platform: &dyn Platform, profile: &Profile, target: &Target) -> Result<Vec<String>, String> {
    match target {
        Target::Container { name } => {
            let now = platform.query()?;
            let container = now.containers.iter().find(|container| container.name == *name);
            let container = container.ok_or(format!("o contêiner {name} não está rodando. Nada foi alterado"))?;
            let mut lines = vec![format!("Será feito: {target}.")];
            if !profile.owns(container) {
                lines.push("Atenção: ele não está nos serviços do perfil: o \"on\" não vai religá-lo.".into());
            }
            Ok(lines)
        }
        Target::Model { name } => {
            if !platform.query()?.models.contains(name) {
                return Err(format!("o modelo {name} não está carregado. Nada foi alterado"));
            }
            Ok(vec![format!("Será feito: {target}.")])
        }
        Target::Server { on } => {
            let server = ollama::ready(platform)?;
            if server.running == *on {
                let state = if *on { "ligado" } else { "desligado" };
                return Err(format!("o servidor do Ollama já está {state}. Nada foi alterado"));
            }
            let mut lines = vec![format!("Será feito: {target}.")];
            let models = if *on { vec![] } else { platform.query()?.models };
            if !models.is_empty() {
                lines.push(format!("Atenção: {} {}.", models.join(", "), STOP_NOTE));
            }
            Ok(lines)
        }
        Target::Program { place, name } => {
            let program = programs(platform, name)?.into_iter().find(|program| program.place == *place);
            let program = program.ok_or(format!("{name} não está mais aberto ali. Nada foi alterado"))?;
            let processes = count(program.processes, "processo", "processos");
            Ok(vec![
                format!("Será feito: {target} ({processes}, cerca de {} MB).", program.mb),
                format!("Atenção: {}.", END_NOTE),
            ])
        }
    }
}

/// Vem depois do nome dos modelos.
pub const STOP_NOTE: &str = "sai da memória, e uma resposta em andamento é interrompida";

pub const END_NOTE: &str = "o que não foi salvo nele pode se perder. No Windows, programa com janela aberta recebe o pedido de fechar e pode \
    perguntar se você quer salvar";

pub fn run(platform: &mut dyn Platform, profile: &Profile, target: &Target) -> Result<Done, String> {
    let _lock = platform.lock()?;
    // Entre a pergunta e a resposta o alvo pode ter sumido
    describe(platform, profile, target)?;
    let failed = |error| format!("falha ao {target}: {error}");
    match target {
        Target::Container { name } => {
            let timeout_seconds = profile.lifecycle.stop_timeout_seconds;
            platform.execute(&Action::StopContainer { name: name.clone(), timeout_seconds }).map_err(failed)?;
            Ok(Done { left: 0, vram_freed_mb: None })
        }
        Target::Model { name } => {
            let before = gpu::used(platform);
            platform.execute(&Action::UnloadModel { name: name.clone() }).map_err(failed)?;
            let vram_freed_mb = before.zip(gpu::used(platform)).map(|(before, after)| before.saturating_sub(after));
            Ok(Done { left: 0, vram_freed_mb })
        }
        Target::Server { on } => {
            let before = if *on { None } else { gpu::used(platform) };
            platform.execute(if *on { &Action::StartServer } else { &Action::StopServer }).map_err(failed)?;
            let vram_freed_mb = before.zip(gpu::used(platform)).map(|(before, after)| before.saturating_sub(after));
            Ok(Done { left: 0, vram_freed_mb })
        }
        Target::Program { place, name } => {
            let ended = platform.end(*place, name).map_err(failed)?;
            Ok(Done { left: ended.left, vram_freed_mb: None })
        }
    }
}

pub fn done(target: &Target, done: &Done) -> String {
    let text = match target {
        Target::Container { name } => format!("Contêiner parado: {name}."),
        Target::Model { name } => format!("Modelo descarregado: {name}."),
        Target::Server { on: true } => "Servidor do Ollama ligado.".into(),
        Target::Server { on: false } => "Servidor do Ollama parado.".into(),
        Target::Program { name, .. } if done.left == 0 => format!("{name} foi encerrado."),
        Target::Program { name, .. } => format!(
            "{name} recebeu o pedido, mas {} ainda. Veja se ele está perguntando se é para salvar. Nada foi forçado.",
            if done.left == 1 {
                "1 processo continua aberto".into()
            } else {
                format!("{} processos continuam abertos", done.left)
            }
        ),
    };
    match done.vram_freed_mb {
        Some(mb) => format!("{text} Memória de vídeo que voltou: {mb} MB."),
        None => text,
    }
}
