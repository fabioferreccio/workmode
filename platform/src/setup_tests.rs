//! A preparação contra um Windows e um Linux falsos.

use super::*;
use crate::system::Output;
use crate::system::Trouble;
use std::cell::{Cell, RefCell};
use std::fs;
use std::rc::Rc;

type Reply = Box<dyn Fn(&str) -> Result<Output, String>>;

#[derive(Clone)]
struct Fake {
    calls: Rc<RefCell<Vec<String>>>,
    reply: Rc<Reply>,
    ollama: Option<&'static str>,
    clock: Rc<Cell<u64>>,
}
impl Fake {
    fn new(reply: impl Fn(&str) -> Result<Output, String> + 'static) -> Self {
        Self { calls: Rc::default(), reply: Rc::new(Box::new(reply)), ollama: None, clock: Rc::default() }
    }
    fn calls(&self) -> String {
        self.calls.borrow().join("\n")
    }
}
fn out(code: i32, text: &str) -> Result<Output, String> {
    Ok(Output { code, stdout: text.into(), stderr: vec![] })
}
impl System for Fake {
    fn run(&self, program: &str, args: &[&str], _: Duration) -> Result<Output, Trouble> {
        let call = format!("{program} {}", args.join(" "));
        self.calls.borrow_mut().push(call.clone());
        (self.reply)(&call).map_err(Trouble::Other)
    }
    fn show(&self, program: &str, args: &[&str], own_window: bool) -> Result<i32, String> {
        let window = if own_window { "própria" } else { "atual" };
        self.calls.borrow_mut().push(format!("[janela {window}] {program} {}", args.join(" ")));
        Ok(0)
    }
    fn launch(&self, program: &str, _: &[&str], _: Option<&str>, _: bool) -> Result<(), String> {
        panic!("{program}: preparar não abre outro terminal")
    }
    fn ollama(&self, _: u16, _: &str, _: &str, _: &str) -> Result<Option<String>, String> {
        Ok(self.ollama.map(String::from))
    }
    fn trim_apps(&self) -> Result<usize, String> {
        Err("não usado".into())
    }
    fn apps(&self) -> Result<Vec<String>, String> {
        panic!("preparar não lista programas")
    }
    fn end_app(&self, name: &str) -> Result<workmode_core::Ended, String> {
        panic!("{name}: preparar não encerra programas")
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
        Duration::from_secs(self.clock.get())
    }
    fn sleep(&self, time: Duration) {
        self.clock.set(self.clock.get() + time.as_secs());
    }
}

fn windows(system: Fake, local: &Path) -> WindowsSetup<Fake> {
    WindowsSetup {
        system,
        script: r"C:\Pasta d'Ana\setup\setup.ps1".into(),
        profile: r"C:\Users\ana\perfil.json".into(),
        distro: "Ubuntu".into(),
        ollama_port: 11434,
        local: local.into(),
        entry: "Teste".into(),
        resume: r#""C:\w.exe" --preparar"#.into(),
        own_terminal: true,
    }
}
fn list(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn simular_usa_o_dry_run_e_le_mesmo_com_pendencias() {
    let fake = Fake::new(|_| out(2, "\u{feff}[ausente]     wsl            falta\r\nResumo: 0 alterado(s)\r\n"));
    let report = windows(fake.clone(), Path::new("/x")).simulate().unwrap();
    assert_eq!((report.items.len(), report.manual), (1, false));
    assert_eq!(
        fake.calls(),
        r"powershell.exe -NoProfile -ExecutionPolicy Bypass -File C:\Pasta d'Ana\setup\setup.ps1 -ProfilePath C:\Users\ana\perfil.json -DryRun"
    );
    let fake = Fake::new(|_| out(1, "ERRO: Perfil inválido\r\n"));
    assert!(windows(fake, Path::new("/x")).simulate().unwrap_err().contains("Perfil inválido"));
}
#[test]
fn a_etapa_de_maquina_pede_administrador_e_le_o_log_novo() {
    let local = std::env::temp_dir().join(format!("workmode-maquina-{}", std::process::id()));
    let logs = local.join("setup-dev-ia").join("logs");
    fs::create_dir_all(&logs).unwrap();
    fs::write(logs.join("20260101-000000.log"), "velho").unwrap();
    let folder = logs.clone();
    let fake = Fake::new(move |_| {
        fs::write(folder.join("20270101-000000.log"), "novo").unwrap();
        out(0, "")
    });
    let ran = windows(fake.clone(), &local).apply_machine(&list(&["wsl", "edge"]), &list(&["edge"])).unwrap();
    assert_eq!(ran, Elevated::Ran(Ok("novo".into())));
    let calls = fake.calls();
    assert!(calls.contains("-Verb RunAs") && calls.contains(r#"-File "C:\Pasta d''Ana\setup\setup.ps1""#), "{calls}");
    assert!(calls.contains("-Apply -Only wsl,edge -Overwrite edge'"), "{calls}");

    // Sem log novo, o setup nem começou nesta conta
    let fake = Fake::new(|_| out(0, ""));
    let Elevated::Ran(Err(why)) = windows(fake, &local).apply_machine(&list(&["wsl"]), &[]).unwrap() else { panic!() };
    assert!(why.contains("mesma conta"));
    let fake = Fake::new(|_| out(DENIED, ""));
    assert_eq!(windows(fake, &local).apply_machine(&list(&["wsl"]), &[]), Ok(Elevated::Denied));
    fs::remove_dir_all(&local).unwrap();
}
#[test]
fn a_parte_da_conta_abre_um_terminal_sem_administrador() {
    let fake = Fake::new(|_| out(0, ""));
    let mut setup = windows(fake.clone(), Path::new("/x"));
    setup.apply_account(&list(&["distro"]), &[]).unwrap();
    setup.create_linux_user().unwrap();
    let calls = fake.calls();
    assert!(calls.contains("[janela própria] powershell.exe") && calls.contains("-Apply -Only distro\n"), "{calls}");
    assert!(calls.ends_with("[janela própria] wsl.exe -d Ubuntu --cd ~") && !calls.contains("RunAs"), "{calls}");
    setup.own_terminal = false;
    setup.apply_account(&list(&["distro"]), &[]).unwrap();
    assert!(fake.calls().contains("[janela atual] powershell.exe"));
}
#[test]
fn nome_estranho_de_componente_nao_chega_ao_powershell() {
    let fake = Fake::new(|_| out(0, ""));
    let mut setup = windows(fake.clone(), Path::new("/x"));
    assert!(setup.apply_machine(&list(&["wsl'; calc"]), &[]).is_err());
    assert!(setup.apply_account(&[], &list(&["a b"])).is_err());
    assert!(fake.calls().is_empty());
    assert_eq!(quote("d'Ana \u{2019}x"), "'d''Ana \u{2019}\u{2019}x'");
}
#[test]
fn usuario_do_ubuntu_existe_quando_nao_abre_como_root() {
    for (id, exists) in [("0\n", false), ("1000\n", true)] {
        let fake = Fake::new(move |_| out(0, id));
        assert_eq!(windows(fake, Path::new("/x")).linux_user_exists(), Ok(exists));
    }
    assert!(windows(Fake::new(|_| out(1, "")), Path::new("/x")).linux_user_exists().is_err());
}
#[test]
fn abrir_o_ollama_espera_mas_nao_trava() {
    let fake = Fake::new(|_| out(1, "")); // o explorer.exe devolve 1 mesmo quando dá certo
    windows(fake.clone(), Path::new("/x")).open_ollama().unwrap();
    assert!(fake.calls().contains("ollama app.exe") && fake.clock.get() >= 60);
}
#[test]
fn agenda_com_as_aspas_e_cancela_so_o_que_existe() {
    let fake = Fake::new(|_| out(0, ""));
    let mut setup = windows(fake.clone(), Path::new("/x"));
    setup.schedule().unwrap();
    assert!(fake.calls().contains(r#"RunOnce /v Teste /t REG_SZ /d "C:\w.exe" --preparar /f"#));
    setup.unschedule().unwrap();
    assert!(fake.calls().contains("delete"));
    setup.resume = "x".repeat(261);
    assert!(setup.schedule().unwrap_err().contains("longo"));

    let fake = Fake::new(|_| out(1, ""));
    windows(fake.clone(), Path::new("/x")).unschedule().unwrap();
    assert!(!fake.calls().contains("delete"));
    let fake = Fake::new(|call| out(i32::from(call.contains("delete")), ""));
    assert!(windows(fake, Path::new("/x")).unschedule().unwrap_err().contains("cancelar"));
}

/// O registro de verdade, com um nome que só este teste usa.
#[cfg(windows)]
#[test]
fn run_once_de_verdade_guarda_o_comando_inteiro_e_some_ao_cancelar() {
    let real = || crate::system::Real::new();
    let mut setup = WindowsSetup {
        system: real(),
        script: PathBuf::new(),
        profile: PathBuf::new(),
        distro: String::new(),
        ollama_port: 1,
        local: PathBuf::new(),
        entry: format!("WorkmodeTeste{}", std::process::id()),
        resume: r#""C:\Pasta com espaço\w.exe" setup --profile "C:\a b.json""#.into(),
        own_terminal: true,
    };
    setup.unschedule().unwrap();
    setup.schedule().unwrap();
    let key = format!("(Get-ItemProperty 'HKCU:\\{}').{}", RUN_ONCE.split_once('\\').unwrap().1, setup.entry);
    let read = format!("[Console]::OutputEncoding = [Text.Encoding]::UTF8; {key}");
    let output = real().run("powershell.exe", &["-NoProfile", "-Command", &read], QUERY_LIMIT).unwrap();
    let saved = String::from_utf8(output.stdout).unwrap();
    setup.unschedule().unwrap();
    assert_eq!(saved.trim_start_matches('\u{feff}').trim(), setup.resume);
    assert_ne!(real().run("reg.exe", &["query", RUN_ONCE, "/v", &setup.entry], QUERY_LIMIT).unwrap().code, 0);
}

fn linux(compose: bool, gnome: bool, fake: Fake) -> LinuxSetup<Fake> {
    let files = if compose { r#"["/a.yml"]"# } else { "[]" };
    let text = include_str!("../../config/primary.example.json");
    let text = text.replace("\"composeFiles\": []", &format!("\"composeFiles\": {files}"));
    LinuxSetup { system: fake, profile: Profile::parse(&text).unwrap(), gnome }
}
fn states(setup: &LinuxSetup<Fake>) -> Vec<(String, Found)> {
    setup.simulate().unwrap().items.into_iter().map(|item| (item.name, item.state)).collect()
}
fn named(items: &[(&str, Found)]) -> Vec<(String, Found)> {
    items.iter().map(|(name, state)| (name.to_string(), *state)).collect()
}
const UP: &str = "1 0 ? /sbin/init\n5 1 ? /usr/bin/dockerd\n";

#[test]
fn linux_sem_docker_so_impede_quem_tem_servicos_nele() {
    let absent = |call: &str| if call.starts_with("docker") { Err("não existe".into()) } else { out(0, UP) };
    assert_eq!(
        states(&linux(true, false, Fake::new(absent))),
        named(&[("docker", Found::Failed), ("ollama", Found::Absent)])
    );
    assert_eq!(states(&linux(false, false, Fake::new(absent)))[0].1, Found::Absent);
}
#[test]
fn linux_com_docker_parado_nao_o_liga() {
    let fake = Fake::new(|call| out(0, if call.starts_with("ps") { "1 0 ? /sbin/init\n" } else { "v" }));
    let setup = linux(true, false, Fake { ollama: Some("{}"), ..fake.clone() });
    assert_eq!(states(&setup), named(&[("docker", Found::Ok), ("compose", Found::Ok), ("ollama", Found::Ok)]));
    assert!(!fake.calls().contains("docker version"));
}
#[test]
fn linux_explica_falta_de_acesso_e_a_extensao_do_gnome() {
    let fake = Fake::new(|call| match call {
        call if call.starts_with("timeout") => {
            Ok(Output { code: 1, stderr: b"permission denied".to_vec(), ..Output::default() })
        }
        call if call.starts_with("gdbus") => out(0, "(<false>,)"),
        call if call.starts_with("ps") => out(0, UP),
        _ => out(0, "v"),
    });
    let report = linux(true, true, fake).simulate().unwrap();
    assert!(report.items[0].state == Found::Failed && report.items[0].detail.contains("grupo docker"));
    assert!(report.items[3].name == "icone" && report.items[3].state == Found::Absent);
}
