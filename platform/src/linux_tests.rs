//! A plataforma do Linux contra um Docker e um Ollama falsos e, no fim, contra um Docker de verdade.

use super::*;
use crate::system::Trouble;
use std::cell::RefCell;
use std::rc::Rc;
use workmode_core::Platform;
use workmode_core::memory::reclaim::{self, Status};
use workmode_core::{Command, Consent, Finish, Prepared, State, Vram, Watch, environment::ollama, text};

const FILE: &str = "/srv/compose.yaml";
const MODEL: &str = r#"{"models":[{"name":"bge-m3:latest","size":1}]}"#;
const DOWN: &str = "1 0 ? /sbin/init\n8 7 pts/0 -bash\n9 8 pts/0 nvim\n";

struct Machine {
    /// O serviço do Docker está rodando.
    docker: bool,
    /// Quando ele passa a responder.
    docker_at: Duration,
    /// Resposta de erro do Docker: código e texto.
    refuses: Option<(i32, &'static str)>,
    containers: String,
    ollama: Option<String>,
    /// Contêiner que ignora o pedido de parar.
    stubborn: &'static str,
    /// Serviços da conta ativos.
    services: Vec<String>,
    /// Serviço que liga e cai, ou que não para.
    broken: &'static str,
    /// O gerenciador da conta não responde.
    no_manager: bool,
    /// O pedido de número N, a contar de 0, e todos depois dele falham: o Workmode "caiu" ali.
    dies_at: usize,
    /// A conta pode usar o sudo sem digitar a senha.
    sudo: bool,
    /// Modelo que está no meio de uma resposta.
    answering: bool,
    terminals: Vec<&'static str>,
    default_terminal: &'static str,
    /// O Ollama como serviço: da conta (`true`) ou do sistema, e se inicia sozinho.
    unit: Option<(bool, bool)>,
    calls: Vec<String>,
    clock: Duration,
}

impl Machine {
    fn unit(&self, user: bool) -> &'static str {
        match (self.unit, self.ollama.is_some()) {
            (Some((at, true)), true) if at == user => "LoadState=loaded\nActiveState=active\nUnitFileState=enabled\n",
            (Some((at, true)), false) if at == user => {
                "LoadState=loaded\nActiveState=inactive\nUnitFileState=enabled\n"
            }
            (Some((at, false)), true) if at == user => "LoadState=loaded\nActiveState=active\nUnitFileState=disabled\n",
            (Some((at, false)), false) if at == user => {
                "LoadState=loaded\nActiveState=inactive\nUnitFileState=disabled\n"
            }
            _ => "LoadState=not-found\nActiveState=inactive\nUnitFileState=\n",
        }
    }
    fn change(&mut self, verb: &str) {
        let unit = self.unit.as_mut().unwrap();
        match verb {
            "start" => self.ollama = Some(r#"{"models":[]}"#.into()),
            "stop" => self.ollama = None,
            _ => unit.1 = verb == "enable",
        }
    }
}

#[derive(Clone)]
struct Fake(Rc<RefCell<Machine>>);

/// Como o `ps` mostra: o grupo com 200 colunas, e o nome, com 20.
fn residents() -> String {
    [
        (900, "0::/user.slice/app.slice/api.service", "node", "node /srv/segredo.js"),
        (700, "0::/user.slice/x", "claude", "claude --resume segredo"),
        (500, "0::/user.slice/x", "firefox", "/usr/lib/firefox/firefox https://segredo"),
        (300, "0::/system.slice/docker.service", "dockerd", "/usr/bin/dockerd -H fd://"),
        (100, "0::/system.slice/cron.service", "cron", "/usr/sbin/cron -f"),
    ]
    .map(|(mb, group, name, args)| {
        format!("{mb} 1 {} {} {group:<200} {name:<20} {args}\n", if mb > 300 { 1000 } else { 0 }, mb * 1024)
    })
    .concat()
}

impl System for Fake {
    fn run(&self, program: &str, args: &[&str], _: Duration) -> Result<Output, Trouble> {
        let mut machine = self.0.borrow_mut();
        machine.calls.push(format!("{program} {}", args.join(" ")));
        if machine.calls.len() > machine.dies_at {
            return Err(Trouble::Other("queda forcada".into()));
        }
        let ok = |text: &str| Ok(Output { stdout: text.into(), ..Output::default() });
        let command = [&[program], args].concat();
        if command.contains(&"docker") {
            if let Some((code, text)) = machine.refuses {
                return Ok(Output { code, stderr: text.into(), ..Output::default() });
            }
            machine.docker = true; // é o que o systemd faz quando alguém chama o Docker
        }
        match command[..] {
            ["ps", .., columns] if columns.contains("rss") => ok(&residents()),
            ["ps", ..] if machine.docker => ok(&format!("{DOWN}5 1 ? /usr/bin/dockerd -H fd://\n")),
            ["ps", ..] => ok(DOWN),
            ["id", "-u"] => ok("1000\n"),
            ["kill", "-TERM", "--", ..] => ok(""), // este não atende ao pedido
            ["gdbus", ..] => ok("(uint64 61500,)\n"),
            ["cat", "/proc/stat"] => ok("cpu  100 20 30 99999 5 1 2 3 0 0\ncpu0 1 1 1 1 1 1 1 1 0 0\n"),
            ["nvidia-smi", ..] => Err(Trouble::NotOpened("não existe".into())),
            ["cat", "/proc/meminfo"] => ok(
                "MemTotal:  16000000 kB\nMemAvailable:  9216000 kB\nBuffers: 0 kB\nCached: 2048000 kB\nSReclaimable: 0 kB\nShmem: 1024000 kB\n",
            ),
            ["docker", "stats", ..] => {
                ok("servico|1.5GiB / 15GiB\nmini|512KiB / 15GiB\nsumiu|-- / --\navulso|100.5MiB / 15GiB\n")
            }
            ["docker", "ps", ..] => ok(&machine.containers),
            ["timeout", "10", "docker", "version", ..] if machine.clock < machine.docker_at => {
                Ok(Output { code: 1, stderr: b"Cannot connect to the Docker daemon".to_vec(), ..Output::default() })
            }
            ["timeout", "10", "docker", "version", ..] => ok("29.10.2"),
            ["timeout", _, "docker", "stop", "-t", "-1", name] if name == machine.stubborn => {
                Ok(Output { code: 124, ..Output::default() })
            }
            ["timeout", _, "docker", "stop", "-t", "-1", name] => {
                let prefix = format!("{name}|");
                let left = machine.containers.lines().filter(|line| !line.starts_with(&prefix));
                machine.containers = left.map(|line| format!("{line}\n")).collect();
                ok("")
            }
            ["docker", "compose", "-f", file, "up", "-d"] => {
                let line = format!("servico|{file}\n");
                if !machine.containers.contains(&line) {
                    machine.containers.push_str(&line);
                }
                ok("")
            }
            ["sh", "-c", common::LOCATE, "sh", "lazygit", "sem/lazygit"] => Ok(Output { code: 4, ..Output::default() }),
            ["sh", "-c", common::LOCATE, "sh", _, ""] => ok("/casa/projetos\n"),
            ["sh", "-c", common::LOCATE, "sh", _, folder] => ok(&format!("/casa/{folder}\n")),
            ["readlink", ..] => ok(machine.default_terminal),
            ["systemctl", "--user", "show", OLLAMA, _] => ok(machine.unit(true)),
            ["systemctl", "show", OLLAMA, _] => ok(machine.unit(false)),
            ["sudo", "-n", "systemctl", verb, OLLAMA] if machine.sudo => {
                machine.change(verb);
                ok("")
            }
            ["systemctl", "--user", verb @ ("start" | "stop" | "enable" | "disable"), OLLAMA] => {
                machine.change(verb);
                ok("")
            }
            ["systemctl", "--user", ..] if machine.no_manager => {
                Ok(Output { code: 1, stderr: b"Failed to connect to user scope bus".to_vec(), ..Output::default() })
            }
            ["systemctl", "--user", "is-active", ref names @ ..] => {
                let state = |name: &&str| match machine.services.iter().any(|s| s == name) {
                    true => "active\n",
                    false if *name == machine.broken => "failed\n",
                    false => "inactive\n",
                };
                let states: String = names.iter().map(state).collect();
                Ok(Output { code: if states.contains("ive\n") { 0 } else { 3 }, ..ok(&states)? })
            }
            ["systemctl", "--user", "start", name] => {
                if name != machine.broken {
                    machine.services.push(name.into());
                }
                ok("")
            }
            ["systemctl", "--user", "stop", name] => {
                if name != machine.broken {
                    machine.services.retain(|s| s != name);
                }
                ok("")
            }
            ["sync"] => ok(""),
            ["sudo", "-n", "/usr/sbin/sysctl", "-w", "vm.drop_caches=3"] if machine.sudo => ok(""),
            ["sudo", "-n", ..] => Ok(Output { code: 1, stderr: b"sudo: a password is required".to_vec(), ..ok("")? }),
            _ => panic!("pedido inesperado: {command:?}"),
        }
    }
    fn show(&self, program: &str, _: &[&str], _: bool) -> Result<i32, String> {
        panic!("{program}: ligar e desligar não abrem terminal")
    }
    fn launch(&self, program: &str, args: &[&str], folder: Option<&str>, _: bool) -> Result<(), String> {
        let mut machine = self.0.borrow_mut();
        machine.calls.push(format!("abrir {program} {} {}", args.join("|"), folder.unwrap()));
        if machine.terminals.contains(&program) { Ok(()) } else { Err("não existe".into()) }
    }
    fn ollama(&self, _: u16, method: &str, path: &str, _: &str) -> Result<Option<String>, String> {
        let mut machine = self.0.borrow_mut();
        machine.calls.push(format!("ollama {method} {path}"));
        if machine.calls.len() > machine.dies_at {
            return Err("queda forcada".into());
        }
        if path == "/api/generate" && machine.ollama.is_some() && !machine.answering {
            machine.ollama = Some(r#"{"models":[]}"#.into());
        }
        Ok(machine.ollama.clone())
    }
    fn trim_apps(&self) -> Result<usize, String> {
        panic!("só existe no Windows")
    }
    fn apps(&self) -> Result<Vec<String>, String> {
        panic!("só existe no Windows")
    }
    fn end_app(&self, _: &str) -> Result<Ended, String> {
        panic!("só existe no Windows")
    }
    fn compact_disk(&self, path: &str) -> Result<bool, String> {
        panic!("{path}: só existe no Windows")
    }
    fn keyboard_idle(&self) -> Result<Duration, String> {
        panic!("só existe no Windows")
    }
    fn lock(&self) -> Result<Lock, String> {
        Ok(Box::new(()))
    }
    fn now(&self) -> Duration {
        self.0.borrow().clock
    }
    fn sleep(&self, time: Duration) {
        self.0.borrow_mut().clock += time;
    }
}

/// Perfil sem a seção do WSL e com um serviço.
fn profile(files: &[&str]) -> Profile {
    let mut profile = Profile::parse(include_str!("../../config/primary.example.json")).unwrap();
    profile.wsl = None;
    profile.lifecycle.compose_files = files.iter().map(|file| file.to_string()).collect();
    profile
}
fn machine() -> Machine {
    Machine {
        docker: false,
        docker_at: Duration::ZERO,
        refuses: None,
        containers: String::new(),
        ollama: None,
        stubborn: "",
        services: vec![],
        broken: "",
        no_manager: false,
        dies_at: usize::MAX,
        sudo: false,
        answering: false,
        unit: None,
        terminals: vec![],
        default_terminal: "",
        calls: vec![],
        clock: Duration::ZERO,
    }
}
/// Um serviço do perfil, um contêiner de outro uso e um modelo carregado.
fn busy() -> Machine {
    let containers = format!("outro|/casa/compose.yaml\nservico|{FILE}\n");
    Machine { docker: true, containers, ollama: Some(MODEL.into()), ..machine() }
}
fn start(machine: Machine) -> (Linux<Fake>, Rc<RefCell<Machine>>) {
    let shared = Rc::new(RefCell::new(machine));
    (Linux::new(Fake(shared.clone()), &profile(&[FILE])), shared)
}
/// O mesmo, com dois serviços da conta no perfil.
fn start_with_services(machine: Machine) -> (Linux<Fake>, Rc<RefCell<Machine>>, Profile) {
    let mut profile = profile(&[FILE]);
    profile.lifecycle.user_services = vec!["x.service".into(), "y.service".into()];
    let shared = Rc::new(RefCell::new(machine));
    (Linux::new(Fake(shared.clone()), &profile), shared, profile)
}
/// O ciclo de verdade, com a confirmação já dada.
fn run(command: Command, linux: &mut dyn Platform, profile: &Profile) -> Result<Finish, String> {
    Prepared::new(command, linux, profile)?.run(linux, Consent::Seen, &mut |_| ())
}

#[test]
fn reconhece_o_wsl_pelo_kernel() {
    assert!(is_wsl("6.6.87.2-microsoft-standard-WSL2\n") && is_wsl("4.4.0-19041-Microsoft"));
    assert!(!is_wsl("6.14.0-37-generic\n"));
}
#[test]
fn consultar_e_medir_com_o_docker_parado_nao_o_liga() {
    let (linux, machine) = start(machine());
    for _ in 0..20 {
        let now = linux.query().unwrap();
        assert_eq!((now.state(&profile(&[FILE])), now.containers.len()), (State::Off, 0));
        assert_eq!(linux.measure().unwrap().containers_mb, Some(0));
    }
    let machine = machine.borrow();
    assert!(!machine.docker && !machine.calls.iter().any(|call| call.contains("docker")), "{:?}", machine.calls);
}
#[test]
fn status_mostra_conteineres_modelos_e_memoria_mas_nao_o_que_nunca_e_encerrado() {
    let (linux, _) = start(busy());
    let (now, usage) = (linux.query().unwrap(), linux.measure().unwrap());
    let lines = text::status(&now, &profile(&[FILE]), &usage, text::Limit::NONE);
    assert_eq!(
        lines,
        [
            "Ligado | Linux",
            "Memória: contêineres 1637 MB, disponível no sistema 9000 MB",
            "Contêineres: outro, servico",
            "Modelos: bge-m3:latest",
        ]
    );
}
#[test]
fn encerrar_poupa_o_servico_do_perfil_o_docker_e_o_sistema_e_nunca_forca() {
    let (mut linux, shared, _) = start_with_services(busy());
    let names: Vec<_> = linux.programs().unwrap().into_iter().map(|p| (p.place, p.name)).collect();
    assert_eq!(names[0], (Place::Environment, "claude".to_string()));
    assert!(names[1..].iter().all(|(place, name)| *place == Place::Computer && name != "cron"), "{names:?}");
    assert_eq!(linux.end(Place::Computer, "firefox"), Ok(Ended { asked: 1, left: 1 }));
    for (place, name) in
        [(Place::Computer, "claude"), (Place::Environment, "api.service"), (Place::Environment, "dockerd")]
    {
        assert!(linux.end(place, name).is_err(), "{name}");
    }
    let calls = shared.borrow().calls.clone();
    assert_eq!(calls.iter().filter(|call| call.contains("kill")).collect::<Vec<_>>(), ["kill -TERM -- 500"]);
}
#[test]
fn uso_do_teclado_e_do_processador() {
    let (linux, _) = start(busy());
    assert_eq!(linux.keyboard_idle(), Ok(Duration::from_millis(61_500)));
    assert_eq!(linux.processor_used(), Ok(Duration::from_millis(1560)));
}
#[test]
fn sem_placa_nvidia_nao_ha_erro_nem_o_que_mostrar() {
    let (linux, _) = start(busy());
    assert_eq!(linux.gpus(), Ok(vec![]));
    assert!(text::vram(&Vram::look(&linux, &[])).is_empty());
}
#[test]
fn ranking_separa_o_que_e_do_perfil_do_resto_do_computador() {
    let (linux, _, profile) = start_with_services(busy());
    let mut linux = Linux::new(linux.system, &Profile { ..profile });
    linux.profile.lifecycle.user_services = vec!["api.service".into()];
    linux.profile.lifecycle.compose_files = vec![FILE.into()];
    let all = linux.ranking();
    let list =
        |items: &[workmode_core::Heavy]| items.iter().map(|h| format!("{} {}", h.name, h.mb)).collect::<Vec<_>>();
    assert_eq!(list(&all.environment), ["servico 1536", "api.service 900", "claude 700", "dockerd 300"]);
    assert_eq!(list(&all.computer), ["firefox 500", "avulso 100", "cron 100"]);
    assert_eq!((all.cache_mb, all.problems.len()), (Some(1000), 0));
    assert!(!format!("{all:?}").contains("segredo"));
}
#[test]
fn liberar_so_descarrega_modelos_e_solta_o_cache_sem_pedir_senha() {
    for sudo in [true, false] {
        let (mut linux, shared) = start(Machine { sudo, ..busy() });
        let containers = shared.borrow().containers.clone();
        let result = reclaim::run(&mut linux, &mut |_| {}).unwrap();
        let cache = if sudo { Status::Done } else { Status::Skipped };
        assert_eq!(result.steps.iter().map(|step| step.status).collect::<Vec<_>>(), [Status::Done, cache]);
        assert!(!result.failed() && !result.nothing() && result.before.is_some() && result.after.is_some());
        let lines = text::reclaimed(&result, true).join("\n");
        assert_eq!(lines.contains("que o Workmode não pede"), !sudo, "{lines}");
        assert!(lines.contains("Modelo descarregado: bge-m3:latest.") && !lines.contains("VM"), "{lines}");
        assert_eq!(shared.borrow().containers, containers);
        let calls = &shared.borrow().calls;
        assert!(
            !calls.iter().any(|call| ["stop", "kill", "systemctl"].iter().any(|word| call.contains(word))),
            "{calls:?}"
        );
    }
}
#[test]
fn modelo_que_esta_respondendo_nao_e_falha_e_ollama_que_cai_e() {
    let (mut linux, _) = start(Machine { answering: true, ..busy() });
    let step = Step::UnloadModel { name: "bge-m3:latest".into() };
    let Ok(Answer::Skipped(reason)) = linux.reclaim(&step) else { panic!("deveria ficar de fora") };
    assert!(reason.contains("terminar a resposta"));
    let (mut linux, _) = start(Machine { dies_at: 0, ..busy() });
    assert!(linux.reclaim(&step).is_err());
}
#[test]
fn ranking_que_falha_vira_aviso_e_nao_liga_o_docker() {
    let (linux, shared) = start(machine());
    assert!(linux.ranking().problems.is_empty());
    assert!(!shared.borrow().docker);
    shared.borrow_mut().dies_at = 0;
    assert!(linux.ranking().problems[0].contains("quem mais ocupa memória"));
}
#[test]
fn on_pause_e_off_so_mexem_no_que_e_do_perfil_e_repetir_nao_muda_nada() {
    for command in [Command::Pause, Command::Off] {
        let (mut linux, machine) = start(busy());
        let profile = profile(&[FILE]);
        assert!(matches!(run(command, &mut linux, &profile), Ok(Finish::Done { memory: Some(_) })));
        assert_eq!(machine.borrow().containers, "outro|/casa/compose.yaml\n");
        assert_eq!(linux.query().unwrap().state(&profile), State::Off);
        assert!(linux.query().unwrap().models.is_empty());
        assert!(Prepared::new(command, &linux, &profile).unwrap().is_nothing());

        for _ in 0..2 {
            assert!(matches!(run(Command::On, &mut linux, &profile), Ok(Finish::Done { .. })));
            assert_eq!(machine.borrow().containers, format!("outro|/casa/compose.yaml\nservico|{FILE}\n"));
        }
    }
}
#[test]
fn nenhum_comando_pede_administrador_nem_mexe_em_servico_do_sistema() {
    let (mut linux, machine, profile) = start_with_services(busy());
    for command in [Command::On, Command::Pause, Command::On, Command::Off] {
        run(command, &mut linux, &profile).unwrap();
    }
    for call in &machine.borrow().calls {
        assert!(!call.contains("systemctl") || call.starts_with("systemctl --user "), "{call}");
        for word in ["sudo", "pkexec", "shutdown", "poweroff", "kill", "prune", " rm", " down", "wsl"] {
            assert!(!call.contains(word), "{call}");
        }
    }
}
#[test]
fn on_espera_o_docker_ficar_pronto_e_desiste_no_prazo() {
    let (mut linux, _) = start(Machine { docker_at: Duration::from_secs(30), ..machine() });
    assert!(matches!(run(Command::On, &mut linux, &profile(&[FILE])), Ok(Finish::Done { .. })));

    let (mut linux, machine) = start(Machine { docker_at: Duration::from_secs(9999), ..machine() });
    let Ok(Finish::Failed { completed: 0, error }) = run(Command::On, &mut linux, &profile(&[FILE])) else { panic!() };
    assert!(error.contains("não ficou pronto em 120 s") && error.contains("Cannot connect"), "{error}");
    assert!(machine.borrow().containers.is_empty());
}
#[test]
fn sem_docker_ou_sem_permissao_explica_na_hora_em_vez_de_esperar() {
    for (code, text, expected) in [
        (127, "timeout: failed to run command 'docker'", "não está instalado"),
        (1, "permission denied while trying to connect to the docker API", "grupo docker"),
    ] {
        let (mut linux, machine) = start(Machine { refuses: Some((code, text)), ..machine() });
        let Ok(Finish::Failed { error, .. }) = run(Command::On, &mut linux, &profile(&[FILE])) else { panic!() };
        assert!(error.contains(expected), "{error}");
        assert_eq!(machine.borrow().clock, Duration::ZERO);
    }
    let (linux, _) = start(Machine { refuses: Some((1, "permission denied")), ..busy() });
    assert!(linux.query().unwrap_err().contains("grupo docker"), "lista ilegível é erro, nunca lista vazia");
}
#[test]
fn conteiner_que_nao_para_e_informado_e_nao_e_morto() {
    let (mut linux, machine) = start(Machine { stubborn: "servico", ..busy() });
    let Ok(Finish::Failed { completed: 0, error }) = run(Command::Off, &mut linux, &profile(&[FILE])) else { panic!() };
    assert!(error.contains("não parou em 30 s e continua rodando"), "{error}");
    assert!(machine.borrow().containers.contains("servico|"));
}
#[test]
fn queda_em_qualquer_ponto_nao_atinge_o_que_e_de_outro_uso_e_repetir_conclui() {
    for command in [Command::On, Command::Pause, Command::Off] {
        for dies_at in 0.. {
            let (mut linux, machine) = start(Machine { dies_at, ..busy() });
            let finished = matches!(run(command, &mut linux, &profile(&[FILE])), Ok(Finish::Done { memory: Some(_) }));
            assert!(machine.borrow().containers.contains("outro|"), "{command:?} {dies_at}");
            machine.borrow_mut().dies_at = usize::MAX;
            run(command, &mut linux, &profile(&[FILE])).unwrap();
            let now = linux.query().unwrap();
            let expected = if command == Command::On { State::On } else { State::Off };
            assert_eq!(now.state(&profile(&[FILE])), expected, "{command:?} {dies_at}");
            if finished {
                break;
            }
        }
    }
}
#[test]
fn servicos_da_conta_on_liga_pause_nao_mexe_e_off_para() {
    let (mut linux, machine, profile) = start_with_services(busy());
    let mut after = |command| {
        assert!(matches!(run(command, &mut linux, &profile), Ok(Finish::Done { .. })));
        (linux.query().unwrap().state(&profile), machine.borrow().services.clone())
    };
    let both = vec!["x.service".to_string(), "y.service".to_string()];
    assert_eq!(after(Command::On), (State::On, both.clone()));
    assert_eq!(after(Command::Pause), (State::Paused, both.clone()));
    assert_eq!(after(Command::On), (State::On, both));
    assert_eq!(after(Command::Off), (State::Off, vec![]));
}
#[test]
fn sem_servico_no_perfil_o_systemd_nem_e_chamado() {
    let (mut linux, machine) = start(Machine { no_manager: true, ..busy() });
    run(Command::Off, &mut linux, &profile(&[FILE])).unwrap();
    assert!(!machine.borrow().calls.iter().any(|call| call.contains("systemctl")));
}
#[test]
fn servico_que_nao_da_para_consultar_impede_o_off() {
    let (mut linux, machine, profile) = start_with_services(Machine { no_manager: true, ..busy() });
    let error = run(Command::Off, &mut linux, &profile).unwrap_err();
    assert!(error.contains("serviços da sua conta: Failed to connect"), "{error}");
    assert!(machine.borrow().containers.contains("servico|"), "nada foi parado");
}
#[test]
fn servico_que_cai_ou_nao_para_e_informado() {
    let (mut linux, _, profile) = start_with_services(Machine { broken: "x.service", ..busy() });
    let Ok(Finish::Failed { error, .. }) = run(Command::On, &mut linux, &profile) else { panic!() };
    assert!(error.contains("ligou e caiu") && error.contains("journalctl --user -u x.service"), "{error}");

    let services = vec!["x.service".to_string()];
    let (mut linux, machine, profile) = start_with_services(Machine { broken: "x.service", services, ..busy() });
    let Ok(Finish::Failed { completed: 0, error }) = run(Command::Off, &mut linux, &profile) else { panic!() };
    assert!(error.contains("continua rodando"), "{error}");
    assert!(machine.borrow().containers.contains("servico|"), "as etapas seguintes não rodam");
}
#[test]
fn a_consulta_automatica_da_bandeja_ja_vem_completa() {
    let (linux, _) = start(busy());
    let mut watch = Watch::default();
    let view = watch.look(watch.next(), &linux, &profile(&[FILE])).unwrap();
    assert!(view.state == State::On && view.snapshot.is_some());
}
#[test]
fn medida_ilegivel_e_erro() {}

/// A trava do Workmode é uma só por conta: os testes que usam o sistema de verdade rodam um de cada vez.
static REAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Roda em máquina descartável, no GitHub: `cargo test -p workmode-platform -- --ignored`. Só cria e só apaga o que é dele.
#[test]
#[ignore = "precisa de um Docker de verdade"]
fn ciclo_com_docker_real() {
    let _turn = REAL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    const IMAGE: &str = "postgres:17-alpine@sha256:84962f84a57fd2e6333de040999ad81cb6497e10bbf428579955fec06c5db325";
    let docker = |args: &[&str]| {
        let output = std::process::Command::new("docker").args(args).output().unwrap();
        assert!(output.status.success(), "docker {args:?}: {}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).unwrap() + &String::from_utf8(output.stderr).unwrap()
    };
    let id = format!("workmode-ciclo-{}", std::process::id());
    let folder = std::env::temp_dir().join(&id);
    std::fs::create_dir_all(&folder).unwrap();
    let write = |name: &str, service: &str| {
        let file = folder.join(name);
        std::fs::write(&file, format!("name: {id}\nservices:\n{service}")).unwrap();
        file.to_str().unwrap().to_string()
    };
    let (database, stubborn, other) = (format!("{id}-banco"), format!("{id}-teimoso"), format!("{id}-outro"));
    let files = [write(
        "banco.yaml",
        &format!(
            "  banco:\n    image: {IMAGE}\n    container_name: {database}\n    environment: {{ POSTGRES_HOST_AUTH_METHOD: trust }}\n"
        ),
    )];
    let stubborn_file = write(
        "teimoso.yaml",
        &format!(
            "  teimoso:\n    image: {IMAGE}\n    container_name: {stubborn}\n    entrypoint: [sh, -c, \"trap '' TERM INT; while :; do sleep 1; done\"]\n"
        ),
    );
    // Porta 1: ninguém atende, então o Ollama desta máquina não é tocado
    let mut profile = profile(&[&files[0]]);
    profile.ollama.port = 1;
    let mut linux = Linux::new(crate::system::Real::new(), &profile);
    let names = |linux: &Linux<crate::system::Real>| {
        linux.query().unwrap().containers.into_iter().map(|c| c.name).collect::<Vec<_>>()
    };
    let sql = |text: &str| {
        let query = ["exec", &database, "psql", "-h", "127.0.0.1", "-U", "postgres", "-Atc", text];
        let start = std::time::Instant::now();
        loop {
            let output = std::process::Command::new("docker").args(query).output().unwrap();
            if output.status.success() {
                return String::from_utf8(output.stdout).unwrap().trim().to_string();
            }
            assert!(start.elapsed().as_secs() < 60, "{}", String::from_utf8_lossy(&output.stderr));
            std::thread::sleep(Duration::from_millis(300));
        }
    };

    docker(&["run", "-d", "--name", &other, "--entrypoint", "sleep", IMAGE, "600"]);
    for cycle in 1..=3 {
        let command = if cycle == 2 { Command::Pause } else { Command::Off };
        let on = run(Command::On, &mut linux, &profile);
        assert!(matches!(on, Ok(Finish::Done { memory: Some(_) })), "{on:?}");
        assert!(names(&linux).contains(&database));
        assert!(linux.measure().unwrap().containers_mb.unwrap() > 0);
        let ranking = linux.ranking();
        assert!(
            ranking.problems.is_empty() && ranking.environment.iter().any(|heavy| heavy.name == database),
            "{ranking:?}"
        );
        sql("create table if not exists linhas (n int)");
        assert_eq!(sql("select count(*) from linhas"), ((cycle - 1) * 1000).to_string(), "dados do ciclo anterior");
        sql("insert into linhas select generate_series(1, 1000)");
        assert!(matches!(run(command, &mut linux, &profile), Ok(Finish::Done { .. })));
        assert!(!names(&linux).contains(&database) && names(&linux).contains(&other));
        assert!(docker(&["logs", &database]).contains("database system is shut down"), "o banco foi morto");
    }

    profile.lifecycle.compose_files = vec![stubborn_file.clone()];
    profile.lifecycle.stop_timeout_seconds = 2;
    run(Command::On, &mut linux, &profile).unwrap();
    let Ok(Finish::Failed { error, .. }) = run(Command::Off, &mut linux, &profile) else { panic!("deveria falhar") };
    assert!(error.contains("não parou em 2 s") && names(&linux).contains(&stubborn), "{error}");

    docker(&["rm", "-f", "-v", &database, &stubborn, &other]);
    docker(&["network", "rm", &format!("{id}_default")]);
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Também só em máquina descartável. A unidade fica na pasta temporária da conta, que some ao sair.
#[test]
#[ignore = "precisa do systemd da conta"]
fn servicos_com_systemd_real() {
    let _turn = REAL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let systemctl = |args: &[&str]| {
        let output = std::process::Command::new("systemctl").arg("--user").args(args).output().unwrap();
        assert!(output.status.success(), "{args:?}: {}", String::from_utf8_lossy(&output.stderr));
    };
    let id = format!("workmode-teste-{}", std::process::id());
    let folder = std::path::PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").unwrap()).join("systemd/user");
    std::fs::create_dir_all(&folder).unwrap();
    let unit = |kind: &str, command: &str| {
        let name = format!("{id}-{kind}.service");
        std::fs::write(folder.join(&name), format!("[Service]\nExecStart={command}\n")).unwrap();
        name
    };
    let (good, other, bad) = (unit("bom", "sleep 600"), unit("outro", "sleep 600"), unit("ruim", "/nao/existe"));
    systemctl(&["daemon-reload"]);
    systemctl(&["start", &other]);

    let mut profile = profile(&[]);
    (profile.ollama.port, profile.lifecycle.user_services) = (1, vec![good.clone()]);
    let mut linux = Linux::new(crate::system::Real::new(), &profile);
    for _ in 0..2 {
        assert_eq!(linux.query().unwrap().state(&profile), State::Off);
        run(Command::On, &mut linux, &profile).unwrap();
        assert_eq!(linux.query().unwrap().services, profile.lifecycle.user_services);
        assert!(Prepared::new(Command::Pause, &linux, &profile).unwrap().is_nothing());
        run(Command::Off, &mut linux, &profile).unwrap();
        systemctl(&["is-active", &other]);
    }
    for name in [bad.clone(), format!("{id}-inexistente.service")] {
        profile.lifecycle.user_services = vec![name.clone()];
        let mut linux = Linux::new(crate::system::Real::new(), &profile);
        let Ok(Finish::Failed { error, .. }) = run(Command::On, &mut linux, &profile) else { panic!("{name}") };
        assert!(error.contains("journalctl --user -u"), "{error}");
    }

    systemctl(&["stop", &other]);
    systemctl(&["reset-failed", &bad]);
    for kind in ["bom", "outro", "ruim"] {
        std::fs::remove_file(folder.join(format!("{id}-{kind}.service"))).unwrap();
    }
    systemctl(&["daemon-reload"]);
}
#[test]
fn ollama_da_conta_e_controlado_sem_sudo() {
    let (linux, shared) = start(Machine { unit: Some((true, true)), ..machine() });
    let mut linux = linux.managing(true);
    let server = linux.server().unwrap().unwrap();
    assert!(server.came_back() && !server.running && !server.system_wide, "{server:?}");
    ollama::control(&mut linux, true).unwrap();
    assert_eq!(linux.query().unwrap().server, Some(false));
    linux.execute(&Action::StartServer).unwrap();
    assert_eq!(linux.query().unwrap().server, Some(true));
    linux.execute(&Action::StopServer).unwrap();
    let server = linux.server().unwrap().unwrap();
    assert!(!server.running && !server.at_login);
    assert!(!shared.borrow().calls.iter().any(|call| call.contains("sudo")));
}
#[test]
fn ollama_do_sistema_so_muda_com_sudo_sem_senha_e_explica_quando_nao_da() {
    let (mut linux, shared) = start(Machine { unit: Some((false, true)), ..machine() });
    assert!(linux.server().unwrap().unwrap().system_wide);
    let error = ollama::control(&mut linux, true).unwrap_err();
    assert!(error.contains("senha de administrador") && error.contains("sudo systemctl disable ollama"), "{error}");
    assert!(linux.execute(&Action::StartServer).unwrap_err().contains("sudo systemctl start ollama"));
    shared.borrow_mut().sudo = true;
    ollama::control(&mut linux, true).unwrap();
    linux.execute(&Action::StartServer).unwrap();
    let server = linux.server().unwrap().unwrap();
    assert!(server.running && !server.at_login);
}
#[test]
fn ollama_sem_servico_so_e_mostrado() {
    let (mut linux, shared) = start(machine());
    assert_eq!(linux.server(), Ok(None));
    shared.borrow_mut().ollama = Some(MODEL.into());
    assert!(linux.server().unwrap().unwrap().running);
    assert!(ollama::control(&mut linux, true).unwrap_err().contains("aberto à mão"));
}
#[test]
fn terminal_padrao_abre_na_pasta_dos_projetos() {
    let opened = |default_terminal, terminals: &[&'static str]| {
        let (linux, shared) = start(Machine { default_terminal, terminals: terminals.to_vec(), ..machine() });
        let result = linux.open(&Folder::root(), Tool::Terminal);
        let last = shared.borrow().calls.last().unwrap().clone();
        (result, last)
    };
    let all = ["ptyxis", "gnome-terminal", "/usr/bin/foot", "xterm"];
    let folder = "--working-directory=/casa/projetos /casa/projetos";
    assert_eq!(opened("/usr/bin/gnome-terminal.wrapper\n", &all).1, format!("abrir gnome-terminal {folder}"));
    assert_eq!(opened("/usr/bin/foot\n", &all).1, "abrir /usr/bin/foot  /casa/projetos");
    // Sem um padrão, ou com um que sumiu
    assert_eq!(opened("", &all).1, format!("abrir ptyxis --new-window|{folder}"));
    assert_eq!(opened("/usr/bin/sumiu\n", &["xterm"]).1, "abrir xterm  /casa/projetos");
    assert!(opened("", &[]).0.unwrap_err().contains("Instale um"));
}
#[test]
fn lazygit_abre_em_cada_terminal_do_jeito_dele() {
    let opened = |default_terminal, terminal| {
        let (linux, shared) = start(Machine { default_terminal, terminals: vec![terminal], ..machine() });
        linux.open(&Folder::parse("loja").unwrap(), Tool::Lazygit).unwrap();
        shared.borrow().calls.last().unwrap().clone()
    };
    let run = "bash|-lic|export PATH=$PATH:$HOME/.local/bin && exec lazygit /casa/loja";
    let folder = "--working-directory=/casa/loja";
    assert_eq!(opened("", "ptyxis"), format!("abrir ptyxis --new-window|{folder}|--|{run}"));
    assert_eq!(opened("", "gnome-terminal"), format!("abrir gnome-terminal {folder}|--|{run}"));
    assert_eq!(opened("", "konsole"), format!("abrir konsole --workdir|/casa/loja|-e|{run}"));
    assert_eq!(opened("", "xfce4-terminal"), format!("abrir xfce4-terminal {folder}|-x|{run}"));
    assert_eq!(opened("/usr/bin/foot\n", "/usr/bin/foot"), format!("abrir /usr/bin/foot -e|{run}"));

    let (linux, shared) = start(Machine { terminals: vec!["xterm"], ..machine() });
    let error = linux.open(&Folder::parse("sem/lazygit").unwrap(), Tool::Lazygit).unwrap_err();
    assert!(
        error.contains("não está instalado") && !shared.borrow().calls.iter().any(|call| call.starts_with("abrir"))
    );
}
/// O texto que roda no shell, com um de verdade.
#[cfg(unix)]
#[test]
fn a_pasta_e_achada_de_verdade_e_nunca_fora_dos_projetos() {
    let home = std::env::temp_dir().join(format!("workmode-pastas-{}", std::process::id()));
    std::fs::remove_dir_all(&home).ok();
    let odd = "pessoal/Loja da \"Ana\"; $(touch x) 'ç' ";
    std::fs::create_dir_all(home.join("projetos").join(odd)).unwrap();
    std::fs::create_dir_all(home.join(".local/bin")).unwrap();
    std::os::unix::fs::symlink("/usr", home.join("projetos/fora")).unwrap();
    let locate = |tool: Tool, folder: &str| {
        let args = ["-c", common::LOCATE, "sh", &tool.to_string(), folder];
        let output = std::process::Command::new("sh").args(args).env("HOME", &home).output().unwrap();
        let output = Output { code: output.status.code().unwrap(), stdout: output.stdout, stderr: output.stderr };
        common::located(&output, tool)
    };
    let inside = |folder: &str| Ok(home.join("projetos").join(folder).display().to_string());
    assert_eq!(locate(Tool::Terminal, odd), inside(odd));
    assert_eq!(
        locate(Tool::Terminal, "").map(|path| path.trim_end_matches('/').to_string()),
        inside("").map(|path| path.trim_end_matches('/').to_string())
    );
    for folder in ["fora", "fora/bin", "sumiu"] {
        assert!(locate(Tool::Terminal, folder).unwrap_err().contains("fora dela"), "{folder}");
    }
    assert!(locate(Tool::Lazygit, odd).unwrap_err().contains("não está instalado"));
    let tool = home.join(".local/bin/lazygit");
    std::fs::write(&tool, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&tool, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    assert_eq!(locate(Tool::Lazygit, odd), inside(odd));
    std::fs::remove_dir_all(home.join("projetos")).unwrap();
    assert_eq!(locate(Tool::Terminal, ""), Ok(home.display().to_string()), "sem a pasta dos projetos, a pessoal");
    std::fs::remove_dir_all(home).unwrap();
}
/// O texto que roda no shell, com um Git de verdade.
#[cfg(unix)]
#[test]
fn le_repositorios_de_verdade_sem_rodar_o_que_eles_trazem_nem_alterar_nada() {
    use workmode_core::projects::{Changes, GitState, Head};
    let home = std::env::temp_dir().join(format!("workmode-projetos-{}", std::process::id()));
    std::fs::remove_dir_all(&home).ok();
    std::fs::create_dir_all(home.join("projetos")).unwrap();
    let shell = |script: &str, args: &[&str]| {
        let output = std::process::Command::new("sh").args(["-c", script, "sh"]).args(args).env("HOME", &home).output();
        let output = output.unwrap();
        Output { code: output.status.code().unwrap(), stdout: output.stdout, stderr: output.stderr }
    };
    let made = shell(
        r#"set -e; cd "$HOME"; git config --global user.name a; git config --global user.email a@example.com
        git config --global init.defaultBranch main; git config --global advice.detachedHead false
        make() { mkdir -p "projetos/$1"; cd "projetos/$1"; git init -q; echo 1 > a; echo 1 > b; git add .; git commit -qm x; }
        (make 'pessoal/Loja da "Ana"; $(touch x) ção'; echo 22 > a; echo 22 > b; git add b; touch "novo 1" novo2)
        (make trabalho/cliente/site; git checkout -q -b outra; echo 2 > a; git commit -qam 2; git checkout -q main; echo 3 > a
         git commit -qam 3; git merge outra > /dev/null 2>&1 || true)
        (make solto; git checkout -q --detach)
        (make hostil; printf '#!/bin/sh\ntouch "$HOME/rodou"\n' > "$HOME/mal"; chmod +x "$HOME/mal"
         git config core.fsmonitor "$HOME/mal"; cp "$HOME/mal" .git/hooks/post-index-change; touch -d 2020-01-01 a)
        mkdir -p projetos/quebrado/.git projetos/vazia projetos/a/b/c/fundo projetos/.oculta/x/.git projetos/p/node_modules/y/.git
        (make solto/dentro); git -C projetos init -q; rm -f rodou
        ln -s "$HOME/projetos/solto" projetos/link; find projetos -type f -exec md5sum {} + | sort > antes"#,
        &[],
    );
    assert_eq!(made.code, 0, "{}", String::from_utf8_lossy(&made.stderr));

    let all = common::projects(&shell(common::LIST, &[common::READ])).unwrap();
    let all = workmode_core::projects::list(&Ready(all)).unwrap();
    let states: Vec<_> = all.projects.iter().map(|project| (project.folder.path(), &project.state)).collect();
    assert_eq!(states.len(), 5, "{states:#?}");
    let read = |branch: &str, changes| GitState::Read { head: Head::Branch(branch.into()), changes };
    let none = Changes::default();
    let odd = Changes { staged: 1, modified: 1, untracked: 2, ..none };
    assert_eq!(states[0], ("pessoal/Loja da \"Ana\"; $(touch x) ção", &read("main", odd)));
    assert_eq!(states[1], ("trabalho/cliente/site", &read("main", Changes { conflicts: 1, ..none })));
    // O repositório de dentro dele conta como arquivo novo, e não como outro projeto
    assert!(
        matches!(states[2], ("solto", GitState::Read { head: Head::Commit(id), .. }) if id.len() == 7),
        "{states:#?}"
    );
    assert!(matches!(states[3], ("quebrado", GitState::Unreadable { .. })), "{states:#?}");
    assert_eq!(states[4], ("hostil", &read("main", none)));
    assert!(!home.join("rodou").exists() && !home.join("x").exists(), "rodou um programa do repositório");
    let same = shell(r#"cd "$HOME"; find projetos -type f -exec md5sum {} + | sort | cmp - antes"#, &[]);
    assert_eq!(same.code, 0, "a leitura alterou um arquivo: {}", String::from_utf8_lossy(&same.stdout));

    std::fs::remove_dir_all(home.join("projetos")).unwrap();
    assert!(common::projects(&shell(common::LIST, &[common::READ])).unwrap_err().contains("não existe"));
    // O prazo do texto é o mesmo que a mensagem diz
    assert!(common::READ.contains(&format!("timeout -k 1 {} ", workmode_core::projects::git::LIMIT_SECONDS)));
    std::fs::remove_dir_all(home).unwrap();
}
#[cfg(unix)]
struct Ready(Projects);
#[cfg(unix)]
impl Repositories for Ready {
    fn repositories(&self) -> Result<Projects, String> {
        Ok(self.0.clone())
    }
}
