//! O que é igual em todo sistema: esperar, parar um contêiner sem matá-lo e falar com o Ollama.

use crate::system::{Output, System};
use serde_json::Value;
use std::time::Duration;

/// Para consultas. Só passa disso o que travou.
pub const QUERY_LIMIT: Duration = Duration::from_secs(30);

/// Para o Docker e os serviços ficarem prontos. O primeiro `on` pode baixar imagens.
pub const DOCKER_LIMIT: Duration = Duration::from_secs(120);
pub const COMPOSE_LIMIT: Duration = Duration::from_secs(15 * 60);
const UNLOAD_LIMIT: Duration = Duration::from_secs(30);

pub const DOCKER_VERSION: [&str; 6] = ["timeout", "10", "docker", "version", "--format", "{{.Server.Version}}"];

/// Repete até dar certo. Erro no caminho é normal enquanto algo inicia; no fim do prazo, o último é informado.
pub fn wait(
    system: &impl System,
    failure: &str,
    limit: Duration,
    ready: impl Fn() -> Result<bool, String>,
) -> Result<(), String> {
    let start = system.now();
    loop {
        let result = ready();
        if result == Ok(true) {
            return Ok(());
        }
        if system.now().saturating_sub(start) >= limit {
            let detail = result.err().map(|error| format!(": {error}")).unwrap_or_default();
            return Err(format!("{failure} em {} s{detail}", limit.as_secs()));
        }
        system.sleep(Duration::from_secs(1));
    }
}

/// Pede para parar e espera. O `-1` tira do Docker a ordem de matar no fim do prazo: um banco morto no meio de uma
/// gravação é o que se quer evitar. Quem não para fica como está, e a decisão volta para a pessoa.
pub fn stop(
    name: &str,
    seconds: u32,
    exec: impl Fn(&[&str], Duration) -> Result<Output, String>,
) -> Result<(), String> {
    let limit = Duration::from_secs(u64::from(seconds) + 30);
    let output = exec(&["timeout", &seconds.to_string(), "docker", "stop", "-t", "-1", name], limit)?;
    match output.code {
        0 => Ok(()),
        124 => Err(format!(
            "ele não parou em {seconds} s e continua rodando; veja o motivo com \"docker logs {name}\" ou force com \
             \"docker kill {name}\", sabendo que o que ele não gravou se perde"
        )),
        _ => Err(reason(&output)),
    }
}

pub fn models(system: &impl System, port: u16) -> Result<Vec<String>, String> {
    let Some(text) = system.ollama(port, "GET", "/api/ps", "")? else {
        return Ok(vec![]);
    };
    let unexpected = || "resposta inesperada do Ollama".to_string();
    let value: Value = serde_json::from_str(&text).map_err(|_| unexpected())?;
    let list = value["models"].as_array().ok_or_else(unexpected)?;
    list.iter().map(|model| model["name"].as_str().map(String::from).ok_or_else(unexpected)).collect()
}

/// Em MB. É só informação: qualquer falha vira lista vazia, e quem precisa da lista certa usa [`models`].
pub fn model_sizes(system: &impl System, port: u16) -> Vec<(String, u64)> {
    let text = system.ollama(port, "GET", "/api/ps", "").ok().flatten().unwrap_or_default();
    let value: Value = serde_json::from_str(&text).unwrap_or_default();
    let list = value["models"].as_array().into_iter().flatten();
    list.filter_map(|model| Some((model["name"].as_str()?.into(), model["size"].as_u64()? / 1024 / 1024))).collect()
}

pub fn unload(system: &impl System, port: u16, name: &str) -> Result<(), String> {
    let body = serde_json::json!({ "model": name, "keep_alive": 0 }).to_string();
    system.ollama(port, "POST", "/api/generate", &body)?;
    wait(system, "o modelo continua carregado", UNLOAD_LIMIT, || {
        Ok(!models(system, port)?.iter().any(|item| item == name))
    })
}

/// Última linha com texto, de preferência a do erro.
pub fn reason(output: &Output) -> String {
    let last = |raw: &[u8]| {
        let text = String::from_utf8_lossy(raw).replace('\0', "");
        text.lines().map(str::trim).rfind(|line| !line.is_empty()).map(String::from)
    };
    last(&output.stderr).or_else(|| last(&output.stdout)).unwrap_or_else(|| format!("código {}", output.code))
}
