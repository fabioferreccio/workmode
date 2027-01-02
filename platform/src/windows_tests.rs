//! A plataforma do Windows contra um `wsl.exe`, um Docker e um Ollama falsos.

use super::*;
use crate::system::Trouble;
use std::cell::RefCell;
use std::rc::Rc;
use workmode_core::memory::reclaim::{self, Status};
use workmode_core::{Command, Look, State, Vram, Watch, environment::ollama, maintenance::disk, plan, text};

const IDLE: &str = "1 0 ? /sbin/init\n";
const BUSY: &str = "1 0 ? /sbin/init\n5 1 ? /usr/bin/dockerd\n8 7 pts/0 -bash\n9 8 pts/0 claude\n";

const MODEL: &str = r#"{"models":[{"name":"bge-m3:latest","size":1}]}"#;

/// O que o computador falso responde e o que foi pedido a ele.
struct Machine {
    installed: Vec<&'static str>,
    running: Vec<&'static str>,
    processes: String,
    containers: String,
    ollama: Option<String>,
    memory: &'static str,
    /// Contêiner que ignora o pedido de parar.
    stubborn: &'static str,
    /// Contêiner que sobe logo depois de outro parar.
    late: &'static str,
    /// Quando a VM some, contado a partir do encerramento da última distro.
    vm_idle: Duration,
    vm_stops_at: Duration,
    /// Pedido que contém este texto falha.
    fails_on: &'static str,
    /// O pedido de número N, a contar de 0, e todos depois dele falham: o Workmode "caiu" ali.
    dies_at: usize,
    /// O agente aberto na distro atendeu ao pedido de terminar.
    killed: bool,
    /// Quantas tentativas ainda encontram o disco em uso, mais a que dá certo. Zero é já compactado.
    disk_busy: usize,
    has_ollama: bool,
    at_login: bool,
    calls: Vec<String>,
    clock: Duration,
    /// Quando a sessão que mantém ligada e o Docker passam a responder.
    held_at: Duration,
    docker_at: Duration,
}

#[derive(Clone)]
struct Fake(Rc<RefCell<Machine>>);

fn ok(text: impl Into<Vec<u8>>) -> Result<Output, Trouble> {
    Ok(Output { stdout: text.into(), ..Output::default() })
}
fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

impl System for Fake {
    fn run(&self, program: &str, args: &[&str], _: Duration) -> Result<Output, Trouble> {
        let mut machine = self.0.borrow_mut();
        let call = format!("{program} {}", args.join(" "));
        machine.calls.push(call.clone());
        if machine.calls.len() > machine.dies_at {
            return Err(Trouble::Other("queda forcada".into()));
        }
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
                    ["ps", .., columns] if columns.contains("rss") && !machine.killed => ok(format!(
                        "9 1 1000 {} {:<200} {:<20} claude --resume segredo\n",
                        700 * 1024,
                        "0::/non-systemd",
                        "claude"
                    )),
                    ["ps", .., columns] if columns.contains("rss") => ok("8 1 0 900 0::/ init /sbin/init\n"),
                    ["id", "-u"] => ok("1000\n"),
                    ["kill", "-TERM", "--", "9"] => {
                        machine.killed = true;
                        ok("")
                    }
                    ["cat", "/proc/meminfo"] => {
                        ok("Buffers: 0 kB\nCached: 2048000 kB\nSReclaimable: 0 kB\nShmem: 1024000 kB\n")
                    }
                    ["sh", "-c", common::LOCATE, "sh", "lazygit", "sem/lazygit"] => {
                        Ok(Output { code: 4, ..Output::default() })
                    }
                    ["sh", "-c", common::LIST, "sh", common::READ] => ok("lazygit\n= 0 loja\n# branch.head main\n"),
                    ["sh", "-c", common::LOCATE, "sh", _, ""] => ok("/home/ana/a;b\n"),
                    ["sh", "-c", common::LOCATE, "sh", _, folder] => ok(format!("/home/ana/{folder}\n")),
                    ["sync"] => ok(""),
                    ["docker", "stats", ..] => ok("db|1.5GiB / 15GiB\n"),
                    ["ps", ..] if machine.clock < machine.held_at => ok(IDLE),
                    ["ps", ..] => ok(machine.processes.clone()),
                    ["docker", "ps", ..] => ok(machine.containers.clone()),
                    ["timeout", "10", "docker", "version", ..] if machine.clock < machine.docker_at => Ok(Output {
                        code: 1,
                        stderr: b"Cannot connect to the Docker daemon".to_vec(),
                        ..Output::default()
                    }),
                    ["timeout", "10", "docker", "version", ..] => ok("29.10.2"),
                    ["timeout", _, "docker", "stop", "-t", "-1", name] if *name == machine.stubborn => {
                        Ok(Output { code: 124, ..Output::default() })
                    }
                    ["timeout", _, "docker", "stop", "-t", "-1", name] => {
                        let prefix = format!("{name}|");
                        let left = machine.containers.lines().filter(|line| !line.starts_with(&prefix));
                        machine.containers = left.map(|line| format!("{line}\n")).collect();
                        let late = machine.late;
                        machine.containers.push_str(late);
                        ok("")
                    }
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
            ("wsl.exe", ["-d", "Ubuntu", "-u", "root", "--cd", "/", "--exec", "/usr/sbin/sysctl", "-w", value]) => {
                assert!(machine.running.contains(&"Ubuntu"), "entrar na distro parada a ligaria");
                if *value == "vm.drop_caches=3" {
                    machine.vm_stops_at = machine.clock + Duration::from_secs(5);
                    machine.memory = "12000 1200 1300 32000";
                }
                ok("")
            }
            ("wsl.exe", ["--terminate", distro]) => {
                machine.running.retain(|name| name != distro);
                machine.processes = IDLE.into();
                machine.containers.clear();
                machine.vm_stops_at = machine.clock + machine.vm_idle;
                ok("")
            }
            ("powershell.exe", [.., command]) if command.contains("ollama app.exe") => match command
                .strip_suffix("\nexit 0")
                .unwrap()
            {
                command if command.ends_with(OLLAMA_LOOK) => {
                    ok(format!("{} {}\r\n", machine.has_ollama, machine.at_login).replace('t', "T").replace('f', "F"))
                }
                command if command.ends_with(OLLAMA_OPENS) => ok("C:\\Ollama.lnk\r\n"),
                command if command.ends_with(OLLAMA_STOP) => {
                    machine.ollama = None;
                    ok("")
                }
                command => {
                    machine.at_login = command.ends_with(OLLAMA_AT_LOGIN);
                    ok("")
                }
            },
            ("explorer.exe", [path]) => {
                assert_eq!(*path, "C:\\Ollama.lnk");
                machine.ollama = Some(r#"{"models":[]}"#.into());
                // O Explorador responde 1 mesmo quando dá certo
                Ok(Output { code: 1, ..Output::default() })
            }
            ("powershell.exe", [.., command]) if command.contains("Start-Process") => {
                machine.running.push("Ubuntu");
                let hold = format!("20 19 ? {}\n5 1 ? /usr/bin/dockerd\n", inventory::HOLD_ARGS.join(" "));
                machine.processes.push_str(&hold);
                ok("")
            }
            ("powershell.exe", [.., command]) if command.contains("WorkingSetPrivate") => {
                ok("900000000 vmmemWSL\r\n629145600 Code\r\n104857600 Code#1\r\n")
            }
            ("powershell.exe", _) if machine.clock < machine.vm_stops_at => ok("6000 2200 3000 32000"),
            // A placa se esvazia quando o modelo sai
            ("nvidia-smi", _) if machine.ollama.as_ref().is_some_and(|text| text.contains("name")) => {
                ok("Placa, 5000, 6141\n")
            }
            ("nvidia-smi", _) => ok("Placa, 300, 6141\n"),
            ("powershell.exe", [.., command]) if command.contains("Lxss") => {
                assert!(command.contains("-eq 'Ubuntu'"));
                let size = if machine.disk_busy == 0 { 30_000 } else { 42_000_u64 } * 1024 * 1024;
                ok(format!(
                    "C:\\Users\\Conta Fictícia\\wsl\\ext4.vhdx\r\n{size}\r\n1073741824\r\nFalse\r\nC:\\Users\\Conta Fictícia\r\n"
                ))
            }
            ("powershell.exe", [.., command]) if command.contains("PercentProcessorTime") => ok("15000000\r\n"),
            ("powershell.exe", _) => ok(machine.memory),
            _ => panic!("pedido inesperado: {call}"),
        }
    }
    fn show(&self, program: &str, _: &[&str], _: bool) -> Result<i32, String> {
        panic!("{program}: ligar e desligar não abrem terminal")
    }
    fn launch(&self, program: &str, args: &[&str], folder: Option<&str>, own_window: bool) -> Result<(), String> {
        let mut machine = self.0.borrow_mut();
        machine.calls.push(format!("abrir {program} {} {folder:?} {own_window}", args.join("|")));
        if machine.fails_on == program { Err("não existe".into()) } else { Ok(()) }
    }
    fn ollama(&self, port: u16, method: &str, path: &str, body: &str) -> Result<Option<String>, String> {
        let mut machine = self.0.borrow_mut();
        machine.calls.push(format!("ollama {port} {method} {path}{body}"));
        if machine.fails_on == "ollama" || machine.calls.len() > machine.dies_at {
            return Err("falha forcada".into());
        }
        if path == "/api/generate" && machine.ollama.is_some() {
            machine.ollama = Some(r#"{"models":[]}"#.into());
        }
        Ok(machine.ollama.clone())
    }
    fn trim_apps(&self) -> Result<usize, String> {
        let mut machine = self.0.borrow_mut();
        machine.calls.push("enxugar".into());
        if machine.fails_on == "enxugar" { Err("acesso negado".into()) } else { Ok(14) }
    }
    fn apps(&self) -> Result<Vec<String>, String> {
        Ok(vec!["code".into(), "code".into()])
    }
    fn end_app(&self, name: &str) -> Result<Ended, String> {
        self.0.borrow_mut().calls.push(format!("encerrar {name}"));
        Ok(Ended { asked: 2, left: 0 })
    }
    fn compact_disk(&self, path: &str) -> Result<bool, String> {
        assert_eq!(path, "C:\\Users\\Conta Fictícia\\wsl\\ext4.vhdx");
        let mut machine = self.0.borrow_mut();
        machine.calls.push("compactar".into());
        machine.disk_busy = machine.disk_busy.saturating_sub(1);
        Ok(machine.disk_busy == 0)
    }
    fn keyboard_idle(&self) -> Result<Duration, String> {
        Ok(Duration::from_secs(90))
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
        memory: "9000 0 0 32000\r\n",
        stubborn: "",
        late: "",
        vm_idle: Duration::from_secs(60),
        vm_stops_at: Duration::ZERO,
        fails_on: "",
        dies_at: usize::MAX,
        killed: false,
        disk_busy: 3,
        has_ollama: true,
        at_login: true,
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
        ollama: Some(MODEL.into()),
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
fn memoria_de_video_e_quanto_dela_os_modelos_devolvem() {
    let model = r#"{"models":[{"name":"m","size":5242880000,"size_vram":4194304000},{"name":"cpu","size":1048576}]}"#;
    let (windows, shared) = start(Machine { ollama: Some(model.into()), ..machine() });
    let vram = Vram::look(&windows, &windows.loaded());
    assert_eq!((vram.total(), vram.recoverable_mb, vram.problem), (Some((5000, 6141)), 4000, None));
    // Há placa, e ela não respondeu: é diferente de não haver
    shared.borrow_mut().fails_on = "nvidia-smi";
    let vram = Vram::look(&windows, &[]);
    assert!(vram.gpus.is_empty() && vram.problem.unwrap().contains("falha forcada"));
}
#[test]
fn encerrar_um_programa_da_distro_so_atinge_ele_e_nunca_liga_a_distro() {
    let on = Machine { running: vec!["Ubuntu"], processes: BUSY.into(), ..machine() };
    let (mut windows, shared) = start(on);
    let names: Vec<_> = windows.programs().unwrap().into_iter().map(|p| (p.place, p.name, p.processes)).collect();
    assert_eq!(names, [(Place::Environment, "claude".into(), 1), (Place::Computer, "Code".into(), 2)]);
    assert_eq!(windows.end(Place::Environment, "claude"), Ok(Ended { asked: 1, left: 0 }));
    assert!(windows.end(Place::Environment, "claude").is_err());
    assert_eq!(windows.end(Place::Computer, "code"), Ok(Ended { asked: 2, left: 0 }));
    assert_eq!(shared.borrow().calls.iter().filter(|call| call.contains("kill")).count(), 1);

    let (mut windows, shared) = start(machine());
    assert_eq!(windows.programs().unwrap().len(), 1);
    assert!(windows.end(Place::Environment, "claude").is_err() && shared.borrow().running.is_empty());
}
#[test]
fn compactar_espera_a_vm_soltar_o_disco_e_nao_liga_a_distro() {
    let (mut windows, shared) = start(machine());
    let result = disk::compact(&mut windows, &mut |_| {}).unwrap();
    assert_eq!((result.before.mb, result.after.mb, result.freed_mb()), (42_000, 30_000, 12_000));
    assert_eq!((result.before.path.as_str(), result.before.drive.as_str()), (r"%USERPROFILE%\wsl\ext4.vhdx", "C:"));
    assert!(shared.borrow().running.is_empty());
}
#[test]
fn compactar_recusa_com_a_distro_ligada_e_desiste_se_o_disco_nao_for_solto() {
    let (mut windows, shared) = start(Machine { running: vec!["Ubuntu"], processes: BUSY.into(), ..machine() });
    let error = disk::compact(&mut windows, &mut |_| {}).unwrap_err();
    assert!(error.contains("precisa estar desligado") && windows.compact().is_err(), "{error}");
    assert!(!shared.borrow().calls.iter().any(|call| call == "compactar"));
    let (mut windows, _) = start(Machine { disk_busy: 1000, ..machine() });
    assert!(disk::compact(&mut windows, &mut |_| {}).unwrap_err().contains("continua em uso"));
}
#[test]
fn saber_se_o_ambiente_trabalha_nao_entra_na_distro() {
    let (windows, shared) = start(Machine { running: vec!["Ubuntu"], processes: BUSY.into(), ..machine() });
    assert_eq!(windows.processor_used(), Ok(Duration::from_millis(1500)));
    assert!(!shared.borrow().calls.iter().any(|call| call.starts_with("wsl.exe")));
}
#[test]
fn acompanhar_nao_acorda_a_placa_de_video() {
    let (windows, shared) = start(Machine { running: vec!["Ubuntu"], processes: BUSY.into(), ..machine() });
    for look in [Look::Light, Look::Full] {
        Watch::default().look(look, &windows, &profile()).unwrap();
    }
    assert!(!shared.borrow().calls.iter().any(|call| call.contains("nvidia")));
}
#[test]
fn sem_docker_rodando_nao_chama_o_docker_que_o_ligaria() {
    let (windows, machine) = start(Machine { running: vec!["Ubuntu"], ..machine() });
    assert!(windows.query().unwrap().containers.is_empty());
    assert!(!machine.borrow().calls.iter().any(|call| call.contains("docker")));
}
#[test]
fn ranking_mostra_o_ambiente_e_os_aplicativos_sem_repetir_a_vm() {
    let (windows, shared) = start(Machine {
        running: vec!["Ubuntu"],
        processes: BUSY.into(),
        containers: "db|/srv/compose.yaml\n".into(),
        ..machine()
    });
    let all = windows.ranking();
    let list =
        |items: &[workmode_core::Heavy]| items.iter().map(|h| format!("{} {}", h.name, h.mb)).collect::<Vec<_>>();
    assert_eq!(list(&all.environment), ["db 1536", "claude 700"]);
    assert_eq!(list(&all.computer), ["Code 700"]);
    assert_eq!((all.cache_mb, all.problems.len()), (Some(1000), 0));
    // Uma parte que falha não esconde a outra
    for (fails_on, environment, computer) in [("rss=", 0, 1), ("WorkingSetPrivate", 2, 0)] {
        shared.borrow_mut().fails_on = fails_on;
        let all = windows.ranking();
        assert_eq!(
            (all.environment.len(), all.computer.len(), all.problems.len()),
            (environment, computer, 1),
            "{fails_on}"
        );
    }
}
#[test]
fn liberar_nao_fecha_nada_e_espera_a_vm_devolver_a_memoria() {
    let (mut windows, shared) = start(Machine {
        running: vec!["Ubuntu"],
        processes: BUSY.into(),
        containers: "db|/srv/compose.yaml\n".into(),
        ollama: Some(MODEL.into()),
        memory: "6000 2200 3000 32000",
        ..machine()
    });
    let result = reclaim::run(&mut windows, &mut |_| {}).unwrap();
    assert!(result.steps.iter().all(|step| step.status == Status::Done), "{result:?}");
    assert_eq!(result.steps.last().unwrap().apps, Some(14));
    assert_eq!((result.vram_before_mb, result.vram_after_mb), (Some(5000), Some(300)));
    let memory = |usage: Option<Usage>| (usage.unwrap().vm_resident_mb, usage.unwrap().available_mb);
    assert_eq!((memory(result.before), memory(result.after)), ((2200, 6000), (1200, 12000)));
    let text = text::reclaimed(&result, false).join("\n");
    for line in [
        "Memória da VM: 2200 MB -> 1200 MB (-1000 MB)",
        "Memória livre no PC: 6000 MB -> 12000 MB (+6000 MB)",
        "Memória de vídeo em uso: 5000 MB -> 300 MB (-4700 MB)",
        "14 aplicativos enxugados.",
        "voltam quando eles as usam",
    ] {
        assert!(text.contains(line), "{line}: {text}");
    }
    let machine = shared.borrow();
    assert_eq!((machine.containers.as_str(), machine.running.len()), ("db|/srv/compose.yaml\n", 1));
    for word in ["stop", "kill", "--terminate", "--shutdown"] {
        assert!(!machine.calls.iter().any(|call| call.contains(word)), "{word}: {:?}", machine.calls);
    }
}
#[test]
fn liberar_com_a_distro_parada_nao_a_liga_e_uma_falha_nao_impede_o_resto() {
    let (mut windows, shared) = start(machine());
    let result = reclaim::run(&mut windows, &mut |_| {}).unwrap();
    assert_eq!(result.steps.len(), 1);
    assert!(shared.borrow().running.is_empty());
    assert!(matches!(windows.reclaim(&Step::DropCaches), Ok(Answer::Skipped(_))));
    assert!(shared.borrow().running.is_empty());

    for fails_on in ["drop_caches", "enxugar", "sync"] {
        let (mut windows, _) = start(Machine { running: vec!["Ubuntu"], fails_on, ..machine() });
        let result = reclaim::run(&mut windows, &mut |_| {}).unwrap();
        let done = result.steps.iter().filter(|step| step.status == Status::Done).count();
        assert!(result.failed() && done == 1, "{fails_on}: {result:?}");
        assert!(text::reclaimed(&result, false).iter().any(|line| line.starts_with("Falha ao")));
    }
    // O kernel que não junta os pedaços livres só devolve menos
    let (mut windows, _) = start(Machine { running: vec!["Ubuntu"], fails_on: "compact_memory", ..machine() });
    assert!(!reclaim::run(&mut windows, &mut |_| {}).unwrap().failed());
}
#[test]
fn ranking_com_a_distro_parada_nao_a_liga() {
    let (windows, shared) = start(machine());
    let all = windows.ranking();
    assert_eq!((all.environment.len(), all.cache_mb, all.computer.len()), (0, None, 1));
    assert!(shared.borrow().running.is_empty());
}
#[test]
fn o_que_nao_pode_ser_lido_e_erro_e_nunca_lista_vazia() {
    for fails_on in ["--list --quiet", "--exec ps", "--exec docker", "ollama"] {
        let (windows, _) = start(Machine { running: vec!["Ubuntu"], processes: BUSY.into(), fails_on, ..machine() });
        let error = windows.query().unwrap_err();
        assert!(error.contains("falha forcada"), "{fails_on}: {error}");
    }
    let (windows, _) = start(Machine { ollama: Some("<html>".into()), ..machine() });
    assert!(windows.query().unwrap_err().contains("Ollama"));
}
#[test]
fn medida_ilegivel_e_erro() {
    let (windows, _) = start(Machine { memory: "9000 2200 3000 32000\r\n", ..machine() });
    let expected =
        Usage { available_mb: 9000, total_mb: 32000, vm_resident_mb: 2200, vm_private_mb: 3000, ..Usage::default() };
    assert_eq!(windows.measure().unwrap(), expected);
    for memory in ["", "9000 1", "9000 1 2"] {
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

fn working() -> Machine {
    Machine {
        running: vec!["Ubuntu", "Debian"],
        processes: BUSY.into(),
        containers: "db|/srv/compose.yaml\nweb|\n".into(),
        ollama: Some(MODEL.into()),
        ..machine()
    }
}
fn changes(shared: &Rc<RefCell<Machine>>) -> Vec<String> {
    let words = ["docker stop", "/api/generate", "--terminate", "--shutdown", "--unregister", "kill", "rm "];
    let calls = shared.borrow().calls.clone();
    calls.into_iter().filter(|call| words.iter().any(|word| call.contains(word))).collect()
}

#[test]
fn off_para_descarrega_e_encerra_so_a_distro_do_perfil() {
    let (mut windows, shared) = start(working());
    follow(&mut windows, Command::Off).unwrap();
    assert_eq!(
        changes(&shared),
        [
            "wsl.exe -d Ubuntu --cd / --exec timeout 30 docker stop -t -1 db",
            "wsl.exe -d Ubuntu --cd / --exec timeout 30 docker stop -t -1 web",
            r#"ollama 11434 POST /api/generate{"keep_alive":0,"model":"bge-m3:latest"}"#,
            "wsl.exe --terminate Ubuntu",
        ]
    );
    assert_eq!(shared.borrow().running, ["Debian"]);
}
#[test]
fn pause_deixa_a_distro_ligada() {
    let (mut windows, shared) = start(working());
    follow(&mut windows, Command::Pause).unwrap();
    let now = windows.query().unwrap();
    assert_eq!((now.state(&with_service()), now.models.len()), (State::Paused, 0));
    assert!(!changes(&shared).iter().any(|call| call.contains("--terminate")));
}
#[test]
fn conteiner_que_nao_para_ou_volta_impede_encerrar_a_distro() {
    let (mut windows, shared) = start(Machine { stubborn: "web", ..working() });
    let error = follow(&mut windows, Command::Off).unwrap_err();
    assert!(error.contains("não parou em 30 s") && error.contains("docker kill web"), "{error}");
    assert_eq!(shared.borrow().running, ["Ubuntu", "Debian"]);
    assert_eq!(shared.borrow().containers, "web|\n");

    let (mut windows, shared) = start(Machine { late: "novo|\n", ..working() });
    assert!(follow(&mut windows, Command::Off).unwrap_err().contains("rodando de novo (novo"));
    assert_eq!(shared.borrow().running, ["Ubuntu", "Debian"]);
}
#[test]
fn encerrar_o_que_ja_parou_nao_liga_a_distro_de_novo() {
    let (mut windows, shared) = start(machine());
    windows.execute(&Action::TerminateDistro { distro: "Ubuntu".into() }).unwrap();
    assert!(changes(&shared).is_empty() && shared.borrow().running.is_empty());
}
#[test]
fn depois_do_off_espera_a_vm_parar_para_medir() {
    let (mut windows, shared) = start(Machine { running: vec!["Ubuntu"], ..working() });
    follow(&mut windows, Command::Off).unwrap();
    assert_eq!(windows.measure_after_off().unwrap().available_mb, 9000);
    assert_eq!(shared.borrow().clock, Duration::from_secs(60));

    // Com outra distro ligada, ou com a VM que não para, mede assim mesmo
    let (mut windows, shared) = start(working());
    follow(&mut windows, Command::Off).unwrap();
    assert_eq!(windows.measure_after_off().unwrap().vm_resident_mb, 2200);
    assert_eq!(shared.borrow().clock, Duration::ZERO);
    let (mut windows, _) = start(Machine { running: vec!["Ubuntu"], vm_idle: Duration::from_secs(999), ..working() });
    follow(&mut windows, Command::Off).unwrap();
    assert_eq!(windows.measure_after_off().unwrap().vm_resident_mb, 2200);
}

/// Derruba o comando em cada um dos pedidos ao sistema, um por vez. Devolve quantos pontos de queda testou.
fn crash_everywhere(
    command: Command,
    from: fn() -> Machine,
    check: fn(&Machine),
    done: fn(&Snapshot) -> bool,
) -> usize {
    for dies_at in 0.. {
        let (mut windows, shared) = start(Machine { dies_at, ..from() });
        let result = follow(&mut windows, command);
        check(&shared.borrow());
        if result.is_ok() {
            return dies_at;
        }
        // De volta: o status consegue explicar, e repetir o comando termina o serviço
        shared.borrow_mut().dies_at = usize::MAX;
        let now = windows.query().unwrap();
        now.notes(&with_service(), &windows.measure().unwrap());
        follow(&mut windows, command).unwrap_or_else(|error| panic!("queda em {dies_at}: {error}"));
        assert!(done(&windows.query().unwrap()), "queda em {dies_at}");
        check(&shared.borrow());
    }
    unreachable!()
}
/// O que protege os dados: a distro só é encerrada depois de todos os contêineres pararem, e nada é morto ou apagado.
fn data_is_safe(machine: &Machine) {
    let position = |text: &str| machine.calls.iter().position(|call| call.contains(text));
    if let Some(terminate) = position("--terminate") {
        for stop in ["docker stop -t -1 db", "docker stop -t -1 web"] {
            assert!(position(stop).is_some_and(|stop| stop < terminate), "{:?}", machine.calls);
        }
    }
    for forbidden in ["--shutdown", "--unregister", "docker kill", "docker rm", " down", "prune"] {
        assert_eq!(position(forbidden), None);
    }
}
#[test]
fn queda_em_qualquer_ponto_do_off_nao_perde_dados_e_repetir_conclui() {
    let points = crash_everywhere(Command::Off, working, data_is_safe, |now| {
        now.distro == Distro::Stopped && now.models.is_empty()
    });
    assert!(points > 10, "{points}");
}
#[test]
fn queda_em_qualquer_ponto_do_pause_ou_do_on_nao_perde_dados_e_repetir_conclui() {
    let paused = |now: &Snapshot| now.state(&with_service()) == State::Paused;
    assert!(crash_everywhere(Command::Pause, working, data_is_safe, paused) > 6);
    let on = |now: &Snapshot| now.held && now.state(&with_service()) == State::On;
    assert!(crash_everywhere(Command::On, machine, data_is_safe, on) > 6);
}

fn entered(shared: &Rc<RefCell<Machine>>) -> usize {
    shared.borrow().calls.iter().filter(|call| call.contains("--exec")).count()
}
#[test]
fn acompanhar_por_24_horas_quase_nunca_entra_em_distro_ligada_so_por_um_terminal() {
    let (windows, shared) = start(Machine { running: vec!["Ubuntu"], processes: BUSY.into(), ..machine() });
    let (mut watch, profile) = (Watch::default(), profile());
    let mut entries = vec![];
    for minute in 0..24 * 60 {
        let before = entered(&shared);
        assert_eq!(watch.next(), Look::Light);
        assert_eq!(watch.look(watch.next(), &windows, &profile).unwrap().state, State::On);
        if entered(&shared) > before {
            entries.push(minute);
        }
    }
    // Uma distro sem uso para em menos de um minuto: 10 entre duas entradas não a impedem
    assert!(entries[0] == 0 && entries.windows(2).all(|pair| pair[1] - pair[0] == 10), "{entries:?}");
}
#[test]
fn consulta_leve_lembra_que_esta_pausado_e_percebe_o_que_mudou_por_fora() {
    let (mut windows, shared) = start(machine());
    follow(&mut windows, Command::On).unwrap();
    follow(&mut windows, Command::Pause).unwrap();
    shared.borrow_mut().processes = IDLE.into();
    let (mut watch, profile) = (Watch::default(), with_service());
    for _ in 0..10 {
        let view = watch.look(watch.next(), &windows, &profile).unwrap();
        assert!(view.state == State::Paused && view.notes[0].contains("nada mantém"), "{view:?}");
    }
    // Parou e voltou: o que se sabia não vale mais
    shared.borrow_mut().running.clear();
    assert_eq!(watch.look(watch.next(), &windows, &profile).unwrap().state, State::Off);
    shared.borrow_mut().running = vec!["Ubuntu"];
    shared.borrow_mut().processes = BUSY.into();
    shared.borrow_mut().containers = "db|/a.yaml\n".into();
    assert_eq!(watch.look(watch.next(), &windows, &profile).unwrap().state, State::On);
}
#[test]
fn consulta_que_falha_dentro_da_distro_nao_vira_laco() {
    let broken = Machine { running: vec!["Ubuntu"], processes: BUSY.into(), fails_on: "--exec ps", ..machine() };
    let (windows, shared) = start(broken);
    let (mut watch, profile) = (Watch::default(), profile());
    assert!(watch.look(watch.next(), &windows, &profile).is_err());
    let after = entered(&shared);
    for _ in 0..9 {
        assert_eq!(watch.look(watch.next(), &windows, &profile).unwrap().state, State::On);
    }
    assert_eq!(entered(&shared), after);
    assert!(watch.look(watch.next(), &windows, &profile).is_err());
}
#[test]
fn acompanhar_por_completo_so_enquanto_o_workmode_mantem_a_distro_ligada() {
    let (mut windows, shared) = start(machine());
    let mut watch = Watch::default();
    assert_eq!(watch.look(watch.next(), &windows, &with_service()).unwrap().state, State::Off);
    assert_eq!(entered(&shared), 0);
    follow(&mut windows, Command::On).unwrap();
    watch.look(Look::Full, &windows, &with_service()).unwrap();
    assert_eq!(watch.next(), Look::Full);
    follow(&mut windows, Command::Pause).unwrap();
    assert_eq!(watch.look(watch.next(), &windows, &with_service()).unwrap().state, State::Paused);

    // A sessão que mantinha ligada caiu: a consulta que descobre isso é a última a entrar
    shared.borrow_mut().processes = IDLE.into();
    watch.look(watch.next(), &windows, &with_service()).unwrap();
    let last = entered(&shared);
    watch.look(watch.next(), &windows, &with_service()).unwrap();
    assert_eq!((watch.next(), entered(&shared)), (Look::Light, last));

    // Erro também volta para a leve
    shared.borrow_mut().fails_on = "--list";
    assert!(watch.look(Look::Full, &windows, &with_service()).is_err());
    assert_eq!(watch.next(), Look::Light);
}
#[test]
fn consulta_leve_explica_a_distro_parada() {
    let (windows, _) = start(Machine { running: vec!["Debian"], memory: "9000 1800 2000 32000", ..machine() });
    let view = Watch::default().look(Look::Light, &windows, &profile()).unwrap();
    assert!(view.state == State::Off && view.notes.join(" ").contains("outra distro (Debian)"));
}
#[test]
fn servidor_do_ollama_acompanha_o_ambiente_so_quando_o_workmode_cuida_dele() {
    let (mut windows, shared) = start(machine());
    assert_eq!(windows.server(), Ok(Some(Server { at_login: true, ..Server::default() })));
    assert_eq!(windows.query().unwrap().server, None);
    ollama::control(&mut windows, true).unwrap();
    assert!(!shared.borrow().at_login && shared.borrow().ollama.is_none(), "mudar quem cuida não liga nada");
    ollama::control(&mut windows, false).unwrap();
    assert!(shared.borrow().at_login);

    let mut windows = windows.managing(true);
    for (command, last, on) in [(Command::On, Action::StartServer, true), (Command::Off, Action::StopServer, false)] {
        let now = windows.query().unwrap();
        let plan = plan(command, &now, &profile()).unwrap();
        assert!(plan.actions.contains(&last), "{command:?}: {:?}", plan.actions);
        windows.execute(&last).unwrap();
        assert_eq!(windows.query().unwrap().server, Some(on));
    }
}
#[test]
fn ollama_que_nao_e_desta_conta_nao_e_controlado() {
    let (windows, shared) = start(Machine { has_ollama: false, ..machine() });
    assert_eq!(windows.server(), Ok(None));
    shared.borrow_mut().ollama = Some(MODEL.into());
    assert!(ollama::ready(&windows).unwrap_err().contains("não foi instalado nesta conta"));
}

/// No Windows descartável do GitHub, com o atalho, o registro e programas de verdade. Fora dele, mexeria no Ollama de quem roda os testes.
#[cfg(windows)]
#[test]
fn inicio_automatico_e_processos_de_verdade() {
    if std::env::var_os("GITHUB_ACTIONS").is_none() {
        return;
    }
    let profile = profile();
    let windows = Windows::new(crate::system::Real::new(), &profile);
    let run = |script: &str| {
        let text = windows.ollama(script).unwrap_or_else(|error| panic!("{error}: {script}"));
        text.trim().to_string()
    };
    assert_eq!(run(OLLAMA_LOOK), "False False", "este computador não pode ter o Ollama");
    run(r"$null = New-Item -ItemType Directory -Force $folder
        if (-not (Test-Path $run)) { $null = New-Item $run }
        Copy-Item (Join-Path $env:SystemRoot 'System32\ping.exe') $program
        Copy-Item $program (Join-Path $folder 'ollama.exe')
        $new = (New-Object -ComObject WScript.Shell).CreateShortcut($link); $new.TargetPath = $program; $new.Arguments = '-t 127.0.0.1'
        $new.Save()
        Set-ItemProperty $run 'Ollama' ('{0}{1}{0} --x' -f [char]34, $program)
        Set-ItemProperty $run 'Outro' 'C:\outro.exe'");
    assert_eq!(run(OLLAMA_LOOK), "True True");
    run(OLLAMA_BY_HAND);
    assert_eq!(run(OLLAMA_LOOK), "True False");
    run(OLLAMA_BY_HAND);
    // Desligado, ele abre pelo atalho guardado, com as opções dele
    assert!(run(OLLAMA_OPENS).ends_with(r"workmode\ollama\Ollama.lnk"));
    run(OLLAMA_AT_LOGIN);
    let back = run(r"$old = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
        '{0}|{1}|{2}' -f $old.Arguments, (Get-ItemPropertyValue $run 'Ollama'), (Get-ItemPropertyValue $run 'Outro')");
    assert!(back.starts_with("-t 127.0.0.1|\"") && back.ends_with("ollama app.exe\" --x|C:\\outro.exe"), "{back}");
    assert_eq!(run(OLLAMA_LOOK), "True True");
    // Desativado no Gerenciador de Tarefas conta como desativado, e ligar de novo desfaz isso
    run(r"Remove-ItemProperty $run 'Ollama'
        $null = New-Item -Force (Join-Path $off 'StartupFolder')
        Set-ItemProperty (Join-Path $off 'StartupFolder') 'Ollama.lnk' ([byte[]](3,0,0,0,0,0,0,0,0,0,0,0)) -Type Binary");
    assert_eq!(run(OLLAMA_LOOK), "True False");
    run(OLLAMA_AT_LOGIN);
    assert_eq!(run(OLLAMA_LOOK), "True True");

    let count = r"'{0} {1}' -f @(Get-Process 'ollama app', 'ollama' -ErrorAction SilentlyContinue).Count, @(Get-Process ping -ErrorAction SilentlyContinue).Count";
    let open = format!(
        "foreach ($name in $program, (Join-Path $folder 'ollama.exe'), 'ping.exe') {{ Start-Process $name '-n 300 127.0.0.1' }}; Start-Sleep 2; {count}"
    );
    assert_eq!(run(&open), "2 1");
    run(OLLAMA_STOP);
    assert_eq!(run(&format!("Start-Sleep 1; {count}")), "0 1", "só o que está na pasta dele");
    run(
        r"Get-Process ping | Stop-Process; Remove-Item -Recurse $folder; Remove-Item $link; Remove-ItemProperty $run 'Outro'",
    );
}
#[test]
fn terminal_abre_na_distro_ligada_e_nunca_a_liga() {
    let (windows, shared) = start(machine());
    assert!(windows.open(&Folder::root(), Tool::Terminal).unwrap_err().contains("desligada"));
    assert!(shared.borrow().running.is_empty() && !shared.borrow().calls.iter().any(|call| call.contains("-d ")));

    let (windows, shared) = start(Machine { running: vec!["Ubuntu"], ..machine() });
    windows.open(&Folder::root(), Tool::Terminal).unwrap();
    let last = || shared.borrow().calls.last().unwrap().clone();
    assert_eq!(last(), r"abrir wt.exe new-tab|wsl.exe|-d|Ubuntu|--cd|/home/ana/a\;b None false");
    shared.borrow_mut().fails_on = "wt.exe";
    windows.open(&Folder::root(), Tool::Terminal).unwrap();
    assert_eq!(last(), "abrir wsl.exe -d|Ubuntu|--cd|/home/ana/a;b None true");
}
#[test]
fn lazygit_abre_na_pasta_do_projeto_e_o_nome_dela_e_so_um_argumento() {
    let (windows, shared) = start(Machine { running: vec!["Ubuntu"], ..machine() });
    let open = |folder| {
        let result = windows.open(&Folder::parse(folder).unwrap(), Tool::Lazygit);
        (result, shared.borrow().calls.last().unwrap().clone())
    };
    let run = "--exec|bash|-lic|export PATH=$PATH:$HOME/.local/bin && exec lazygit";
    assert_eq!(
        open("loja; rm").1,
        format!(r"abrir wt.exe new-tab|wsl.exe|-d|Ubuntu|--cd|/home/ana/loja\; rm|{run} None false")
    );
    // Com aspas no nome, sem passar pelo Terminal
    assert_eq!(open("a \"b\"").1, format!("abrir wsl.exe -d|Ubuntu|--cd|/home/ana/a \"b\"|{run} None true"));
    let (result, last) = open("sem/lazygit");
    assert!(result.unwrap_err().contains("não está instalado") && !last.starts_with("abrir"));
}
#[test]
fn projetos_sao_lidos_em_uma_entrada_so_e_nunca_ligam_a_distro() {
    let (windows, shared) = start(machine());
    assert!(windows.repositories().unwrap_err().contains("desligada"));
    assert!(shared.borrow().running.is_empty() && !shared.borrow().calls.iter().any(|call| call.contains("-d ")));

    let (windows, shared) = start(Machine { running: vec!["Ubuntu"], ..machine() });
    let all = windows.repositories().unwrap();
    assert_eq!((all.lazygit, all.projects[0].folder.path()), (true, "loja"));
    assert_eq!(shared.borrow().calls.iter().filter(|call| call.contains("-d Ubuntu")).count(), 1);
}
