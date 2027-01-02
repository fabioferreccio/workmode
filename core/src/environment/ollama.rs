//! O servidor do Ollama: se está ligado, se inicia com o sistema e quem cuida dele. O Workmode só o liga e desliga junto com o ambiente,
//! e só mexe no início automático, quando a pessoa escolhe (decisão 0024).

use crate::{Action, Environment};
use serde::Serialize;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    pub running: bool,
    /// Inicia sozinho com o sistema ou ao entrar na conta.
    pub at_login: bool,
    /// A pessoa escolheu que o Workmode cuida dele.
    pub managed: bool,
    /// É um serviço do sistema: ligar, parar e mudar o início exigem o administrador.
    pub system_wide: bool,
    /// Por que o Workmode não consegue cuidar dele, se for o caso.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
}

pub const MISSING: &str = "o Ollama não está instalado neste computador";

impl Server {
    /// Uma atualização do Ollama pode recriar o início automático depois de a pessoa o ter desativado.
    pub fn came_back(&self) -> bool {
        self.managed && self.at_login
    }

    pub fn lines(&self) -> Vec<String> {
        let state = if self.running { "ligado" } else { "desligado" };
        let login = match (self.managed, self.at_login) {
            (true, false) => "o Workmode o liga e o desliga com o ambiente",
            (true, true) => "o Workmode cuida dele, mas o início automático com o sistema voltou",
            (false, true) => "inicia com o sistema",
            (false, false) => "não inicia sozinho",
        };
        let mut lines = vec![format!("Servidor do Ollama: {state}; {login}")];
        lines.extend(self.refusal.iter().map(|reason| format!("Atenção: {reason}.")));
        lines
    }
}

/// O servidor, se o Workmode consegue cuidar dele.
pub fn ready(platform: &dyn Environment) -> Result<Server, String> {
    let server = platform.server()?.ok_or(format!("{MISSING}. Nada foi alterado"))?;
    match server.refusal {
        Some(reason) => Err(format!("{reason}. Nada foi alterado")),
        None => Ok(server),
    }
}

/// Passa o cuidado para o Workmode, e ele deixa de iniciar com o sistema, ou o devolve ao sistema. Não liga nem para o servidor agora.
/// Quem chama só grava a preferência se der certo.
pub fn control(platform: &mut dyn Environment, managed: bool) -> Result<(), String> {
    let _lock = platform.lock()?;
    let server = ready(platform)?;
    if server.at_login != managed {
        return Ok(());
    }
    let action = Action::ServerAtLogin { on: !managed };
    platform.execute(&action).map_err(|error| format!("falha ao {action}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diz_quem_cuida_e_avisa_quando_o_inicio_automatico_volta() {
        let line = |managed, at_login| Server { managed, at_login, ..Server::default() }.lines().remove(0);
        assert!(line(false, true).ends_with("desligado; inicia com o sistema"));
        assert!(line(false, false).contains("não inicia sozinho") && line(true, false).contains("com o ambiente"));
        assert!(line(true, true).contains("voltou"));
        assert!(Server { managed: true, at_login: true, ..Server::default() }.came_back());
        let text = Server { refusal: Some("motivo".into()), ..Server::default() }.lines().join("\n");
        assert!(text.ends_with("Atenção: motivo."), "{text}");
    }
}
