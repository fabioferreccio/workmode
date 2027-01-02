//! O que é igual em todo sistema: esperar, parar um contêiner sem matá-lo e falar com o Ollama.

use crate::system::{Output, System, Trouble};
use serde_json::Value;
use std::time::Duration;
use workmode_core::memory::ranking::Resident;
use workmode_core::memory::reclaim::Answer;
use workmode_core::projects::git;
use workmode_core::{Ended, Gpu, Loaded, memory::gpu};
use workmode_core::{Projects, Tool};

/// Recebe a ferramenta e a pasta, e responde onde ela fica. Um link que sai de `~/projetos` é recusado, com 3; a ferramenta que falta, com 4.
/// Sem `~/projetos`, a raiz é a pasta pessoal. A pasta vem por último: o `wsl.exe` pode perder um argumento vazio.
pub const LOCATE: &str = r#"root=$(cd "$HOME/projetos" 2>/dev/null && pwd -P)
if [ -z "$2" ]; then cd "$HOME/projetos" 2>/dev/null || cd
else
  [ -n "$root" ] && cd "$root/$2" 2>/dev/null || exit 3
  case "$(pwd -P)" in "$root"/*) ;; *) exit 3 ;; esac
fi
PATH="$PATH:$HOME/.local/bin"
[ "$1" = terminal ] || command -v "$1" > /dev/null || exit 4
pwd"#;

/// Acha os repositórios de `~/projetos`, até três pastas abaixo, e lê vários ao mesmo tempo com [`READ`], que recebe como argumento. Não entra em
/// repositório, pasta escondida nem link. Nome com caractere de controle fica de fora: ele confundiria as linhas da resposta.
pub const LIST: &str = r#"cd "$HOME/projetos" 2>/dev/null && cd "$(pwd -P)" || exit 3
command -v git > /dev/null || exit 4
PATH="$PATH:$HOME/.local/bin"
command -v lazygit > /dev/null && echo lazygit
find . -mindepth 1 -maxdepth 3 \( -name '.*' -o -name node_modules -o -name '*[[:cntrl:]]*' \) -prune \
  -o -type d -exec test -e '{}/.git' \; -print0 -prune 2>/dev/null | xargs -0 -r -n 1 -P 4 sh -c "$1" sh
exit 0"#;

/// Lê um projeto: só consulta, e a resposta sai sem os nomes dos arquivos. Sem a trava opcional, não disputa o índice com quem está no projeto
/// nem roda o gancho dele; sem o `fsmonitor`, não inicia o programa configurado ali; e não busca na rede o que falta em um clone parcial. Filtro
/// configurado no repositório roda, como em todo `git status`. Um submódulo só conta se estiver em outro commit. A trava na pasta é só para as
/// respostas não se misturarem.
pub const READ: &str = r#"folder=${1#./}
out=$(GIT_CEILING_DIRECTORIES=$(dirname "$PWD/$folder") GIT_NO_LAZY_FETCH=1 LC_ALL=C timeout -k 1 5 \
  git --no-optional-locks -c core.fsmonitor=false -C "$folder" status --porcelain=v2 --branch --no-ahead-behind \
  --untracked-files=normal --ignore-submodules=dirty 2>&1)
code=$?
lines=$(printf '%s\n' "$out" | LC_ALL=C sed -n '/^# branch\.\(oid\|head\) /p
s/^\([12u] ..\) .*/\1/p
s/^? .*/?/p
s/^fatal: detected dubious.*/!owner/p')
( flock 9; printf '= %s %s\n%s\n' "$code" "$folder" "$lines" ) 9< ."#;

/// Muitos projetos em um disco lento. Cada um já tem o limite dele.
pub const PROJECTS_LIMIT: Duration = Duration::from_secs(60);

pub fn projects(output: &Output) -> Result<Projects, String> {
    match output.code {
        0 => Ok(git::parse(&String::from_utf8_lossy(&output.stdout))),
        3 => Err("a pasta ~/projetos não existe no ambiente".into()),
        4 => Err("o Git não está instalado no ambiente. Instale-o em \"Preparar este computador\"".into()),
        _ => Err(reason(output)),
    }
}

/// Pelo shell da pessoa: o lazygit chama o Git, e os ganchos dele podem precisar do que o `~/.bashrc` prepara. Sem aspas nem `;`, que o
/// Terminal do Windows interpretaria.
const LAZYGIT: [&str; 3] = ["bash", "-lic", "export PATH=$PATH:$HOME/.local/bin && exec lazygit"];

/// O que rodar no terminal. Nada, para o shell de sempre.
pub fn command(tool: Tool) -> &'static [&'static str] {
    match tool {
        Tool::Terminal => &[],
        Tool::Lazygit => &LAZYGIT,
    }
}

/// Onde a pasta fica, se ela existe e a ferramenta também.
pub fn located(output: &Output, tool: Tool) -> Result<String, String> {
    match output.code {
        0 => Ok(String::from_utf8_lossy(&output.stdout).trim_end_matches(['\r', '\n']).into()),
        3 => Err("a pasta não existe mais em ~/projetos ou é um link para fora dela".into()),
        4 => Err(format!("o {tool} não está instalado no ambiente. Instale-o em \"Preparar este computador\"")),
        _ => Err(reason(output)),
    }
}

/// Para consultas. Só passa disso o que travou.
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
        Err(Trouble::NotOpened(_)) => return Ok(vec![]),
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
