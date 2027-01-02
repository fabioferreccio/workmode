use crate::{Distro, Profile, Snapshot};
use serde::Serialize;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Command {
    On,
    Pause,
    Off,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Action {
    /// Liga a distro, se preciso, e a mantém ligada sem terminal aberto.
    HoldDistro {
        distro: String,
    },
    WaitDocker,
    ComposeUp {
        file: String,
    },
    StopContainer {
        name: String,
        timeout_seconds: u32,
    },
    UnloadModel {
        name: String,
    },
    /// Serviço do systemd da própria conta, nunca do sistema.
    StartService {
        name: String,
    },
    StopService {
        name: String,
    },
    /// O servidor do Ollama, que fica fora da distro.
    StartServer,
    StopServer,
    ServerAtLogin {
        on: bool,
    },
    /// Encerra só esta distro. Não existe ação para encerrar o WSL inteiro.
    TerminateDistro {
        distro: String,
    },
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::HoldDistro { distro } => write!(f, "ligar a distro {distro} e mantê-la ligada"),
            Self::WaitDocker => write!(f, "esperar o Docker responder"),
            Self::ComposeUp { file } => write!(f, "subir os serviços de {file}"),
            Self::StopContainer { name, timeout_seconds } => {
                write!(f, "parar o contêiner {name} (prazo de {timeout_seconds} s)")
            }
            Self::UnloadModel { name } => write!(f, "descarregar o modelo {name} do Ollama"),
            Self::StartService { name } => write!(f, "ligar o serviço {name} da sua conta"),
            Self::StopService { name } => write!(f, "parar o serviço {name} da sua conta"),
            Self::StartServer => write!(f, "ligar o servidor do Ollama"),
            Self::StopServer => write!(f, "parar o servidor do Ollama"),
            Self::ServerAtLogin { on: true } => write!(f, "fazer o Ollama iniciar com o sistema"),
            Self::ServerAtLogin { on: false } => write!(f, "desativar o início automático do Ollama"),
            Self::TerminateDistro { distro } => write!(f, "encerrar a distro {distro}"),
        }
    }
}

/// O que será feito. A simulação mostra esta lista e a execução percorre a mesma.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub actions: Vec<Action>,
    pub warnings: Vec<String>,
    pub needs_confirmation: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    InsideDistro { distro: String },
    DistroMissing { distro: String },
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::InsideDistro { distro } => write!(
                f,
                "o comando está rodando dentro da distro {distro} e encerraria a si mesmo no meio do processo; rode-o no Windows"
            ),
            Self::DistroMissing { distro } => {
                write!(f, "a distro {distro} não está instalada; rode antes o setup")
            }
        }
    }
}

pub fn plan(command: Command, now: &Snapshot, profile: &Profile) -> Result<Plan, Refusal> {
    let distro = profile.distro().to_string();
    let mut actions = Vec::new();
    let mut warnings = Vec::new();

    if command == Command::On {
        if now.distro == Distro::Missing {
            return Err(Refusal::DistroMissing { distro });
        }
        if now.distro != Distro::Native && (now.distro != Distro::Running || !now.held) {
            actions.push(Action::HoldDistro { distro });
        }
        // Repetir o "compose up" não muda o que já está de pé, e recupera serviço que caiu.
        if !profile.lifecycle.compose_files.is_empty() {
            actions.push(Action::WaitDocker);
        }
        for file in &profile.lifecycle.compose_files {
            actions.push(Action::ComposeUp { file: file.clone() });
        }
        // Depois dos contêineres, porque podem depender de um banco que está neles
        if now.distro == Distro::Native {
            let stopped = profile.lifecycle.user_services.iter().filter(|name| !now.services.contains(name));
            actions.extend(stopped.map(|name| Action::StartService { name: name.clone() }));
        }
        // Por último: se ele falhar, o resto do ambiente já está de pé
        if now.server == Some(false) {
            actions.push(Action::StartServer);
        }
        return Ok(Plan { actions, warnings, needs_confirmation: false });
    }

    if command == Command::Off && now.inside_distro {
        return Err(Refusal::InsideDistro { distro });
    }
    // No Linux, o Docker é da máquina toda: o que não é do perfil continua como está (decisão 0015)
    let native = now.distro == Distro::Native;
    let (ours, others): (Vec<_>, Vec<_>) = now.containers.iter().partition(|c| !native || profile.owns(c));
    if !others.is_empty() {
        warnings.push(format!(
            "nada muda em {} fora dos serviços do perfil",
            count(others.len(), "contêiner", "contêineres")
        ));
    }
    // Na ordem contrária à do "on". O "pause" não mexe neles (decisão 0016)
    if native && command == Command::Off {
        actions.extend(now.services.iter().rev().map(|name| Action::StopService { name: name.clone() }));
    }
    for container in ours {
        actions.push(Action::StopContainer {
            name: container.name.clone(),
            timeout_seconds: profile.lifecycle.stop_timeout_seconds,
        });
        if !profile.owns(container) {
            warnings.push(format!(
                "o contêiner {} não está nos serviços do perfil: o \"on\" não vai religá-lo",
                container.name
            ));
        }
    }
    for name in &now.models {
        actions.push(Action::UnloadModel { name: name.clone() });
    }
    // O "pause" o deixa ligado: sem modelo carregado, ele quase não ocupa memória
    if command == Command::Off && now.server == Some(true) {
        actions.push(Action::StopServer);
    }
    if command == Command::Off && now.distro == Distro::Running {
        actions.push(Action::TerminateDistro { distro: distro.clone() });
        warnings.push(format!(
            "tudo o que estiver aberto na distro {distro} será encerrado, inclusive uso pessoal; o que não foi salvo se perde"
        ));
        if !now.other_distros.is_empty() {
            warnings.push(format!(
                "outra distro está ligada ({}): a memória não voltará por completo",
                now.other_distros.join(", ")
            ));
        }
    }
    let needs_confirmation = command == Command::Off && !actions.is_empty();
    Ok(Plan { actions, warnings, needs_confirmation })
}

pub(crate) fn count(number: usize, one: &str, many: &str) -> String {
    format!("{number} {}", if number == 1 { one } else { many })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Container, State, Usage};

    fn profile(files: &[&str]) -> Profile {
        let mut profile = Profile::example();
        profile.lifecycle.compose_files = files.iter().map(|f| f.to_string()).collect();
        profile
    }
    fn snapshot(distro: Distro) -> Snapshot {
        Snapshot {
            distro,
            held: false,
            inside_distro: false,
            other_distros: vec![],
            containers: vec![],
            sessions: vec![],
            services: vec![],
            models: vec![],
            server: None,
        }
    }
    fn busy() -> Snapshot {
        Snapshot {
            held: true,
            containers: vec![
                Container { name: "db".into(), compose_file: Some("/a.yaml".into()) },
                Container { name: "avulso".into(), compose_file: None },
            ],
            models: vec!["bge-m3:latest".into()],
            ..snapshot(Distro::Running)
        }
    }
    fn stop(name: &str) -> Action {
        Action::StopContainer { name: name.into(), timeout_seconds: 30 }
    }
    fn terminate() -> Action {
        Action::TerminateDistro { distro: "Ubuntu".into() }
    }

    #[test]
    fn on_liga_espera_o_docker_e_sobe_os_servicos_na_ordem() {
        let plan = plan(Command::On, &snapshot(Distro::Stopped), &profile(&["/a.yaml", "/b.yaml"])).unwrap();
        assert_eq!(
            plan.actions,
            [
                Action::HoldDistro { distro: "Ubuntu".into() },
                Action::WaitDocker,
                Action::ComposeUp { file: "/a.yaml".into() },
                Action::ComposeUp { file: "/b.yaml".into() },
            ]
        );
        assert!(!plan.needs_confirmation);
    }
    #[test]
    fn on_mantem_ligada_a_distro_que_so_estava_com_um_terminal() {
        let mut now = snapshot(Distro::Running);
        assert_eq!(plan(Command::On, &now, &profile(&[])).unwrap().actions.len(), 1);
        now.held = true;
        assert!(plan(Command::On, &now, &profile(&[])).unwrap().actions.is_empty());
    }
    #[test]
    fn servidor_do_ollama_so_acompanha_o_ambiente_quando_o_workmode_cuida_dele() {
        let servers = |command, server| {
            let plan = plan(command, &Snapshot { server, ..busy() }, &profile(&["/a.yaml"])).unwrap();
            plan.actions
                .into_iter()
                .filter(|a| matches!(a, Action::StartServer | Action::StopServer))
                .collect::<Vec<_>>()
        };
        for command in [Command::On, Command::Pause, Command::Off] {
            assert!(servers(command, None).is_empty(), "sem a escolha da pessoa, nada muda");
        }
        assert_eq!(servers(Command::On, Some(false)), [Action::StartServer]);
        assert!(servers(Command::On, Some(true)).is_empty() && servers(Command::Pause, Some(true)).is_empty());
        assert_eq!(servers(Command::Off, Some(true)), [Action::StopServer]);
        assert!(servers(Command::Off, Some(false)).is_empty());
    }
    #[test]
    fn on_sem_distro_e_recusado() {
        let refusal = plan(Command::On, &snapshot(Distro::Missing), &profile(&[])).unwrap_err();
        assert_eq!(refusal, Refusal::DistroMissing { distro: "Ubuntu".into() });
    }
    #[test]
    fn pause_nao_encerra_a_distro_nem_pede_confirmacao() {
        let plan = plan(Command::Pause, &busy(), &profile(&["/a.yaml"])).unwrap();
        assert_eq!(plan.actions, [stop("db"), stop("avulso"), Action::UnloadModel { name: "bge-m3:latest".into() }]);
        assert!(!plan.needs_confirmation);
    }
    #[test]
    fn off_para_os_conteineres_antes_de_encerrar_a_distro() {
        let plan = plan(Command::Off, &busy(), &profile(&["/a.yaml"])).unwrap();
        assert_eq!(
            plan.actions,
            [stop("db"), stop("avulso"), Action::UnloadModel { name: "bge-m3:latest".into() }, terminate()]
        );
        assert!(plan.needs_confirmation);
    }
    #[test]
    fn off_usa_a_distro_e_o_prazo_do_perfil() {
        let mut profile = profile(&[]);
        profile.wsl.as_mut().unwrap().distro = "Outra".into();
        profile.lifecycle.stop_timeout_seconds = 5;
        let plan = plan(Command::Off, &busy(), &profile).unwrap();
        assert_eq!(plan.actions[0], Action::StopContainer { name: "db".into(), timeout_seconds: 5 });
        assert_eq!(plan.actions.last(), Some(&Action::TerminateDistro { distro: "Outra".into() }));
    }
    #[test]
    fn avisa_sobre_conteiner_que_o_on_nao_religa() {
        let warnings = plan(Command::Pause, &busy(), &profile(&["/a.yaml"])).unwrap().warnings;
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("avulso"));
    }
    #[test]
    fn off_avisa_sobre_uso_pessoal_e_so_cita_outra_distro_se_houver() {
        let mut now = snapshot(Distro::Running);
        let text = plan(Command::Off, &now, &profile(&[])).unwrap().warnings.join("\n");
        assert!(text.contains("uso pessoal") && !text.contains("outra distro"));
        now.other_distros = vec!["Debian".into()];
        let text = plan(Command::Off, &now, &profile(&[])).unwrap().warnings.join("\n");
        assert!(text.contains("outra distro está ligada (Debian)"));
    }
    #[test]
    fn off_de_dentro_da_distro_e_recusado_mas_pause_nao() {
        let now = Snapshot { inside_distro: true, ..busy() };
        let refusal = plan(Command::Off, &now, &profile(&[])).unwrap_err();
        assert_eq!(refusal, Refusal::InsideDistro { distro: "Ubuntu".into() });
        assert!(plan(Command::Pause, &now, &profile(&[])).is_ok());
    }
    #[test]
    fn off_com_tudo_parado_nao_faz_nada_mas_libera_modelo_carregado() {
        let mut now = snapshot(Distro::Stopped);
        let nothing = plan(Command::Off, &now, &profile(&[])).unwrap();
        assert!(nothing.actions.is_empty() && !nothing.needs_confirmation);
        now.models = vec!["m:1".into()];
        assert_eq!(
            plan(Command::Off, &now, &profile(&[])).unwrap().actions,
            [Action::UnloadModel { name: "m:1".into() }]
        );
    }
    #[test]
    fn no_linux_on_sobe_os_servicos_sem_falar_em_distro() {
        let plan = |files: &[&str]| plan(Command::On, &snapshot(Distro::Native), &profile(files)).unwrap();
        assert_eq!(plan(&["/a.yaml"]).actions, [Action::WaitDocker, Action::ComposeUp { file: "/a.yaml".into() }]);
        assert!(plan(&[]).actions.is_empty());
    }
    #[test]
    fn no_linux_pause_e_off_param_so_o_que_e_do_perfil() {
        let now = Snapshot { distro: Distro::Native, held: false, ..busy() };
        for command in [Command::Pause, Command::Off] {
            let plan = plan(command, &now, &profile(&["/a.yaml"])).unwrap();
            assert_eq!(plan.actions, [stop("db"), Action::UnloadModel { name: "bge-m3:latest".into() }]);
            assert_eq!(plan.warnings, ["nada muda em 1 contêiner fora dos serviços do perfil"]);
            assert_eq!(plan.needs_confirmation, command == Command::Off);
        }
        let idle = plan(Command::Off, &snapshot(Distro::Native), &profile(&["/a.yaml"])).unwrap();
        assert!(idle.actions.is_empty() && !idle.needs_confirmation);
    }
    #[test]
    fn servicos_da_conta_ligam_por_ultimo_param_primeiro_e_o_pause_nao_mexe() {
        let mut profile = profile(&["/a.yaml"]);
        profile.lifecycle.user_services = vec!["x.service".into(), "y.service".into()];
        let start = |name: &str| Action::StartService { name: name.into() };
        let stopping = |name: &str| Action::StopService { name: name.into() };
        let on = |now: &Snapshot| plan(Command::On, now, &profile).unwrap().actions;
        let mut now = snapshot(Distro::Native);
        let up = Action::ComposeUp { file: "/a.yaml".into() };
        assert_eq!(on(&now), [Action::WaitDocker, up.clone(), start("x.service"), start("y.service")]);
        now.services = vec!["x.service".into()];
        assert_eq!(on(&now), [Action::WaitDocker, up, start("y.service")]);

        now.services.push("y.service".into());
        now.containers = busy().containers;
        assert_eq!(plan(Command::Pause, &now, &profile).unwrap().actions, [stop("db")]);
        let off = plan(Command::Off, &now, &profile).unwrap();
        assert_eq!(off.actions, [stopping("y.service"), stopping("x.service"), stop("db")]);
        assert!(off.needs_confirmation);

        for (command, now) in [(Command::On, snapshot(Distro::Stopped)), (Command::Off, busy())] {
            let text = format!("{:?}", plan(command, &now, &profile).unwrap().actions);
            assert!(!text.contains("Service"), "o Windows ignora o campo: {text}");
        }
    }
    #[test]
    fn no_linux_o_perfil_nao_precisa_da_secao_wsl() {
        let mut profile = profile(&["/a.yaml"]);
        profile.wsl = None;
        let now = Snapshot { distro: Distro::Native, ..busy() };
        for command in [Command::On, Command::Pause, Command::Off] {
            assert!(plan(command, &now, &profile).is_ok());
        }
        assert_eq!((now.state(&profile), snapshot(Distro::Native).state(&profile)), (State::On, State::Off));
    }
    #[test]
    fn estado_vem_da_distro_e_dos_servicos() {
        let with = profile(&["/a.yaml"]);
        assert_eq!(snapshot(Distro::Stopped).state(&with), State::Off);
        assert_eq!(snapshot(Distro::Missing).state(&with), State::Off);
        assert_eq!(busy().state(&with), State::On);
        assert_eq!(snapshot(Distro::Running).state(&with), State::Paused);
        assert_eq!(snapshot(Distro::Running).state(&profile(&[])), State::On);
    }
    #[test]
    fn memoria_recuperada_pode_ser_negativa() {
        let usage = |available_mb| Usage { available_mb, ..Usage::default() };
        assert_eq!(usage(8000).gained_mb(&usage(10500)), 2500);
        assert_eq!(usage(8000).gained_mb(&usage(7900)), -100);
    }
}
