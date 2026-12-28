//! A plataforma do Windows contra um `wsl.exe`, um Docker e um Ollama falsos.

use super::*;
use std::cell::RefCell;
use std::rc::Rc;
use workmode_core::State;

const IDLE: &str = "1 0 ? /sbin/init\n";
const BUSY: &str = "1 0 ? /sbin/init\n5 1 ? /usr/bin/dockerd\n8 7 pts/0 -bash\n9 8 pts/0 claude\n";

/// O que o computador falso responde e o que foi pedido a ele.
struct Machine {
    installed: Vec<&'static str>,
    running: Vec<&'static str>,
    processes: &'static str,
    containers: &'static str,
    ollama: Option<&'static str>,
    memory: &'static str,
    /// Pedido que contém este texto falha.
    fails_on: &'static str,
    calls: Vec<String>,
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
                    ["ps", ..] => ok(machine.processes),
                    ["docker", "ps", ..] => ok(machine.containers),
                    _ => panic!("comando inesperado: {command:?}"),
                }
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
}

fn profile() -> Profile {
    Profile::parse(include_str!("../../config/primary.example.json")).unwrap()
}
fn machine() -> Machine {
    Machine {
        installed: vec!["Ubuntu", "Debian"],
        running: vec![],
        processes: IDLE,
        containers: "",
        ollama: None,
        memory: "9000 0 0\r\n",
        fails_on: "",
        calls: vec![],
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
        processes: BUSY,
        containers: "db|/srv/compose.yaml\n",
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
        let (windows, _) = start(Machine { running: vec!["Ubuntu"], processes: BUSY, fails_on, ..machine() });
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
