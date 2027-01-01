//! O ambiente em um Linux instalado direto na máquina: Docker e Ollama, sem distro para ligar nem encerrar.

use crate::common::{self, COMPOSE_LIMIT, DOCKER_LIMIT, DOCKER_VERSION, QUERY_LIMIT, reason};
use crate::system::{Output, System};
use std::time::Duration;
use workmode_core::inventory;
use workmode_core::{Action, Container, Distro, Glance, Lock, Platform, Profile, Snapshot, Usage};

/// "125.4MiB / 7.6GiB" por contêiner.
const DOCKER_STATS: [&str; 5] = ["docker", "stats", "--no-stream", "--format", "{{.MemUsage}}"];

/// O systemd dá 90 s, por padrão, para um serviço ligar ou parar.
const SERVICE_LIMIT: Duration = Duration::from_secs(120);

pub struct Linux<S> {
    system: S,
    services: Vec<String>,
    ollama_port: u16,
}

/// O kernel do WSL traz "microsoft" no nome. Lá, quem liga e desliga é o Workmode do Windows.
pub fn is_wsl(kernel: &str) -> bool {
    kernel.to_ascii_lowercase().contains("microsoft")
}

impl<S: System> Linux<S> {
    pub fn new(system: S, profile: &Profile) -> Self {
        Self { system, services: profile.lifecycle.user_services.clone(), ollama_port: profile.ollama.port }
    }

    fn exec(&self, args: &[&str], limit: Duration) -> Result<Output, String> {
        self.system.run(args[0], &args[1..], limit)
    }

    fn text(&self, args: &[&str], limit: Duration) -> Result<String, String> {
        let output = self.exec(args, limit)?;
        if output.code != 0 {
            return Err(format!("o {} falhou: {}", args[0], explain(&output)));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    /// Com o Docker parado, chamá-lo o ligaria: o systemd o inicia para responder.
    fn docker_is_up(&self) -> Result<bool, String> {
        Ok(inventory::parse_processes(&self.text(&inventory::PS_ARGS, QUERY_LIMIT)?)?.docker)
    }

    fn containers(&self) -> Result<Vec<Container>, String> {
        if !self.docker_is_up()? {
            return Ok(vec![]);
        }
        inventory::parse_containers(&self.text(&inventory::DOCKER_PS_ARGS, QUERY_LIMIT)?)
    }

    /// O estado de cada serviço, na ordem pedida. O código de saída só diz se algum está parado.
    fn service_states(&self, names: &[String]) -> Result<Vec<String>, String> {
        if names.is_empty() {
            return Ok(vec![]);
        }
        let mut args = vec!["systemctl", "--user", "is-active"];
        args.extend(names.iter().map(String::as_str));
        let output = self.exec(&args, QUERY_LIMIT)?;
        let states: Vec<_> = String::from_utf8_lossy(&output.stdout).lines().map(|line| line.trim().into()).collect();
        // Sem resposta para todos, o "off" deixaria um deles rodando sem avisar
        if states.len() != names.len() {
            return Err(format!("não foi possível consultar os serviços da sua conta: {}", reason(&output)));
        }
        Ok(states)
    }

    fn active_services(&self) -> Result<Vec<String>, String> {
        let states = self.service_states(&self.services)?;
        Ok(self.services.iter().zip(states).filter(|(_, state)| is_up(state)).map(|(name, _)| name.clone()).collect())
    }

    /// Só com "--user": o gerenciador da conta não alcança serviço do sistema nem pede senha.
    fn service(&self, verb: &str, name: &str) -> Result<(), String> {
        let output = self.exec(&["systemctl", "--user", verb, name], SERVICE_LIMIT)?;
        let hint = format!("veja o motivo com \"journalctl --user -u {name}\"");
        if output.code != 0 {
            return Err(format!("{}; {hint}", reason(&output)));
        }
        let state = self.service_states(&[name.to_string()])?.remove(0);
        match verb {
            "start" if state == "failed" => Err(format!("ele ligou e caiu; {hint}")),
            "stop" if is_up(&state) => Err(format!("ele continua rodando; {hint}")),
            // Serviço que faz uma tarefa e termina fica parado depois de ligar, e está certo
            _ => Ok(()),
        }
    }

    fn wait_docker(&self) -> Result<(), String> {
        let version = || self.exec(&DOCKER_VERSION, QUERY_LIMIT);
        // Sem o programa ou sem permissão, esperar não resolve
        let first = version()?;
        if first.code == NOT_FOUND || denied(&first) {
            return Err(explain(&first));
        }
        common::wait(&self.system, "o Docker não ficou pronto", DOCKER_LIMIT, || {
            let output = version()?;
            if output.code == 0 { Ok(true) } else { Err(explain(&output)) }
        })
    }
}

impl<S: System> Platform for Linux<S> {
    fn glance(&self) -> Result<Glance, String> {
        Ok(Glance { distro: Distro::Native, other_distros: vec![] })
    }

    fn query(&self) -> Result<Snapshot, String> {
        Ok(Snapshot {
            distro: Distro::Native,
            held: false,
            inside_distro: false,
            other_distros: vec![],
            containers: self.containers()?,
            // Nada disso é encerrado aqui: listar só exporia o que está aberto e faria o "off" recusar por uma aba nova
            sessions: vec![],
            services: self.active_services()?,
            models: common::models(&self.system, self.ollama_port)?,
        })
    }

    fn measure(&self) -> Result<Usage, String> {
        let text = self.text(&["cat", "/proc/meminfo"], QUERY_LIMIT)?;
        let (available_mb, total_mb) = parse_meminfo(&text, "MemAvailable:")
            .zip(parse_meminfo(&text, "MemTotal:"))
            .ok_or("não foi possível medir a memória: resposta inesperada de /proc/meminfo")?;
        let containers_mb = if self.docker_is_up()? {
            parse_stats(&self.text(&DOCKER_STATS, QUERY_LIMIT)?).ok_or("resposta inesperada do docker stats")?
        } else {
            0
        };
        Ok(Usage { available_mb, total_mb, containers_mb: Some(containers_mb), ..Usage::default() })
    }

    fn model_sizes(&self) -> Vec<(String, u64)> {
        common::model_sizes(&self.system, self.ollama_port)
    }

    fn measure_after_off(&self) -> Result<Usage, String> {
        self.measure()
    }

    fn lock(&self) -> Result<Lock, String> {
        self.system.lock()
    }

    fn execute(&mut self, action: &Action) -> Result<(), String> {
        match action {
            Action::WaitDocker => self.wait_docker(),
            Action::ComposeUp { file } => {
                self.text(&["docker", "compose", "-f", file, "up", "-d"], COMPOSE_LIMIT).map(|_| ())
            }
            Action::StopContainer { name, timeout_seconds } => {
                common::stop(name, *timeout_seconds, |args, limit| self.exec(args, limit))
            }
            Action::UnloadModel { name } => common::unload(&self.system, self.ollama_port, name),
            Action::StartService { name } => self.service("start", name),
            Action::StopService { name } => self.service("stop", name),
            Action::HoldDistro { .. } | Action::TerminateDistro { .. } => {
                Err("não há distro para ligar nem encerrar no Linux nativo".into())
            }
        }
    }
}

/// O `timeout` sai com este código quando o programa não existe.
const NOT_FOUND: i32 = 127;

/// Ligando, recarregando e parando contam como de pé.
fn is_up(state: &str) -> bool {
    !["inactive", "failed", "unknown"].contains(&state)
}

fn denied(output: &Output) -> bool {
    String::from_utf8_lossy(&output.stderr).to_ascii_lowercase().contains("permission denied")
}

pub const NO_DOCKER: &str =
    "o Docker não está instalado, e o Workmode não o instala; veja https://docs.docker.com/engine/install/ubuntu/";

/// Os dois tropeços comuns de quem acabou de instalar viram uma instrução.
pub fn explain(output: &Output) -> String {
    if output.code == NOT_FOUND {
        NO_DOCKER.into()
    } else if denied(output) {
        "sua conta não tem acesso ao Docker; quem administra a máquina decide se a inclui no grupo docker, que equivale a \
         dar acesso de administrador"
            .into()
    } else {
        reason(output)
    }
}

fn parse_meminfo(meminfo: &str, field: &str) -> Option<u64> {
    let line = meminfo.lines().find_map(|line| line.strip_prefix(field))?;
    let kilobytes: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    Some(kilobytes / 1024)
}

/// Soma a saída de [`DOCKER_STATS`], em MB.
fn parse_stats(output: &str) -> Option<u64> {
    let mut total = 0.0;
    for line in output.lines().filter(|line| !line.trim().is_empty()) {
        let used = line.split('/').next()?.trim();
        // Contêiner que parou durante a medida
        if used == "--" {
            continue;
        }
        let (number, unit) = used.split_at(used.find(|c: char| c.is_ascii_alphabetic())?);
        let factor = match unit {
            "B" => 1.0 / 1024.0 / 1024.0,
            "KiB" => 1.0 / 1024.0,
            "MiB" => 1.0,
            "GiB" => 1024.0,
            "TiB" => 1024.0 * 1024.0,
            _ => return None,
        };
        total += number.trim().parse::<f64>().ok()? * factor;
    }
    Some(total.round() as u64)
}

#[cfg(test)]
#[path = "linux_tests.rs"]
mod tests;
