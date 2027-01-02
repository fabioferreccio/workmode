//! O que é igual em todo sistema: esperar, parar um contêiner sem matá-lo e falar com o Ollama.

use crate::system::{CANNOT_OPEN, Output, System};
use serde_json::Value;
use std::time::Duration;
use workmode_core::memory::ranking::Resident;
use workmode_core::memory::reclaim::Answer;
use workmode_core::{Ended, Gpu, Loaded, memory::gpu};

/// Para consultas. Só passa disso o que travou.
/// A pasta que o setup cria ou, sem ela, a pasta pessoal.
pub const PROJECTS: &str = "cd \"$HOME/projetos\" 2>/dev/null || cd; pwd";
pub const QUERY_LIMIT: Duration = Duration::from_secs(30);

/// Para o Docker e os serviços ficarem prontos. O primeiro `on` pode baixar imagens.
pub const DOCKER_LIMIT: Duration = Duration::from_secs(120);
pub const COMPOSE_LIMIT: Duration = Duration::from_secs(15 * 60);
/// Para um programa fechar sozinho.
const END_LIMIT: Duration = Duration::from_secs(10);
const GPU_LIMIT: Duration = Duration::from_secs(10);
const UNLOAD_LIMIT: Duration = Duration::from_secs(30);
const IDLE_LIMIT: Duration = Duration::from_secs(10);

/// O `sync` grava o que falta: o Linux só solta do cache o que já está no disco.
pub const SYNC_LIMIT: Duration = Duration::from_secs(120);
/// Caminho completo: no `--exec` do WSL, a pasta dele não está no PATH.
pub const DROP_CACHES: [&str; 3] = ["/usr/sbin/sysctl", "-w", "vm.drop_caches=3"];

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

/// Ligar pode demorar na primeira vez depois de instalar.
const SERVER_LIMIT: Duration = Duration::from_secs(60);

pub fn answers(system: &impl System, port: u16) -> Result<bool, String> {
    Ok(system.ollama(port, "GET", "/api/version", "")?.is_some())
}

/// Espera o servidor do Ollama responder ou deixar de responder.
pub fn wait_server(system: &impl System, port: u16, on: bool) -> Result<(), String> {
    let failure = if on { "ele não respondeu" } else { "ele continua respondendo" };
    wait(system, &format!("{failure} na porta {port}"), SERVER_LIMIT, || Ok(answers(system, port)? == on))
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
pub fn loaded(system: &impl System, port: u16) -> Vec<Loaded> {
    let text = system.ollama(port, "GET", "/api/ps", "").ok().flatten().unwrap_or_default();
    let value: Value = serde_json::from_str(&text).unwrap_or_default();
    let list = value["models"].as_array().into_iter().flatten();
    let megabytes = |value: &Value| value.as_u64().map(|bytes| bytes / 1024 / 1024);
    list.filter_map(|model| {
        let vram_mb = megabytes(&model["size_vram"]).unwrap_or(0);
        Some(Loaded { name: model["name"].as_str()?.into(), mb: megabytes(&model["size"])?, vram_mb })
    })
    .collect()
}

/// Com o sinal comum de terminar, que o programa pode tratar. Nunca força: quem não fechar no prazo é informado.
pub fn end(
    system: &impl System,
    find: impl Fn() -> Result<Vec<Resident>, String>,
    exec: impl Fn(&[&str], Duration) -> Result<Output, String>,
) -> Result<Ended, String> {
    let pids: Vec<u32> = find()?.iter().map(|item| item.pid).collect();
    if pids.is_empty() {
        return Err("ele não está mais aberto".into());
    }
    let words: Vec<_> = pids.iter().map(u32::to_string).collect();
    let mut args = vec!["kill", "-TERM", "--"];
    args.extend(words.iter().map(String::as_str));
    // Um deles pode ter fechado antes do sinal: quem diz o resultado é a lista abaixo, e não o código de saída
    exec(&args, QUERY_LIMIT)?;
    let start = system.now();
    loop {
        let left = find()?.iter().filter(|item| pids.contains(&item.pid)).count();
        if left == 0 || system.now().saturating_sub(start) >= END_LIMIT {
            return Ok(Ended { asked: pids.len(), left });
        }
        system.sleep(Duration::from_millis(500));
    }
}

/// O número da conta.
pub fn user(text: &str) -> Result<u32, String> {
    text.trim().parse().map_err(|_| "o sistema não informou a conta atual".into())
}

/// Sem o `nvidia-smi`, que vem com o driver, não há placa NVIDIA em uso.
pub fn gpus(system: &impl System) -> Result<Vec<Gpu>, String> {
    let output = match system.run("nvidia-smi", &gpu::ARGS, GPU_LIMIT) {
        Err(error) if error.starts_with(CANNOT_OPEN) => return Ok(vec![]),
        other => other?,
    };
    let text = String::from_utf8_lossy(&output.stdout);
    if output.code == 0 || text.contains("No devices were found") {
        Ok(gpu::parse(&text))
    } else {
        Err(reason(&output))
    }
}

pub fn unload(system: &impl System, port: u16, name: &str) -> Result<(), String> {
    ask_to_unload(system, port, name, UNLOAD_LIMIT)?
}

/// No "Liberar memória": modelo que ainda está respondendo sai quando terminar, e isso não é falha.
pub fn unload_idle(system: &impl System, port: u16, name: &str) -> Result<Answer, String> {
    Ok(match ask_to_unload(system, port, name, IDLE_LIMIT)? {
        Ok(()) => Answer::Done(1),
        Err(_) => Answer::Skipped("ele está em uso e sai da memória quando terminar a resposta".into()),
    })
}

/// O erro de fora é o Ollama que não respondeu; o de dentro, o modelo que continua lá no fim do prazo.
fn ask_to_unload(system: &impl System, port: u16, name: &str, limit: Duration) -> Result<Result<(), String>, String> {
    let body = serde_json::json!({ "model": name, "keep_alive": 0 }).to_string();
    system.ollama(port, "POST", "/api/generate", &body)?;
    let result = wait(system, "o modelo continua carregado", limit, || {
        Ok(!models(system, port)?.iter().any(|item| item == name))
    });
    if result.is_err() {
        models(system, port)?;
    }
    Ok(result)
}

/// Última linha com texto, de preferência a do erro.
pub fn reason(output: &Output) -> String {
    let last = |raw: &[u8]| {
        let text = String::from_utf8_lossy(raw).replace('\0', "");
        text.lines().map(str::trim).rfind(|line| !line.is_empty()).map(String::from)
    };
    last(&output.stderr).or_else(|| last(&output.stdout)).unwrap_or_else(|| format!("código {}", output.code))
}
