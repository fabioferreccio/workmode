//! O ambiente no Windows: distro no WSL, Docker dentro dela e Ollama fora.

use crate::system::{Output, System};
use serde_json::Value;
use std::time::Duration;
use workmode_core::inventory::{self, Processes};
use workmode_core::{Action, Container, Distro, Glance, Lock, Platform, Profile, Snapshot, Usage};

/// Para consultas. Só passa disso o que travou.
const QUERY_LIMIT: Duration = Duration::from_secs(30);

/// Para a distro, o Docker e os serviços ficarem prontos. O primeiro `on` pode baixar imagens.
const BOOT_LIMIT: Duration = Duration::from_secs(60);
const DOCKER_LIMIT: Duration = Duration::from_secs(120);
const COMPOSE_LIMIT: Duration = Duration::from_secs(15 * 60);
const UNLOAD_LIMIT: Duration = Duration::from_secs(30);
const TERMINATE_LIMIT: Duration = Duration::from_secs(60);
/// O padrão documentado para a VM ociosa parar é 60 s.
const VM_STOP_LIMIT: Duration = Duration::from_secs(120);

/// Memória disponível e memória da VM, em MB. São as mesmas medidas da Fase 0 (`tests/fase-0/provas.ps1`).
const MEASURE: &str = "$ErrorActionPreference = 'Stop'; \
    $free = (Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory / 1KB; \
    $vm = @(Get-Process vmmemWSL -ErrorAction SilentlyContinue); \
    $sum = { param($name) ($vm | Measure-Object $name -Sum).Sum / 1MB }; \
    '{0} {1} {2}' -f [int]$free, [int](& $sum WorkingSet64), [int](& $sum PrivateMemorySize64)";

pub struct Windows<S> {
    system: S,
    distro: String,
    ollama_port: u16,
}

impl<S: System> Windows<S> {
    pub fn new(system: S, profile: &Profile) -> Self {
        Self { system, distro: profile.distro().to_string(), ollama_port: profile.ollama.port }
    }

    fn wsl(&self, args: &[&str]) -> Result<Output, String> {
        self.system.run("wsl.exe", args, QUERY_LIMIT)
    }

    /// Roda na distro. **Liga a distro se ela estiver parada**: nas consultas, confira antes com [`Self::running`].
    fn in_distro(&self, args: &[&str], limit: Duration) -> Result<String, String> {
        let output = self.exec(args, limit)?;
        if output.code != 0 {
            return Err(format!("o {} falhou na distro {}: {}", args[0], self.distro, reason(&output)));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    /// Igual a [`Self::in_distro`], mas quem chama decide o que fazer com o código de saída.
    fn exec(&self, args: &[&str], limit: Duration) -> Result<Output, String> {
        let mut all = vec!["-d", &self.distro, "--cd", "/", "--exec"];
        all.extend(args);
        self.system.run("wsl.exe", &all, limit)
    }

    /// Distros ligadas. Pergunta ao serviço do WSL, sem ligar a VM.
    fn running(&self) -> Result<Vec<String>, String> {
        // Sem nenhuma ligada, o wsl.exe responde só um aviso, e o código de saída não é documentado
        Ok(inventory::parse_distros(&self.wsl(&["--list", "--running", "--quiet"])?.stdout))
    }

    fn is_ours(&self, name: &str) -> bool {
        name.eq_ignore_ascii_case(&self.distro)
    }

    fn is_running(&self) -> Result<bool, String> {
        Ok(self.running()?.iter().any(|name| self.is_ours(name)))
    }

    fn processes(&self) -> Result<Processes, String> {
        inventory::parse_processes(&self.in_distro(&inventory::PS_ARGS, QUERY_LIMIT)?)
    }

    /// Só com a distro ligada: entrar nela a ligaria.
    fn containers(&self, processes: &Processes) -> Result<Vec<Container>, String> {
        if !processes.docker {
            return Ok(vec![]);
        }
        inventory::parse_containers(&self.in_distro(&inventory::DOCKER_PS_ARGS, QUERY_LIMIT)?)
    }

    /// Pede para parar e espera. O `-1` tira do Docker a ordem de matar no fim do prazo: um banco morto no meio de uma
    /// gravação é o que se quer evitar. Quem não para fica como está, e a decisão volta para a pessoa.
    fn stop(&self, name: &str, seconds: u32) -> Result<(), String> {
        let limit = Duration::from_secs(u64::from(seconds) + 30);
        let output = self.exec(&["timeout", &seconds.to_string(), "docker", "stop", "-t", "-1", name], limit)?;
        match output.code {
            0 => Ok(()),
            124 => Err(format!(
                "ele não parou em {seconds} s e continua rodando; veja o motivo com \"docker logs {name}\" ou force com \
                 \"docker kill {name}\", sabendo que o que ele não gravou se perde"
            )),
            _ => Err(reason(&output)),
        }
    }

    fn unload(&self, name: &str) -> Result<(), String> {
        let body = serde_json::json!({ "model": name, "keep_alive": 0 }).to_string();
        self.system.ollama(self.ollama_port, "POST", "/api/generate", &body)?;
        self.wait("o modelo continua carregado", UNLOAD_LIMIT, || Ok(!self.models()?.iter().any(|item| item == name)))
    }

    fn terminate(&self) -> Result<(), String> {
        if !self.is_running()? {
            return Ok(());
        }
        // Última conferência: um contêiner pode ter subido depois da lista
        let containers = self.containers(&self.processes()?)?;
        if !containers.is_empty() {
            let names: Vec<_> = containers.iter().map(|container| container.name.as_str()).collect();
            return Err(format!("há contêiner rodando de novo ({}); rode o comando outra vez", names.join(", ")));
        }
        let output = self.wsl(&["--terminate", &self.distro])?;
        if output.code != 0 {
            return Err(reason(&output));
        }
        self.wait("a distro continua ligada", TERMINATE_LIMIT, || Ok(!self.is_running()?))
    }

    /// Abre a sessão que mantém a distro ligada. O `Start-Process` a separa deste comando: ela não segura a saída de quem
    /// nos chamou (`workmode on | more` travaria) e continua viva quando o terminal fecha.
    fn hold(&self) -> Result<(), String> {
        let [shell, option, script, name] = inventory::HOLD_ARGS;
        // O esquema do perfil só aceita letras, números, ponto, "_" e "-" no nome da distro
        let command = format!(
            "$ErrorActionPreference = 'Stop'; Start-Process -FilePath wsl.exe -WindowStyle Hidden \
             -ArgumentList '-d {} --cd / --exec {shell} {option} \"{script}\" {name}'",
            self.distro
        );
        let output = self.powershell(&command)?;
        if output.code != 0 {
            return Err(reason(&output));
        }
        self.wait("a distro não ficou ligada", BOOT_LIMIT, || Ok(self.is_running()? && self.processes()?.held))
    }

    /// Repete até dar certo. Erro no caminho é normal enquanto algo inicia; no fim do prazo, o último é informado.
    fn wait(&self, failure: &str, limit: Duration, ready: impl Fn() -> Result<bool, String>) -> Result<(), String> {
        let start = self.system.now();
        loop {
            let result = ready();
            if result == Ok(true) {
                return Ok(());
            }
            if self.system.now().saturating_sub(start) >= limit {
                let detail = result.err().map(|error| format!(": {error}")).unwrap_or_default();
                return Err(format!("{failure} em {} s{detail}", limit.as_secs()));
            }
            self.system.sleep(Duration::from_secs(1));
        }
    }

    fn powershell(&self, command: &str) -> Result<Output, String> {
        self.system.run("powershell.exe", &["-NoProfile", "-NonInteractive", "-Command", command], QUERY_LIMIT)
    }

    fn models(&self) -> Result<Vec<String>, String> {
        let Some(text) = self.system.ollama(self.ollama_port, "GET", "/api/ps", "")? else {
            return Ok(vec![]);
        };
        let unexpected = || "resposta inesperada do Ollama".to_string();
        let value: Value = serde_json::from_str(&text).map_err(|_| unexpected())?;
        let list = value["models"].as_array().ok_or_else(unexpected)?;
        list.iter().map(|model| model["name"].as_str().map(String::from).ok_or_else(unexpected)).collect()
    }
}

impl<S: System> Platform for Windows<S> {
    fn glance(&self) -> Result<Glance, String> {
        let installed = self.wsl(&["--list", "--quiet"])?;
        if installed.code != 0 {
            return Err(format!("o WSL não respondeu ou não tem distro instalada: {}", reason(&installed)));
        }
        let running = self.running()?;
        let distro = if running.iter().any(|name| self.is_ours(name)) {
            Distro::Running
        } else if inventory::parse_distros(&installed.stdout).iter().any(|name| self.is_ours(name)) {
            Distro::Stopped
        } else {
            Distro::Missing
        };
        Ok(Glance { distro, other_distros: running.into_iter().filter(|name| !self.is_ours(name)).collect() })
    }

    fn query(&self) -> Result<Snapshot, String> {
        let Glance { distro, other_distros } = self.glance()?;
        // Só entra na distro que já está ligada, senão a consulta acordaria a VM
        let processes = if distro == Distro::Running { self.processes()? } else { Processes::default() };
        Ok(Snapshot {
            distro,
            held: processes.held,
            inside_distro: processes.called_from_here,
            other_distros,
            containers: self.containers(&processes)?,
            sessions: processes.sessions,
            models: self.models()?,
        })
    }

    fn measure(&self) -> Result<Usage, String> {
        let output = self.powershell(MEASURE)?;
        let text = String::from_utf8_lossy(&output.stdout);
        let numbers: Vec<u64> = text.split_whitespace().filter_map(|word| word.parse().ok()).collect();
        match numbers[..] {
            [available_mb, vm_resident_mb, vm_private_mb] if output.code == 0 => {
                Ok(Usage { available_mb, vm_resident_mb, vm_private_mb })
            }
            _ => Err(format!("não foi possível medir a memória: {}", reason(&output))),
        }
    }

    fn measure_after_off(&self) -> Result<Usage, String> {
        // Com outra distro ligada, a VM não vai parar: esperar seria à toa
        if self.running()?.is_empty() {
            // Se não parar no prazo, a medida mostra a VM ainda ocupando memória
            self.wait("a VM continua ligada", VM_STOP_LIMIT, || Ok(self.measure()?.vm_resident_mb == 0)).ok();
        }
        self.measure()
    }

    fn lock(&self) -> Result<Lock, String> {
        self.system.lock()
    }

    fn execute(&mut self, action: &Action) -> Result<(), String> {
        match action {
            Action::HoldDistro { .. } => self.hold(),
            Action::WaitDocker => self.wait("o Docker não ficou pronto", DOCKER_LIMIT, || {
                let version = ["timeout", "10", "docker", "version", "--format", "{{.Server.Version}}"];
                self.in_distro(&version, QUERY_LIMIT).map(|_| true)
            }),
            Action::ComposeUp { file } => {
                self.in_distro(&["docker", "compose", "-f", file, "up", "-d"], COMPOSE_LIMIT).map(|_| ())
            }
            Action::StopContainer { name, timeout_seconds } => self.stop(name, *timeout_seconds),
            Action::UnloadModel { name } => self.unload(name),
            Action::TerminateDistro { .. } => self.terminate(),
        }
    }
}

/// Última linha com texto, de preferência a do erro.
fn reason(output: &Output) -> String {
    let last = |raw: &[u8]| {
        let text = String::from_utf8_lossy(raw).replace('\0', "");
        text.lines().map(str::trim).rfind(|line| !line.is_empty()).map(String::from)
    };
    last(&output.stderr).or_else(|| last(&output.stdout)).unwrap_or_else(|| format!("código {}", output.code))
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
