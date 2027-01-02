//! Os programas da própria conta, que podem ser encerrados a pedido. Nunca inclui parte do sistema (decisão 0021).

use crate::Platform;
use serde::Serialize;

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

/// Quantos processos receberam o pedido e quantos continuam abertos.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ended {
    pub asked: usize,
    pub left: usize,
}

/// Os programas com este nome, sem diferenciar maiúsculas.
pub fn named(platform: &dyn Platform, name: &str) -> Result<Vec<Program>, String> {
    let mut all = platform.programs()?;
    all.retain(|program| program.name.to_lowercase() == name.to_lowercase());
    if all.is_empty() {
        return Err(format!(
            "{name} não está aberto na sua conta ou é parte do sistema, que o Workmode não encerra. Nada foi alterado"
        ));
    }
    Ok(all)
}

/// O programa que a pessoa escolheu, se ainda estiver aberto no mesmo lugar.
pub fn find(platform: &dyn Platform, place: Place, name: &str) -> Result<Program, String> {
    let program = named(platform, name)?.into_iter().find(|program| program.place == place);
    program.ok_or(format!("{name} não está mais aberto ali. Nada foi alterado"))
}

pub const END_NOTE: &str = "o que não foi salvo nele pode se perder. No Windows, programa com janela aberta recebe o pedido de fechar e pode \
    perguntar se você quer salvar";
