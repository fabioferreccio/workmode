//! O ambiente em um Linux instalado direto na máquina: Docker e Ollama, sem distro para ligar nem encerrar.

use crate::common::{self, COMPOSE_LIMIT, DOCKER_LIMIT, DOCKER_VERSION, DROP_CACHES, QUERY_LIMIT, SYNC_LIMIT, reason};
use crate::system::{Output, System};
use std::time::Duration;
use workmode_core::environment::inventory;
use workmode_core::memory::ranking::{self, Item, Resident};
use workmode_core::memory::reclaim::{Answer, Step};
use workmode_core::{
    Action, Container, Distro, Ended, Glance, Gpu, Loaded, Lock, Place, Profile, Program, Ranking, Server, Snapshot,
    Usage,
};
use workmode_core::{
    Activity, Environment, Launcher, MemoryProbe, MemoryReclaimer, Programs, Projects, Repositories, VirtualDisk,
};
use workmode_core::{Folder, Tool};

/// O systemd dá 90 s, por padrão, para um serviço ligar ou parar.
const SERVICE_LIMIT: Duration = Duration::from_secs(120);

const KEYBOARD: [&str; 9] = [
    "gdbus",
    "call",
    "--session",
    "--dest",
    "org.gnome.Mutter.IdleMonitor",
    "--object-path",
    "/org/gnome/Mutter/IdleMonitor/Core",
    "--method",
    "org.gnome.Mutter.IdleMonitor.GetIdletime",
];

const OLLAMA: &str = "ollama.service";
const NO_SERVICE: &str = "o Ollama foi aberto à mão, sem um serviço do systemd, e o Workmode não cuida dele";

/// Como cada um recebe a pasta e, depois dela, o que rodar. Os que falam com um processo já aberto não herdam a pasta de trabalho.
const TERMINALS: [(&str, &[&str], &str); 6] = [
    ("ptyxis", &["--new-window", "--working-directory={}"], "--"),
    ("gnome-terminal", &["--working-directory={}"], "--"),
    ("kgx", &["--working-directory={}"], "--"),
    ("konsole", &["--workdir", "{}"], "-e"),
    ("xfce4-terminal", &["--working-directory={}"], "-x"),
    ("xterm", &[], "-e"),
];

struct Service {
    /// Da conta, com "--user". Os outros são do sistema.
    user: bool,
    active: bool,
    enabled: bool,
}

pub struct Linux<S> {
    system: S,
    profile: Profile,
    /// A pessoa escolheu que o Workmode cuida do servidor do Ollama.
    managed: bool,
}

/// O kernel do WSL traz "microsoft" no nome. Lá, quem liga e desliga é o Workmode do Windows.
pub fn is_wsl(kernel: &str) -> bool {
    kernel.to_ascii_lowercase().contains("microsoft")
}

impl<S: System> Linux<S> {
    pub fn new(system: S, profile: &Profile) -> Self {
        Self { system, profile: profile.clone(), managed: false }
    }

    pub fn managing(self, managed: bool) -> Self {
        Self { managed, ..self }
    }

    /// O serviço da conta vem antes do serviço do sistema.
    fn ollama_service(&self) -> Result<Option<Service>, String> {
        for user in [true, false] {
            let scope: &[&str] = if user { &["systemctl", "--user"] } else { &["systemctl"] };
            let args = [scope, &["show", OLLAMA, "--property=LoadState,ActiveState,UnitFileState"]].concat();
            let output = self.exec(&args, QUERY_LIMIT)?;
            let text = String::from_utf8_lossy(&output.stdout);
            let is = |line: &str| text.lines().any(|other| other.trim() == line);
            if is("LoadState=loaded") {
                let active = is("ActiveState=active") || is("ActiveState=activating") || is("ActiveState=reloading");
                return Ok(Some(Service { user, active, enabled: is("UnitFileState=enabled") }));
            }
        }
        Ok(None)
    }

    /// O "-n" nunca pergunta a senha: sem a permissão já dada, desiste na hora e diz o que fazer.
    fn change_server(&self, verb: &str) -> Result<(), String> {
        let service = self.ollama_service()?.ok_or(NO_SERVICE)?;
        let scope: &[&str] = if service.user { &["systemctl", "--user"] } else { &["sudo", "-n", "systemctl"] };
        let output = self.exec(&[scope, &[verb, OLLAMA]].concat(), SERVICE_LIMIT)?;
        if output.code == 0 {
            return Ok(());
        }
        let why = reason(&output);
        if service.user || !(why.contains("password") || why.contains("senha")) {
            return Err(why);
        }
        Err(format!(
            "ele é um serviço do sistema, e isso exige a senha de administrador, que o Workmode não pede. Em um terminal: \
             sudo systemctl {verb} ollama"
        ))
    }

    fn exec(&self, args: &[&str], limit: Duration) -> Result<Output, String> {
        Ok(self.system.run(args[0], &args[1..], limit)?)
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

    /// Nome e KB de cada contêiner. Só com o Docker de pé.
    fn stats(&self) -> Result<Vec<(String, u64)>, String> {
        let text = self.text(&ranking::DOCKER_STATS_ARGS, QUERY_LIMIT)?;
        Ok(ranking::parse_stats(&text).ok_or("resposta inesperada do docker stats")?)
    }

    /// Aqui não há VM separando as coisas: o ambiente é o que o perfil declara, mais o Docker, o Ollama e os agentes.
    /// O serviço do perfil aparece com o nome que a pessoa deu a ele, e quem o para é o "off".
    fn residents(&self) -> Result<Vec<Resident>, String> {
        let me = common::user(&self.text(&["id", "-u"], QUERY_LIMIT)?)?;
        let all = ranking::parse_residents(&self.text(&ranking::PS_ARGS, QUERY_LIMIT)?, me)?;
        let named = |item: Resident| match self.profile_service(&item) {
            Some(name) => Resident { name, may_end: false, ..item },
            None => item,
        };
        Ok(all.into_iter().map(named).collect())
    }

    fn split(&self) -> Result<(Vec<Resident>, Vec<Resident>), String> {
        Ok(self.residents()?.into_iter().partition(|item| self.is_environment(item)))
    }

    fn heavy(&self) -> Result<Ranking, String> {
        let (ours, rest) = self.split()?;
        let cache_mb = ranking::cache_mb(&self.text(&["cat", "/proc/meminfo"], QUERY_LIMIT)?);
        let mut environment: Vec<_> = ours.into_iter().map(Item::from).collect();
        let mut computer: Vec<_> = rest.into_iter().map(Item::from).collect();
        let containers = self.containers()?;
        if !containers.is_empty() {
            let owned = |name: &str| containers.iter().any(|item| item.name == name && self.profile.owns(item));
            let (ours, rest): (Vec<_>, Vec<_>) = self.stats()?.into_iter().partition(|(name, _)| owned(name));
            environment.extend(ours.into_iter().map(Item::container));
            computer.extend(rest.into_iter().map(Item::container));
        }
        Ok(Ranking {
            environment: ranking::top(environment),
            cache_mb,
            computer: ranking::top(computer),
            problems: vec![],
        })
    }

    fn profile_service(&self, item: &Resident) -> Option<String> {
        item.service.clone().filter(|name| self.profile.lifecycle.user_services.contains(name))
    }

    fn is_environment(&self, item: &Resident) -> bool {
        item.agent
            || ["dockerd", "containerd", "containerd-shim", "ollama"].contains(&item.name.as_str())
            || self.profile_service(item).is_some()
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
        let services = &self.profile.lifecycle.user_services;
        let states = self.service_states(services)?;
        Ok(services.iter().zip(states).filter(|(_, state)| is_up(state)).map(|(name, _)| name.clone()).collect())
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

    /// O "-n" nunca pergunta a senha: sem a permissão já dada, desiste na hora.
    fn drop_caches(&self) -> Result<Answer, String> {
        self.text(&["sync"], SYNC_LIMIT)?;
        let done = self.exec(&[&["sudo", "-n"][..], &DROP_CACHES].concat(), QUERY_LIMIT);
        if done.is_ok_and(|output| output.code == 0) {
            return Ok(Answer::Done(1));
        }
        Ok(Answer::Skipped(
            "exige a senha de administrador, que o Workmode não pede. Não faz falta: o Linux já conta esse cache como \
             memória disponível e o devolve a quem precisar"
                .into(),
        ))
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

impl<S: System> Environment for Linux<S> {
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
            models: common::models(&self.system, self.profile.ollama.port)?,
            server: if self.managed { Some(common::answers(&self.system, self.profile.ollama.port)?) } else { None },
        })
    }

    fn server(&self) -> Result<Option<Server>, String> {
        let answers = common::answers(&self.system, self.profile.ollama.port)?;
        Ok(match (self.ollama_service()?, answers) {
            (Some(service), _) => Some(Server {
                running: service.active || answers,
                at_login: service.enabled,
                managed: self.managed,
                system_wide: !service.user,
                refusal: None,
            }),
            (None, true) => Some(Server { running: true, refusal: Some(NO_SERVICE.into()), ..Server::default() }),
            (None, false) => None,
        })
    }

    fn about_containers(&self) -> Vec<(String, String)> {
        if !self.docker_is_up().unwrap_or(false) {
            return vec![];
        }
        self.text(&inventory::DOCKER_ABOUT_ARGS, QUERY_LIMIT).map_or(vec![], |text| inventory::parse_about(&text))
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
            Action::UnloadModel { name } => common::unload(&self.system, self.profile.ollama.port, name),
            Action::StartServer => {
                self.change_server("start")?;
                common::wait_server(&self.system, self.profile.ollama.port, true)
            }
            Action::StopServer => {
                self.change_server("stop")?;
                common::wait_server(&self.system, self.profile.ollama.port, false)
            }
            Action::ServerAtLogin { on } => self.change_server(if *on { "enable" } else { "disable" }),
            Action::StartService { name } => self.service("start", name),
            Action::StopService { name } => self.service("stop", name),
            Action::HoldDistro { .. } | Action::TerminateDistro { .. } => {
                Err("não há distro para ligar nem encerrar no Linux nativo".into())
            }
        }
    }
}
impl<S: System> MemoryProbe for Linux<S> {
    fn measure(&self) -> Result<Usage, String> {
        let text = self.text(&["cat", "/proc/meminfo"], QUERY_LIMIT)?;
        let megabytes = |field| ranking::meminfo(&text, field).map(|kilobytes| kilobytes / 1024);
        let (available_mb, total_mb) = megabytes("MemAvailable")
            .zip(megabytes("MemTotal"))
            .ok_or("não foi possível medir a memória: resposta inesperada de /proc/meminfo")?;
        let kilobytes: u64 = if self.docker_is_up()? { self.stats()?.iter().map(|(_, used)| used).sum() } else { 0 };
        let containers_mb = kilobytes / 1024;
        Ok(Usage { available_mb, total_mb, containers_mb: Some(containers_mb), ..Usage::default() })
    }

    fn ranking(&self) -> Ranking {
        self.heavy().unwrap_or_else(|error| Ranking {
            problems: vec![format!("não foi possível ver quem mais ocupa memória: {error}")],
            ..Ranking::default()
        })
    }

    fn loaded(&self) -> Vec<Loaded> {
        common::loaded(&self.system, self.profile.ollama.port)
    }

    fn gpus(&self) -> Result<Vec<Gpu>, String> {
        common::gpus(&self.system)
    }

    fn measure_after_off(&self) -> Result<Usage, String> {
        self.measure()
    }
}
impl<S: System> MemoryReclaimer for Linux<S> {
    fn reclaim(&mut self, step: &Step) -> Result<Answer, String> {
        match step {
            Step::UnloadModel { name } => common::unload_idle(&self.system, self.profile.ollama.port, name),
            Step::DropCaches => self.drop_caches(),
            Step::TrimApps => Err("só existe no Windows".into()),
        }
    }
}
impl<S: System> Programs for Linux<S> {
    fn programs(&self) -> Result<Vec<Program>, String> {
        let (ours, rest) = self.split()?;
        let mut all = ranking::programs(ours.into_iter().map(Item::from), Place::Environment);
        all.extend(ranking::programs(rest.into_iter().map(Item::from), Place::Computer));
        Ok(all)
    }

    fn end(&mut self, place: Place, name: &str) -> Result<Ended, String> {
        let find = || {
            let (ours, rest) = self.split()?;
            let all = if place == Place::Environment { ours } else { rest };
            Ok(all.into_iter().filter(|item| item.may_end && item.name.eq_ignore_ascii_case(name)).collect())
        };
        common::end(&self.system, find, |args, limit| self.exec(args, limit))
    }
}
impl<S: System> Activity for Linux<S> {
    /// Só o GNOME responde.
    fn keyboard_idle(&self) -> Result<Duration, String> {
        let text = self.text(&KEYBOARD, QUERY_LIMIT).map_err(|_| "só dá para saber isso no GNOME")?;
        let number = text.trim().trim_start_matches("(uint64 ").trim_end_matches(",)");
        number.parse().map(Duration::from_millis).map_err(|_| "resposta inesperada do GNOME".into())
    }

    /// Aqui os contêineres não têm uma VM só deles: qualquer programa trabalhando conta como uso, e é o lado seguro.
    fn processor_used(&self) -> Result<Duration, String> {
        let text = self.text(&["cat", "/proc/stat"], QUERY_LIMIT)?;
        let line = text.lines().next().and_then(|line| line.strip_prefix("cpu ")).unwrap_or_default();
        let ticks: Vec<u64> = line.split_whitespace().filter_map(|word| word.parse().ok()).collect();
        // usuário, prioridade baixa, sistema, parado, esperando o disco, interrupções (2) e outra VM
        let [user, nice, system, _, _, hard, soft, stolen, ..] = ticks[..] else {
            return Err("resposta inesperada de /proc/stat".into());
        };
        // O Linux sempre conta aqui em centésimos de segundo
        Ok(Duration::from_millis((user + nice + system + hard + soft + stolen) * 10))
    }
}
impl<S: System> VirtualDisk for Linux<S> {}
impl<S: System> Launcher for Linux<S> {
    /// O terminal padrão do sistema e, sem um definido, o primeiro que existir.
    fn open(&self, folder: &Folder, tool: Tool) -> Result<(), String> {
        let locate = ["-c", common::LOCATE, "sh", &tool.to_string(), folder.path()];
        let folder = common::located(&self.system.run("sh", &locate, QUERY_LIMIT)?, tool)?;
        let chosen = self.text(&["readlink", "-f", "/usr/bin/x-terminal-emulator"], QUERY_LIMIT).unwrap_or_default();
        let chosen = chosen.trim();
        let name = chosen.rsplit('/').next().unwrap_or_default().trim_end_matches(".wrapper");
        let known = TERMINALS.iter().find(|(terminal, ..)| *terminal == name);
        // Um que não está na lista recebe só a pasta de trabalho. O Debian exige o "-e" de todo terminal padrão
        let first = known.copied().or((!chosen.is_empty()).then_some((chosen, &[][..], "-e")));
        let command = common::command(tool);
        for (terminal, args, run) in first.into_iter().chain(TERMINALS) {
            let mut args: Vec<_> = args.iter().map(|arg| arg.replace("{}", &folder)).collect();
            if !command.is_empty() {
                args.extend([run].iter().chain(command).map(|arg| arg.to_string()));
            }
            let args: Vec<_> = args.iter().map(String::as_str).collect();
            if self.system.launch(terminal, &args, Some(&folder), false).is_ok() {
                return Ok(());
            }
        }
        Err("nenhum terminal conhecido abriu. Instale um, como o gnome-terminal".into())
    }
}

impl<S: System> Repositories for Linux<S> {
    fn repositories(&self) -> Result<Projects, String> {
        common::projects(&self.system.run("sh", &["-c", common::LIST, "sh", common::READ], common::PROJECTS_LIMIT)?)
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

#[cfg(test)]
#[path = "linux_tests.rs"]
mod tests;
