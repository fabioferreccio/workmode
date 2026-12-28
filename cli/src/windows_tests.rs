//! A plataforma do Windows contra um `wsl.exe`, um Docker e um Ollama falsos.

use super::*;
use std::cell::RefCell;
use std::rc::Rc;
use workmode_core::{Command, State, plan};

const IDLE: &str = "1 0 ? /sbin/init\n";
const BUSY: &str = "1 0 ? /sbin/init\n5 1 ? /usr/bin/dockerd\n8 7 pts/0 -bash\n9 8 pts/0 claude\n";

/// O que o computador falso responde e o que foi pedido a ele.
struct Machine {
    installed: Vec<&'static str>,
    running: Vec<&'static str>,
    processes: String,
    containers: String,
    ollama: Option<&'static str>,
    memory: &'static str,
    /// Pedido que contém este texto falha.
    fails_on: &'static str,
    calls: Vec<String>,
    clock: Duration,
    /// Quando a sessão que mantém ligada e o Docker passam a responder.
    held_at: Duration,
    docker_at: Duration,
}

#[derive(Clone)]
struct Fake(Rc<RefCell<Machine>>);

fn ok(text: impl Into<Vec<u8>>) -> Result<Output, String> {
    Ok(Output { stdout: text.into(), ..Output::default() })
}
fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

impl System for Fake {
    fn run(&self, program: &str, args: &[&str], _: Duration) -> Result<Output, String> {
        let mut machine = self.0.borrow_mut();
        let call = format!("{program} {}", args.join(" "));
        machine.calls.push(call.clone());
        if !machine.fails_on.is_empty() && call.contains(machine.fails_on) {
            return Ok(Output { code: 1, stderr: b"falha forcada\n".to_vec(), ..Output::default() });
        }
        match (program, args) {
            ("wsl.exe", ["--list", "--quiet"]) => ok(utf16(&machine.installed.join("\r\n"))),
            ("wsl.exe", ["--list", "--running", "--quiet"]) if machine.running.is_empty() => {
                Ok(Output {
                    code: -1, stdout: utf16("Não há distribuições em execução.\r\n"), ..Output::default()
                })
            }
            ("wsl.exe", ["--list", "--running", "--quiet"]) => ok(utf16(&machine.running.join("\r\n"))),
            ("wsl.exe", ["-d", distro, "--cd", "/", "--exec", command @ ..]) => {
                if !machine.running.contains(distro) {
                    machine.running.push("Ubuntu"); // é o que o wsl.exe de verdade faz
                }
                match command {
                    ["ps", ..] if machine.clock < machine.held_at => ok(IDLE),
                    ["ps", ..] => ok(machine.processes.clone()),
                    ["docker", "ps", ..] => ok(machine.containers.clone()),
                    ["timeout", "10", "docker", "version", ..] if machine.clock < machine.docker_at => Ok(Output {
                        code: 1,
                        stderr: b"Cannot connect to the Docker daemon".to_vec(),
                        ..Output::default()
                    }),
                    ["timeout", "10", "docker", "version", ..] => ok("29.10.2"),
                    ["docker", "compose", "-f", file, "up", "-d"] => {
                        let line = format!("servico|{file}\n");
                        if !machine.containers.contains(&line) {
                            machine.containers.push_str(&line);
                        }
                        ok("")
                    }
                    _ => panic!("comando inesperado: {command:?}"),
                }
            }
            ("powershell.exe", [.., command]) if command.contains("Start-Process") => {
                machine.running.push("Ubuntu");
                let hold = format!("20 19 ? {}\n5 1 ? /usr/bin/dockerd\n", inventory::HOLD_ARGS.join(" "));
                machine.processes.push_str(&hold);
                ok("")
            }
            ("powershell.exe", _) => ok(machine.memory),
            _ => panic!("pedido inesperado: {call}"),
        }
    }
    fn ollama(&self, port: u16, method: &str, path: &str, _: &str) -> Result<Option<String>, String> {
        let mut machine = self.0.borrow_mut();
        machine.calls.push(format!("ollama {port} {method} {path}"));
        if machine.fails_on == "ollama" {
            return Err("falha forcada".into());
        }
        Ok(machine.ollama.map(String::from))
    }
    fn now(&self) -> Duration {
        self.0.borrow().clock
    }
    fn sleep(&self, time: Duration) {
        self.0.borrow_mut().clock += time;
    }
}

fn profile() -> Profile {
    Profile::parse(include_str!("../../config/primary.example.json")).unwrap()
}
fn machine() -> Machine {
    Machine {
        installed: vec!["Ubuntu", "Debian"],
        running: vec![],
        processes: IDLE.into(),
        containers: String::new(),
        ollama: None,
        memory: "9000 0 0\r\n",
        fails_on: "",
        calls: vec![],
        clock: Duration::ZERO,
        held_at: Duration::ZERO,
        docker_at: Duration::ZERO,
    }
}
fn start(machine: Machine) -> (Windows<Fake>, Rc<RefCell<Machine>>) {
    let shared = Rc::new(RefCell::new(machine));
    (Windows::new(Fake(shared.clone()), &profile()), shared)
}

#[test]
fn consultar_e_medir_20_vezes_com_tudo_parado_nao_liga_a_distro() {
    let (windows, machine) = start(machine());
    for _ in 0..20 {
        assert_eq!(windows.query().unwrap().distro, Distro::Stopped);
        assert_eq!(windows.measure().unwrap().vm_resident_mb, 0);
    }
    let machine = machine.borrow();
    assert!(machine.running.is_empty());
    assert!(!machine.calls.iter().any(|call| call.contains("--exec") || call.contains("-d ")), "{:?}", machine.calls);
}
#[test]
fn outra_distro_ligada_aparece_e_a_nossa_continua_parada() {
    let (windows, machine) = start(Machine { running: vec!["Debian"], ..machine() });
    let now = windows.query().unwrap();
    assert_eq!((now.distro, now.other_distros), (Distro::Stopped, vec!["Debian".to_string()]));
    assert_eq!(machine.borrow().running, ["Debian"]);
}
#[test]
fn distro_que_nao_existe_e_informada() {
    let (windows, _) = start(Machine { installed: vec!["Debian"], ..machine() });
    assert_eq!(windows.query().unwrap().distro, Distro::Missing);
}
#[test]
fn com_a_distro_ligada_monta_o_inventario() {
    let (windows, machine) = start(Machine {
        running: vec!["Ubuntu"],
        processes: BUSY.into(),
        containers: "db|/srv/compose.yaml\n".into(),
        ollama: Some(r#"{"models":[{"name":"bge-m3:latest","size":1}]}"#),
        ..machine()
    });
    let now = windows.query().unwrap();
    assert_eq!(now.state(&profile()), State::On);
    assert_eq!(now.containers[0].name, "db");
    assert_eq!(now.sessions.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["claude", "terminal"]);
    assert_eq!(now.models, ["bge-m3:latest"]);
    assert!(!now.held && !now.inside_distro && now.other_distros.is_empty());
    assert!(machine.borrow().calls.contains(&"ollama 11434 GET /api/ps".to_string()));
}
#[test]
fn sem_docker_rodando_nao_chama_o_docker_que_o_ligaria() {
    let (windows, machine) = start(Machine { running: vec!["Ubuntu"], ..machine() });
    assert!(windows.query().unwrap().containers.is_empty());
    assert!(!machine.borrow().calls.iter().any(|call| call.contains("docker")));
}
#[test]
fn o_que_nao_pode_ser_lido_e_erro_e_nunca_lista_vazia() {
    for fails_on in ["--list --quiet", "--exec ps", "--exec docker", "ollama"] {
        let (windows, _) = start(Machine { running: vec!["Ubuntu"], processes: BUSY.into(), fails_on, ..machine() });
        let error = windows.query().unwrap_err();
        assert!(error.contains("falha forcada"), "{fails_on}: {error}");
    }
    let (windows, _) = start(Machine { ollama: Some("<html>"), ..machine() });
    assert!(windows.query().unwrap_err().contains("Ollama"));
}
#[test]
fn medida_ilegivel_e_erro() {
    let (windows, _) = start(Machine { memory: "9000 2200 3000\r\n", ..machine() });
    let expected = Usage { available_mb: 9000, vm_resident_mb: 2200, vm_private_mb: 3000 };
    assert_eq!(windows.measure().unwrap(), expected);
    for memory in ["", "9000 1"] {
        let (windows, _) = start(Machine { memory, ..machine() });
        assert!(windows.measure().is_err(), "{memory}");
    }
}

/// Liga, pausa ou desliga pelo plano, como a CLI faz. Devolve o erro da primeira ação que falhar.
fn follow(windows: &mut Windows<Fake>, command: Command) -> Result<(), String> {
    let now = windows.query()?;
    let plan = plan(command, &now, &with_service()).map_err(|refusal| refusal.to_string())?;
    plan.actions.iter().try_for_each(|action| windows.execute(action))
}
fn with_service() -> Profile {
    let mut profile = profile();
    profile.lifecycle.compose_files = vec!["/srv/compose.yaml".into()];
    profile
}

#[test]
fn on_liga_mantem_ligada_espera_o_docker_e_sobe_os_servicos() {
    let seconds = Duration::from_secs;
    let (mut windows, shared) = start(Machine { held_at: seconds(5), docker_at: seconds(40), ..machine() });
    follow(&mut windows, Command::On).unwrap();
    let now = windows.query().unwrap();
    assert!(now.held && now.state(&with_service()) == State::On);
    assert_eq!(now.containers[0].compose_file.as_deref(), Some("/srv/compose.yaml"));
    assert_eq!(shared.borrow().clock, seconds(40));

    let holds = |shared: &Rc<RefCell<Machine>>| {
        shared.borrow().calls.iter().filter(|call| call.contains("Start-Process")).cloned().collect::<Vec<_>>()
    };
    assert_eq!(holds(&shared).len(), 1);
    assert!(holds(&shared)[0].ends_with(
        "-WindowStyle Hidden -ArgumentList '-d Ubuntu --cd / --exec sh -c \"sleep infinity; :\" workmode-hold'"
    ));
    // De novo: não abre outra sessão nem duplica serviço
    follow(&mut windows, Command::On).unwrap();
    assert_eq!((holds(&shared).len(), windows.query().unwrap().containers.len()), (1, 1));
}
#[test]
fn on_que_nao_fica_pronto_desiste_e_diz_por_que() {
    let never = Duration::MAX;
    let (mut windows, _) = start(Machine { held_at: never, ..machine() });
    assert!(follow(&mut windows, Command::On).unwrap_err().contains("não ficou ligada em 60 s"));
    let (mut windows, shared) = start(Machine { docker_at: never, ..machine() });
    let error = follow(&mut windows, Command::On).unwrap_err();
    assert!(error.contains("não ficou pronto em 120 s") && error.contains("Cannot connect"), "{error}");
    assert!(shared.borrow().containers.is_empty());
    for fails_on in ["Start-Process", "compose"] {
        let (mut windows, _) = start(Machine { fails_on, ..machine() });
        assert!(follow(&mut windows, Command::On).unwrap_err().contains("falha forcada"), "{fails_on}");
    }
}
