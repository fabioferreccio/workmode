//! A CLI inteira contra uma plataforma falsa, que só registra o que faria.

use super::*;
use serde_json::Value;
use std::cell::RefCell;
use std::rc::Rc;
use workmode_core::memory::reclaim::Answer;
use workmode_core::projects::git;
use workmode_core::{Action, Container, Ended, Glance, Gpu, Heavy, Loaded, Lock, Program, Session, SessionKind, Way};
use workmode_core::{
    Activity, Environment, Launcher, MemoryProbe, MemoryReclaimer, Programs, Repositories, VirtualDisk,
};
use workmode_core::{Folder, Tool};

const PROFILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../config/primary.example.json");

struct World {
    /// A resposta do sistema, como [`git::parse`] a recebe.
    repositories: &'static str,
    opened: Vec<String>,
    snapshot: Snapshot,
    available_mb: u64,
    done: Vec<Action>,
    reclaimed: usize,
    /// Texto da ação que deve falhar.
    fails_on: &'static str,
    query_fails: bool,
    measure_fails: bool,
    /// Outro programa está no meio de uma operação.
    locked: bool,
    programs: Vec<Program>,
    /// Processos que não atendem ao pedido de fechar.
    stubborn: usize,
    compacted: bool,
    server: Option<Server>,
    /// Memória que a VM ainda ocupa depois do `off`.
    vm_left_mb: u64,
}

struct Fake(Rc<RefCell<World>>);

impl Environment for Fake {
    fn query(&self) -> Result<Snapshot, String> {
        let world = self.0.borrow();
        if world.query_fails { Err("sem resposta do Docker".into()) } else { Ok(world.snapshot.clone()) }
    }
    fn glance(&self) -> Result<Glance, String> {
        let now = self.query()?;
        Ok(Glance { distro: now.distro, other_distros: now.other_distros })
    }
    fn server(&self) -> Result<Option<Server>, String> {
        Ok(self.0.borrow().server.clone())
    }
    fn lock(&self) -> Result<Lock, String> {
        if self.0.borrow().locked { Err("outra operação em andamento".into()) } else { Ok(Box::new(())) }
    }
    fn execute(&mut self, action: &Action) -> Result<(), String> {
        let mut world = self.0.borrow_mut();
        if !world.fails_on.is_empty() && action.to_string().contains(world.fails_on) {
            return Err("tempo esgotado".into());
        }
        world.done.push(action.clone());
        match action {
            Action::HoldDistro { .. } => {
                world.snapshot.distro = Distro::Running;
                world.snapshot.held = true;
            }
            Action::StopContainer { name, .. } => world.snapshot.containers.retain(|c| &c.name != name),
            Action::UnloadModel { name } => world.snapshot.models.retain(|m| m != name),
            Action::TerminateDistro { .. } => {
                world.snapshot.distro = Distro::Stopped;
                world.available_mb += 2500;
            }
            Action::StopService { name } => world.snapshot.services.retain(|s| s != name),
            Action::StartService { name } => world.snapshot.services.push(name.clone()),
            Action::WaitDocker | Action::ComposeUp { .. } => {}
            Action::StartServer | Action::StopServer => {
                world.server.as_mut().unwrap().running = *action == Action::StartServer;
            }
            Action::ServerAtLogin { on } => world.server.as_mut().unwrap().at_login = *on,
        }
        Ok(())
    }
}
impl MemoryProbe for Fake {
    fn measure(&self) -> Result<Usage, String> {
        let world = self.0.borrow();
        if world.measure_fails {
            return Err("contador indisponível".into());
        }
        Ok(Usage {
            available_mb: world.available_mb,
            total_mb: 32000,
            vm_resident_mb: 2200,
            vm_private_mb: 3000,
            containers_mb: None,
        })
    }
    fn measure_after_off(&self) -> Result<Usage, String> {
        let vm_resident_mb = self.0.borrow().vm_left_mb;
        Ok(Usage { vm_resident_mb, ..self.measure()? })
    }
    fn ranking(&self) -> Ranking {
        let heavy = |name: &str, mb| vec![Heavy { name: name.into(), mb, processes: 3, way: Some(Way::End) }];
        let problems = vec!["não deu para medir um deles".into()];
        Ranking { environment: heavy("postgres", 900), cache_mb: Some(1500), computer: heavy("msedge", 1200), problems }
    }
    fn loaded(&self) -> Vec<Loaded> {
        let models = &self.0.borrow().snapshot.models;
        models.iter().map(|name| Loaded { name: name.clone(), mb: 5000, vram_mb: 4700 }).collect()
    }
    fn gpus(&self) -> Result<Vec<Gpu>, String> {
        let used_mb = 300 + 4700 * self.0.borrow().snapshot.models.len() as u64;
        Ok(vec![Gpu { name: "Placa".into(), used_mb, total_mb: 6141 }])
    }
}
impl MemoryReclaimer for Fake {
    fn reclaim(&mut self, step: &reclaim::Step) -> Result<Answer, String> {
        let mut world = self.0.borrow_mut();
        if !world.fails_on.is_empty() && step.to_string().contains(world.fails_on) {
            return Err("tempo esgotado".into());
        }
        world.available_mb += 1000;
        world.reclaimed += 1;
        Ok(Answer::Done(14))
    }
}
impl Programs for Fake {
    fn programs(&self) -> Result<Vec<Program>, String> {
        Ok(self.0.borrow().programs.clone())
    }
    fn end(&mut self, place: Place, name: &str) -> Result<Ended, String> {
        let mut world = self.0.borrow_mut();
        let left = world.stubborn;
        world.programs.retain(|program| program.place != place || program.name != name);
        Ok(Ended { asked: 3, left })
    }
}
impl Activity for Fake {}
impl VirtualDisk for Fake {
    fn disk(&self) -> Result<Option<Disk>, String> {
        let world = self.0.borrow();
        let mb = if world.compacted { 29_798 } else { 43_827 };
        let disk = Disk { path: "ext4.vhdx".into(), mb, drive: "C:".into(), free_mb: 102_400, sparse: false };
        Ok((world.snapshot.distro != Distro::Native).then_some(disk))
    }
    fn compact(&mut self) -> Result<(), String> {
        self.0.borrow_mut().compacted = true;
        Ok(())
    }
}
impl Repositories for Fake {
    fn repositories(&self) -> Result<Projects, String> {
        let world = self.0.borrow();
        if world.snapshot.distro == Distro::Stopped {
            return Err("a distro Ubuntu está desligada. Ligue o ambiente antes".into());
        }
        Ok(git::parse(world.repositories))
    }
}
impl Launcher for Fake {
    fn open(&self, folder: &Folder, tool: Tool) -> Result<(), String> {
        self.0.borrow_mut().opened.push(format!("{tool} {}", folder.path()));
        Ok(())
    }
}

fn world(distro: Distro) -> Rc<RefCell<World>> {
    let snapshot = Snapshot {
        distro,
        held: false,
        inside_distro: false,
        other_distros: vec![],
        containers: vec![],
        sessions: vec![],
        services: vec![],
        models: vec![],
        server: None,
    };
    Rc::new(RefCell::new(World {
        repositories: "",
        opened: vec![],
        snapshot,
        programs: vec![],
        stubborn: 0,
        compacted: false,
        server: None,
        available_mb: 8000,
        done: vec![],
        reclaimed: 0,
        fails_on: "",
        query_fails: false,
        measure_fails: false,
        locked: false,
        vm_left_mb: 0,
    }))
}
fn busy() -> Rc<RefCell<World>> {
    let world = world(Distro::Running);
    {
        let snapshot = &mut world.borrow_mut().snapshot;
        snapshot.containers = vec![Container { name: "db".into(), compose_file: None }];
        snapshot.sessions = vec![Session { kind: SessionKind::Agent, name: "agente-1".into() }];
        snapshot.models = vec!["bge-m3:latest".into()];
    }
    world
}

/// Roda a CLI e devolve código, saída e erro.
fn cli(world: &Rc<RefCell<World>>, args: &str, confirm: Confirm) -> (u8, String, String) {
    let mut args: Vec<String> = args.split_whitespace().map(String::from).collect();
    if !args.iter().any(|a| a == "--profile") {
        args.extend(["--profile".into(), PROFILE.into()]);
    }
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut open = |_: &Profile| Ok(Box::new(Fake(world.clone())) as Box<dyn Platform>);
    let code = run(&args, &mut open, confirm, &mut crate::prepare::Real, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}
fn no_terminal(_: &str) -> Option<bool> {
    None
}
fn json(world: &Rc<RefCell<World>>, args: &str) -> (u8, Value) {
    let mut asks = |_: &str| -> Option<bool> { panic!("--json não pode perguntar") };
    let (code, out, err) = cli(world, &format!("{args} --json"), &mut asks);
    assert_eq!((err.as_str(), out.lines().count()), ("", 1), "{out}");
    (code, serde_json::from_str(&out).unwrap())
}

#[test]
fn versao_vem_do_arquivo_version() {
    let (code, out, _) = cli(&world(Distro::Stopped), "--version", &mut no_terminal);
    assert_eq!((code, out), (0, format!("workmode {}\n", include_str!("../../VERSION").trim())));
}
#[test]
fn ajuda_sai_com_zero() {
    let (code, out, _) = cli(&world(Distro::Stopped), "off --help", &mut no_terminal);
    assert!(code == 0 && out.contains("Uso: workmode"));
}
#[test]
fn argumentos_invalidos_saem_com_um_e_nao_executam() {
    let world = busy();
    for args in ["", "desliga", "on off", "off --force", "status --yes", "status --dry-run", "off --profile"] {
        let (code, out, err) = cli(&world, args, &mut no_terminal);
        assert!(code == 1 && out.is_empty() && err.starts_with("ERRO:"), "{args}: {err}");
    }
    assert!(world.borrow().done.is_empty());
}
#[test]
fn perfil_ausente_ou_invalido_sai_com_um() {
    let (code, _, err) = cli(&busy(), "off --yes --profile /nao/existe.json", &mut no_terminal);
    assert!(code == 1 && err.contains("não foi possível ler o perfil"));
    let invalid = concat!(env!("CARGO_MANIFEST_DIR"), "/../tests/perfil-lifecycle.json");
    let (code, _, err) = cli(&busy(), &format!("off --yes --profile {invalid}"), &mut no_terminal);
    assert!(code == 1 && err.contains("perfil inválido"));
}
#[test]
fn status_mostra_estado_consumo_e_inventario_sem_alterar() {
    let world = busy();
    let (code, out, _) = cli(&world, "status", &mut no_terminal);
    assert_eq!(code, 0);
    for text in [
        "Maior consumo de memória no ambiente:\n     900 MB  postgres\n",
        "no Windows, fora do WSL:\n    1200 MB  msedge\n",
        "liberado: cerca de 1500 MB",
        "GPU: Placa, 5000 MB em uso de 6141 MB",
        "volta ao descarregar os modelos: cerca de 4700 MB",
        "Atenção: não deu para medir um deles.",
    ] {
        assert!(out.contains(text), "{text}: {out}");
    }
    for text in ["Ligado | distro Ubuntu", "VM 2200 MB", "8000 MB", "db", "agente-1", "bge-m3:latest"] {
        assert!(out.contains(text), "{text}: {out}");
    }
    let (code, report) = json(&world, "status");
    assert_eq!((code, &report["state"], &report["usage"]["availableMb"]), (0, &"on".into(), &8000.into()));
    assert_eq!(report["snapshot"]["sessions"][0]["kind"], "agent");
    let gpu = serde_json::json!({ "name": "Placa", "usedMb": 5000, "totalMb": 6141 });
    assert_eq!(report["vram"], serde_json::json!({ "gpus": [gpu], "recoverableMb": 4700 }));
    assert_eq!(
        report["ranking"]["environment"][0],
        serde_json::json!({ "name": "postgres", "mb": 900, "processes": 3, "action": "end" })
    );
    assert_eq!((&report["ranking"]["cacheMb"], &report["ranking"]["computer"][0]["mb"]), (&1500.into(), &1200.into()));
    assert!(out.contains("Atenção: nada mantém a distro Ubuntu ligada"));
    assert_eq!(report["notes"].as_array().unwrap().len(), 1);
    assert!(world.borrow().done.is_empty());
}
fn program(place: Place, name: &str) -> Program {
    Program { place, name: name.into(), processes: 3, mb: 1200 }
}
#[test]
fn parar_um_conteiner_pergunta_e_so_mexe_nele() {
    let world = busy();
    assert_eq!(json(&world, "stop db").1["result"], "needsConfirmation");
    assert_eq!(cli(&world, "stop db", &mut |_| Some(false)).0, 2);
    assert_eq!(json(&world, "stop db --dry-run --yes").1["result"], "planned");
    assert!(world.borrow().done.is_empty());
    let (code, out, _) = cli(&world, "stop db", &mut |_| Some(true));
    assert!(code == 0 && out.contains("Contêiner parado: db."), "{out}");
    assert!(matches!(&world.borrow().done[..], [Action::StopContainer { name, .. }] if name == "db"));
    assert!(cli(&world, "stop db --yes", &mut no_terminal).2.contains("não está rodando"));
}
#[test]
fn descarregar_um_modelo_nao_pergunta_e_diz_quanto_de_video_voltou() {
    let world = busy();
    let (code, report) = json(&world, "unload bge-m3:latest");
    assert_eq!((code, &report["vramFreedMb"], &report["target"]["type"]), (0, &4700.into(), &"model".into()));
    assert_eq!(world.borrow().done.len(), 1);
    assert_eq!(json(&world, "unload outro").0, 1);
}
#[test]
fn encerrar_um_programa_so_o_que_a_plataforma_permite_e_sem_ambiguidade() {
    let world = busy();
    world.borrow_mut().programs =
        vec![program(Place::Environment, "node"), program(Place::Computer, "node"), program(Place::Computer, "msedge")];
    let (code, _, err) = cli(&world, "end explorer --yes", &mut no_terminal);
    assert!(code == 1 && err.contains("parte do sistema"), "{err}");
    assert!(cli(&world, "end node --yes", &mut no_terminal).2.contains("--in environment"));
    let (code, out, _) = cli(&world, "end MSEDGE", &mut no_terminal);
    assert!(
        code == 2 && out.contains("encerrar msedge (3 processos, cerca de 1200 MB)") && out.contains("pode se perder"),
        "{out}"
    );
    assert_eq!(world.borrow().programs.len(), 3);
    assert_eq!(json(&world, "end node --in computer --yes").0, 0);
    assert_eq!(world.borrow().programs[0], program(Place::Environment, "node"));
    world.borrow_mut().stubborn = 1;
    let (code, report) = json(&world, "end msedge --yes");
    assert_eq!((code, &report["result"], &report["processesLeft"]), (2, &"stillOpen".into(), &1.into()));
}
#[test]
fn compactar_so_com_o_ambiente_desligado_e_mostra_antes_e_depois() {
    let on = busy();
    let (code, _, err) = cli(&on, "compact --yes", &mut no_terminal);
    assert!(code == 1 && err.contains("precisa estar desligado") && !on.borrow().compacted, "{err}");
    let off = world(Distro::Stopped);
    let (code, report) = json(&off, "compact --dry-run");
    assert_eq!((code, &report["disk"]["mb"], off.borrow().compacted), (2, &43_827.into(), false));
    let (code, out, _) = cli(&off, "compact", &mut no_terminal);
    assert!(code == 0 && out.contains("42,8 GB -> 29,1 GB (13,7 GB devolvidos a C:)"), "{out}");
    assert_eq!(json(&off, "compact").1["compact"]["after"]["mb"], 29_798);
    off.borrow_mut().locked = true;
    assert_eq!(cli(&off, "compact", &mut no_terminal).0, 1);
    let (code, out, _) = cli(&world(Distro::Native), "compact", &mut no_terminal);
    assert!(code == 0 && out.contains("não há disco virtual"), "{out}");
}
#[test]
fn acao_pontual_respeita_a_trava() {
    let world = busy();
    world.borrow_mut().programs = vec![program(Place::Computer, "msedge")];
    world.borrow_mut().locked = true;
    for command in ["stop db", "unload bge-m3:latest", "end msedge"] {
        assert!(cli(&world, &format!("{command} --yes"), &mut no_terminal).2.contains("outra operação"));
    }
    assert!(world.borrow().done.is_empty() && world.borrow().programs.len() == 1);
}
#[test]
fn reclaim_mostra_antes_e_depois_sem_perguntar_nem_fechar_nada() {
    let world = busy();
    let (code, out, _) = cli(&world, "reclaim --dry-run", &mut no_terminal);
    assert!(code == 2 && world.borrow().reclaimed == 0, "{out}");
    for text in
        ["descarregar o modelo bge-m3:latest", "cache do Linux", "enxugar", "é fechado", "voltam quando", "Simulação"]
    {
        assert!(out.contains(text), "{text}: {out}");
    }
    let (code, report) = json(&world, "reclaim --dry-run");
    assert_eq!((code, report["reclaimPlan"].as_array().unwrap().len()), (2, 3));
    let (code, out, _) = cli(&world, "reclaim", &mut |_| panic!("não pergunta"));
    assert!(code == 0 && out.contains("Memória livre no PC: 8000 MB -> 11000 MB (+3000 MB)"), "{out}");
    let (code, report) = json(&world, "reclaim");
    assert_eq!((code, &report["result"], &report["gainedMb"]), (0, &"done".into(), &3000.into()));
    let result = &report["reclaim"];
    assert_eq!((&result["before"]["availableMb"], &result["after"]["availableMb"]), (&11000.into(), &14000.into()));
    assert_eq!(result["steps"][2], serde_json::json!({ "type": "trimApps", "status": "done", "apps": 14 }));
    assert!(world.borrow().done.is_empty());
}
#[test]
fn reclaim_que_falha_em_parte_diz_onde_e_respeita_a_trava() {
    let world = busy();
    world.borrow_mut().fails_on = "cache";
    let (code, out, err) = cli(&world, "reclaim", &mut no_terminal);
    assert!(
        code == 1
            && out.contains("Falha ao liberar o cache do Linux: tempo esgotado.")
            && err.contains("o resto foi feito")
    );
    assert_eq!(world.borrow().reclaimed, 2);
    world.borrow_mut().locked = true;
    let (code, _, err) = cli(&world, "reclaim", &mut no_terminal);
    assert!(code == 1 && err.contains("outra operação"));
    assert_eq!(world.borrow().reclaimed, 2);
}
#[test]
fn simulacao_mostra_o_plano_e_nao_altera_nem_com_yes() {
    let world = busy();
    let (code, out, _) = cli(&world, "off --dry-run --yes", &mut no_terminal);
    assert!(code == 2 && out.contains("encerrar a distro Ubuntu") && out.contains("nada foi alterado"));
    let (code, report) = json(&world, "off --dry-run");
    assert_eq!((code, &report["result"]), (2, &"planned".into()));
    assert_eq!(report["plan"]["actions"][0]["type"], "stopContainer");
    assert_eq!(report["plan"]["actions"][0]["timeoutSeconds"], 30);
    assert!(world.borrow().done.is_empty());
}
#[test]
fn off_sem_terminal_e_sem_yes_nao_altera_nada() {
    let world = busy();
    let (code, out, _) = cli(&world, "off", &mut no_terminal);
    assert!(code == 2 && out.contains("--yes"));
    let (code, report) = json(&world, "off");
    assert_eq!((code, &report["result"]), (2, &"needsConfirmation".into()));
    assert_eq!(report["snapshot"]["sessions"][0]["name"], "agente-1");
    assert!(world.borrow().done.is_empty());
}
#[test]
fn off_lista_o_que_fecha_antes_de_perguntar() {
    let world = busy();
    let (code, out, _) = cli(&world, "off", &mut |_| Some(false));
    assert!(code == 2 && out.contains("Cancelado"));
    for text in ["Sessões: agente-1", "Contêineres: db", "uso pessoal"] {
        assert!(out.contains(text), "{text}: {out}");
    }
    assert!(world.borrow().done.is_empty());
}
#[test]
fn off_confirmado_encerra_e_informa_a_memoria() {
    let world = busy();
    let (code, out, _) = cli(&world, "off", &mut |_| Some(true));
    assert!(code == 0 && out.contains("+2500 MB") && !out.contains("ainda ocupa"), "{out}");
    assert_eq!(world.borrow().done.last(), Some(&Action::TerminateDistro { distro: "Ubuntu".into() }));
    let (code, report) = json(&world, "off --yes");
    assert_eq!((code, &report["result"]), (0, &"nothing".into()));
}
#[test]
fn off_avisa_quando_a_vm_nao_parou() {
    let world = busy();
    world.borrow_mut().vm_left_mb = 1800;
    let (code, out, _) = cli(&world, "off --yes", &mut no_terminal);
    assert!(code == 0 && out.contains("ainda ocupa 1800 MB"), "{out}");
}
#[test]
fn off_nao_segue_se_algo_mudou_durante_a_pergunta() {
    let world = busy();
    let inner = world.clone();
    let mut opens_editor = move |_: &str| {
        inner.borrow_mut().snapshot.sessions.push(Session { kind: SessionKind::Editor, name: "editor".into() });
        Some(true)
    };
    let (code, out, _) = cli(&world, "off", &mut opens_editor);
    assert!(code == 2 && out.contains("mudou"));
    assert!(world.borrow().done.is_empty());
}
#[test]
fn conteiner_que_nao_para_interrompe_antes_de_encerrar_a_distro() {
    let world = busy();
    world.borrow_mut().fails_on = "parar o contêiner";
    let (code, report) = json(&world, "off --yes");
    assert_eq!((code, &report["result"], &report["completed"]), (1, &"failed".into(), &0.into()));
    assert!(report["error"].as_str().unwrap().contains("tempo esgotado"));
    assert!(world.borrow().done.is_empty());
    assert_eq!(world.borrow().snapshot.distro, Distro::Running);
}
#[test]
fn com_outra_operacao_em_andamento_so_o_status_e_a_simulacao_funcionam() {
    let world = busy();
    world.borrow_mut().locked = true;
    for args in ["on", "pause", "off --yes"] {
        let (code, report) = json(&world, args);
        assert_eq!((code, &report["result"]), (1, &"failed".into()), "{args}");
        assert!(report["error"].as_str().unwrap().contains("outra operação"), "{args}");
    }
    assert_eq!((cli(&world, "status", &mut no_terminal).0, cli(&world, "off --dry-run", &mut no_terminal).0), (0, 2));
    assert!(world.borrow().done.is_empty());
}
#[test]
fn inventario_que_falha_impede_o_off() {
    let world = busy();
    world.borrow_mut().query_fails = true;
    let (code, _, err) = cli(&world, "off --yes", &mut no_terminal);
    assert!(code == 1 && err.contains("sem resposta do Docker"));
    assert!(world.borrow().done.is_empty());
}
#[test]
fn medicao_que_falha_nao_impede_o_off() {
    let world = busy();
    world.borrow_mut().measure_fails = true;
    let (code, report) = json(&world, "off --yes");
    assert_eq!((code, report.get("gainedMb")), (0, None));
}
#[test]
fn off_de_dentro_da_distro_e_recusado_mesmo_com_yes() {
    let world = busy();
    world.borrow_mut().snapshot.inside_distro = true;
    let (code, report) = json(&world, "off --yes");
    assert!(code == 1 && report["error"].as_str().unwrap().contains("dentro da distro"));
    assert!(world.borrow().done.is_empty());
}
#[test]
fn on_e_pause_nao_perguntam_e_repetir_nao_muda_nada() {
    let world = world(Distro::Stopped);
    let mut asks = |_: &str| -> Option<bool> { panic!("não deveria perguntar") };
    assert_eq!(cli(&world, "on", &mut asks).0, 0);
    assert_eq!(world.borrow().snapshot.distro, Distro::Running);
    assert!(cli(&world, "on", &mut asks).1.contains("Nada a fazer"));
    assert!(cli(&world, "pause", &mut asks).1.contains("Nada a fazer"));
    assert_eq!(world.borrow().done.len(), 1);
}
#[test]
fn no_linux_off_diz_o_que_parou_e_o_que_continua() {
    let world = busy();
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../config/primary.example.json");
    let mut profile: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    profile.as_object_mut().unwrap().remove("wsl");
    profile["lifecycle"]["composeFiles"] = serde_json::json!(["/srv/a.yaml"]);
    let path = std::env::temp_dir().join(format!("workmode-perfil-linux-{}.json", std::process::id()));
    std::fs::write(&path, profile.to_string()).unwrap();
    {
        let snapshot = &mut world.borrow_mut().snapshot;
        snapshot.distro = Distro::Native;
        snapshot.sessions.clear();
        snapshot.containers.push(Container { name: "api".into(), compose_file: Some("/srv/a.yaml".into()) });
    }
    let mut asked = false;
    let args = format!("off --profile {}", path.display());
    let (code, out, err) = cli(&world, &args, &mut |_| {
        asked = true;
        Some(true)
    });
    std::fs::remove_file(&path).unwrap();
    if cfg!(windows) {
        assert!(code == 1 && err.contains("perfil.wsl"), "{err}");
        return;
    }
    assert!(code == 0 && asked && !out.contains("distro"), "{out}{err}");
    for text in ["1 contêiner fora dos serviços do perfil", "Parou 1 contêiner do perfil", "continuam ligados"] {
        assert!(out.contains(text), "{text}: {out}");
    }
    let left: Vec<_> = world.borrow().snapshot.containers.iter().map(|c| c.name.clone()).collect();
    assert_eq!(left, ["db"]);
}
#[test]
fn ollama_mostra_liga_para_e_so_pergunta_se_houver_modelo() {
    let world = busy();
    let (code, out, _) = cli(&world, "ollama", &mut no_terminal);
    assert!(code == 0 && out.contains("não está instalado"), "{out}");
    let (code, _, err) = cli(&world, "ollama start", &mut no_terminal);
    assert!(code == 1 && err.contains("não está instalado"), "{err}");

    world.borrow_mut().server = Some(Server { running: true, at_login: true, ..Server::default() });
    let (_, report) = json(&world, "ollama");
    assert_eq!((&report["ollama"]["running"], &report["ollama"]["managed"]), (&true.into(), &false.into()));
    let (code, out, _) = cli(&world, "ollama stop", &mut no_terminal);
    assert!(code == 2 && out.contains("bge-m3:latest sai da memória") && world.borrow().done.is_empty(), "{out}");
    assert_eq!(cli(&world, "ollama stop --yes", &mut no_terminal).0, 0);
    assert!(!world.borrow().server.as_ref().unwrap().running);
    let (code, _, err) = cli(&world, "ollama stop", &mut no_terminal);
    assert!(code == 1 && err.contains("já está desligado"), "{err}");
    // Sem modelo, parar não interrompe nada
    assert_eq!(cli(&world, "ollama start", &mut no_terminal).0, 0);
    world.borrow_mut().snapshot.models.clear();
    assert_eq!(cli(&world, "ollama stop", &mut no_terminal).0, 0);

    for args in ["ollama ligar", "ollama --yes", "ollama start stop"] {
        assert_eq!(cli(&world, args, &mut no_terminal).0, 1, "{args}");
    }
    world.borrow_mut().server.as_mut().unwrap().refusal = Some("aberto à mão".into());
    let (code, _, err) = cli(&world, "ollama start", &mut no_terminal);
    assert!(code == 1 && err.contains("aberto à mão. Nada foi alterado"), "{err}");
}
#[test]
fn mudar_quem_cuida_do_ollama_so_grava_se_o_sistema_aceitar() {
    let world = busy();
    world.borrow_mut().server = Some(Server { running: true, at_login: true, ..Server::default() });
    let folder = std::env::temp_dir().join(format!("workmode-ollama-{}", std::process::id()));
    let file = folder.join("bandeja.json");
    let change = |verb, dry_run| {
        let task = Task::Ollama(Some(verb));
        let options = Options { task, profile: PROFILE.into(), json: false, dry_run, yes: false };
        let mut open = |_: &Profile| Ok(Box::new(Fake(world.clone())) as Box<dyn Platform>);
        let result = care(&options, &file, &mut open, &mut std::io::sink()).map(|report| report.result);
        (result, workmode_platform::settings::read(&file).ollama, world.borrow().server.clone().unwrap().at_login)
    };
    assert_eq!(change(Verb::Manage, true), (Ok(Outcome::Planned), false, true));
    world.borrow_mut().fails_on = "início automático";
    let (result, managed, at_login) = change(Verb::Manage, false);
    assert!(result.unwrap_err().contains("tempo esgotado") && !managed && at_login);
    world.borrow_mut().fails_on = "";
    assert_eq!(change(Verb::Manage, false), (Ok(Outcome::Done), true, false));
    assert_eq!(change(Verb::System, false), (Ok(Outcome::Done), false, true));
    std::fs::remove_dir_all(folder).unwrap();
}

/// Cada comando começa em um computador novo, igual ao dos outros.
fn sample(name: &str, scene: impl Fn() -> Rc<RefCell<World>>, commands: &[&str]) {
    let talk = |args: &&str| (args.to_string(), cli(&scene(), args, &mut no_terminal));
    crate::samples_tests::check(name, &commands.iter().map(talk).collect::<Vec<_>>());
}
/// Os mesmos comandos, em texto e em JSON.
fn sample_both(name: &str, scene: impl Fn() -> Rc<RefCell<World>>, commands: &[&str]) {
    let both: Vec<String> = commands.iter().flat_map(|args| [args.to_string(), format!("{args} --json")]).collect();
    sample(name, scene, &both.iter().map(String::as_str).collect::<Vec<_>>());
}
fn full() -> Rc<RefCell<World>> {
    let world = busy();
    {
        let mut world = world.borrow_mut();
        world.programs = vec![
            program(Place::Environment, "node"),
            program(Place::Computer, "node"),
            program(Place::Computer, "msedge"),
        ];
        world.server = Some(Server { running: true, at_login: true, ..Server::default() });
    }
    world
}
#[test]
fn amostras_com_o_ambiente_ligado() {
    let commands =
        ["status", "off --dry-run", "off", "off --yes", "pause", "on", "reclaim --dry-run", "reclaim", "compact --yes"];
    sample_both("ligado", full, &commands);
}
#[test]
fn amostras_com_o_ambiente_desligado() {
    let commands = ["status", "on --dry-run", "on", "pause", "off --yes", "reclaim", "compact --dry-run", "compact"];
    sample_both("desligado", || world(Distro::Stopped), &commands);
}
#[test]
fn amostras_de_uma_coisa_so() {
    let commands = [
        "stop db",
        "stop db --yes",
        "stop outro --yes",
        "unload bge-m3:latest",
        "unload outro",
        "end msedge --yes",
        "end explorer --yes",
        "end node --yes",
        "end node --in environment --dry-run",
        "ollama",
        "ollama start",
        "ollama stop",
        "ollama stop --yes",
    ];
    sample_both("uma-coisa-so", full, &commands);
}
/// Só nomes inventados.
const REPOSITORIES: &str = "lazygit\n\
    = 0 pessoal/site\n# branch.oid 1a2b3c4d5e6f\n# branch.head main\n\
    = 0 pessoal/notas\n# branch.oid 1a2b3c4d5e6f\n# branch.head feat/busca\n1 .M\n1 M.\n1 .M\n?\n\
    = 0 trabalho/cliente-a/loja\n# branch.oid 1a2b3c4d5e6f\n# branch.head fix/login\nu UU\nu AA\n\
    = 0 trabalho/cliente-b/site\n# branch.oid 1a2b3c4d5e6f\n# branch.head (detached)\n\
    = 124 sandbox/lento\n\
    = 0 rascunho\n# branch.oid (initial)\n# branch.head main\n";
fn with_projects() -> Rc<RefCell<World>> {
    let world = full();
    world.borrow_mut().repositories = REPOSITORIES;
    world
}
#[test]
fn amostras_dos_projetos() {
    let commands = [
        "projects",
        "lazygit pessoal/site",
        "lazygit notas",
        "terminal trabalho/cliente-a/loja",
        "lazygit site",
        "lazygit nada",
        "terminal ../fora",
        "lazygit notas --dry-run",
    ];
    sample_both("projetos", with_projects, &commands);
    sample_both("projetos-vazio", full, &["projects"]);
    sample_both("projetos-desligado", || world(Distro::Stopped), &["projects", "lazygit site"]);
}
#[test]
fn abrir_um_projeto_so_abre_o_pedido() {
    let world = with_projects();
    assert_eq!(cli(&world, "lazygit notas", &mut no_terminal).0, 0);
    assert_eq!(cli(&world, "terminal nada", &mut no_terminal).0, 1);
    assert_eq!(cli(&world, "terminal notas --dry-run", &mut no_terminal).0, 2);
    assert_eq!(world.borrow().opened, ["lazygit pessoal/notas"]);
    assert!(world.borrow().done.is_empty());
}
#[test]
fn amostras_do_que_da_errado() {
    let commands = ["status", "off --yes", "reclaim", "stop db --yes"];
    let broken = |change: fn(&mut World)| {
        move || {
            let world = full();
            change(&mut world.borrow_mut());
            world
        }
    };
    sample_both("sem-docker", broken(|world| world.query_fails = true), &commands);
    sample_both("outra-operacao", broken(|world| world.locked = true), &commands);
    sample_both("etapa-que-falha", broken(|world| world.fails_on = "db"), &commands);
    sample_both("de-dentro-da-distro", broken(|world| world.snapshot.inside_distro = true), &commands);
    sample_both("sem-medicao", broken(|world| world.measure_fails = true), &commands);
}
#[test]
fn amostras_da_ajuda_e_dos_argumentos() {
    let commands = ["--help", "desliga", "on off", "status --yes", "stop", "projects --yes", "lazygit"];
    sample("argumentos", full, &commands);
}
