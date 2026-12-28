//! O ambiente no Windows: distro no WSL, Docker dentro dela e Ollama fora.

use crate::system::{Output, System};
use serde_json::Value;
use std::time::Duration;
use workmode_core::inventory::{self, Processes};
use workmode_core::{Action, Distro, Platform, Profile, Snapshot, Usage};

/// Para consultas. Só passa disso o que travou.
const QUERY_LIMIT: Duration = Duration::from_secs(30);

/// Para a distro, o Docker e os serviços ficarem prontos. O primeiro `on` pode baixar imagens.
const BOOT_LIMIT: Duration = Duration::from_secs(60);
const DOCKER_LIMIT: Duration = Duration::from_secs(120);
const COMPOSE_LIMIT: Duration = Duration::from_secs(15 * 60);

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
        Self { system, distro: profile.wsl.distro.clone(), ollama_port: profile.ollama.port }
    }

    fn wsl(&self, args: &[&str]) -> Result<Output, String> {
        self.system.run("wsl.exe", args, QUERY_LIMIT)
    }

    /// Roda na distro. **Liga a distro se ela estiver parada**: nas consultas, confira antes com [`Self::running`].
    fn in_distro(&self, args: &[&str], limit: Duration) -> Result<String, String> {
        let mut all = vec!["-d", &self.distro, "--cd", "/", "--exec"];
        all.extend(args);
        let output = self.system.run("wsl.exe", &all, limit)?;
        if output.code != 0 {
            return Err(format!("o {} falhou na distro {}: {}", args[0], self.distro, reason(&output)));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    /// Distros ligadas. Pergunta ao serviço do WSL, sem ligar a VM.
    fn running(&self) -> Result<Vec<String>, String> {
        // Sem nenhuma ligada, o wsl.exe responde só um aviso, e o código de saída não é documentado
        Ok(inventory::parse_distros(&self.wsl(&["--list", "--running", "--quiet"])?.stdout))
    }

    fn is_ours(&self, name: &str) -> bool {
        name.eq_ignore_ascii_case(&self.distro)
    }

    fn processes(&self) -> Result<Processes, String> {
        inventory::parse_processes(&self.in_distro(&inventory::PS_ARGS, QUERY_LIMIT)?)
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
        self.wait("a distro não ficou ligada", BOOT_LIMIT, || {
            Ok(self.running()?.iter().any(|name| self.is_ours(name)) && self.processes()?.held)
        })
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
    fn query(&self) -> Result<Snapshot, String> {
        let installed = self.wsl(&["--list", "--quiet"])?;
        if installed.code != 0 {
            return Err(format!("o WSL não respondeu ou não tem distro instalada: {}", reason(&installed)));
        }
        let running = self.running()?;
        let is_running = running.iter().any(|name| self.is_ours(name));
        let distro = if is_running {
            Distro::Running
        } else if inventory::parse_distros(&installed.stdout).iter().any(|name| self.is_ours(name)) {
            Distro::Stopped
        } else {
            Distro::Missing
        };
        // Só entra na distro que já está ligada, senão a consulta acordaria a VM
        let processes = if is_running { self.processes()? } else { Processes::default() };
        let containers = if processes.docker {
            inventory::parse_containers(&self.in_distro(&inventory::DOCKER_PS_ARGS, QUERY_LIMIT)?)?
        } else {
            vec![]
        };
        Ok(Snapshot {
            distro,
            held: processes.held,
            inside_distro: processes.called_from_here,
            other_distros: running.into_iter().filter(|name| !self.is_ours(name)).collect(),
            containers,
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
            Action::StopContainer { .. } | Action::UnloadModel { .. } | Action::TerminateDistro { .. } => {
                Err("pausar e desligar ainda não funcionam nesta versão".into())
            }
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
