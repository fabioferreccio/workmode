//! A janela de projetos com uma página e um ambiente falsos.

use super::*;
use crate::settings;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use workmode_core::memory::reclaim::{Answer, Step};
use workmode_core::projects::Changes;
use workmode_core::{
    Action, Activity, Environment, Folder, Glance, Launcher, Lock, MemoryProbe, MemoryReclaimer, Programs,
    Repositories, Snapshot, Usage, VirtualDisk,
};

const PROFILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../config/primary.example.json");

#[derive(Default)]
struct World {
    off: bool,
    locked: bool,
    /// Nenhum terminal abre.
    fails: bool,
    no_docker: bool,
    lazygit: bool,
    /// Os que a próxima leitura traz.
    projects: Vec<Project>,
    /// Quantas vezes entrou na distro, para consultar ou para ler os projetos.
    entered: usize,
    read: usize,
    opened: Vec<String>,
}
#[derive(Clone)]
struct Fake(Arc<Mutex<World>>);
impl Environment for Fake {
    fn query(&self) -> Result<Snapshot, String> {
        let mut world = self.0.lock().unwrap();
        world.entered += 1;
        if world.no_docker {
            return Err("o Docker não respondeu".into());
        }
        Ok(Snapshot {
            distro: if world.off { Distro::Stopped } else { Distro::Running },
            held: !world.off,
            inside_distro: false,
            other_distros: vec![],
            containers: vec![],
            sessions: vec![],
            services: vec![],
            models: vec![],
            server: None,
        })
    }
    fn glance(&self) -> Result<Glance, String> {
        let distro = if self.0.lock().unwrap().off { Distro::Stopped } else { Distro::Running };
        Ok(Glance { distro, other_distros: vec![] })
    }
    fn lock(&self) -> Result<Lock, String> {
        if self.0.lock().unwrap().locked { Err("outra operação em andamento".into()) } else { Ok(Box::new(())) }
    }
    fn execute(&mut self, action: &Action) -> Result<(), String> {
        if matches!(action, Action::HoldDistro { .. }) {
            self.0.lock().unwrap().off = false;
        }
        Ok(())
    }
}
impl MemoryProbe for Fake {
    fn measure(&self) -> Result<Usage, String> {
        Ok(Usage { available_mb: 8192, total_mb: 32768, ..Usage::default() })
    }
    fn measure_after_off(&self) -> Result<Usage, String> {
        self.measure()
    }
}
impl MemoryReclaimer for Fake {
    fn reclaim(&mut self, _: &Step) -> Result<Answer, String> {
        unreachable!("esta janela não libera memória")
    }
}
impl Programs for Fake {}
impl Activity for Fake {}
impl VirtualDisk for Fake {}
impl Repositories for Fake {
    fn repositories(&self) -> Result<Projects, String> {
        let mut world = self.0.lock().unwrap();
        world.entered += 1;
        world.read += 1;
        Ok(Projects { projects: world.projects.clone(), lazygit: world.lazygit })
    }
}
impl Launcher for Fake {
    fn open(&self, folder: &Folder, tool: Tool) -> Result<(), String> {
        let mut world = self.0.lock().unwrap();
        if world.fails {
            return Err("nenhum terminal abriu".into());
        }
        world.opened.push(format!("{tool} {}", folder.path()));
        Ok(())
    }
}

fn project(path: &str, state: GitState) -> Project {
    Project::new(Folder::parse(path).unwrap(), state)
}
fn on(branch: &str, changes: Changes) -> GitState {
    GitState::Read { head: Head::Branch(branch.into()), changes }
}
fn world() -> World {
    let clean = Changes::default();
    World {
        lazygit: true,
        projects: vec![
            project("solto", GitState::Read { head: Head::Commit("a1b2c3d".into()), changes: clean }),
            project("pessoal/notas", on("main", clean)),
            project("pessoal/site", on("nova", Changes { modified: 3, staged: 1, untracked: 2, ..clean })),
            project("trabalho/loja", on("main", Changes { conflicts: 2, modified: 1, ..clean })),
            project("trabalho/quebrado", GitState::Unreadable { reason: "não é um repositório válido".into() }),
        ],
        ..World::default()
    }
}

type Screens = Rc<RefCell<Vec<Value>>>;
/// Responde a cada tela que espera algo com a próxima lista de pedidos. Acabou: fecha.
struct FakePage(Screens, RefCell<VecDeque<Vec<Value>>>, Sender<Value>);
impl Page for FakePage {
    fn show(&self, screen: &Value) {
        self.0.borrow_mut().push(screen.clone());
        if screen["kind"] != "progress" {
            let answers = self.1.borrow_mut().pop_front().unwrap_or_else(|| vec![json!({ "kind": "close" })]);
            for answer in answers {
                self.2.send(answer).unwrap();
            }
        }
    }
    fn pick_profile(&self) -> Option<PathBuf> {
        None
    }
    fn close(&self) {
        self.0.borrow_mut().push(json!({ "kind": "closed" }));
    }
}

struct Seen {
    /// Sem as de andamento.
    screens: Vec<Value>,
    progress: usize,
    started: Vec<String>,
    world: Arc<Mutex<World>>,
}
fn play(world: World, profile: Option<&str>, answers: &[&[Value]]) -> Seen {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let folder = std::env::temp_dir().join(format!("workmode-projetos-{}-{id}", std::process::id()));
    let file = folder.join("bandeja.json");
    if let Some(profile) = profile {
        settings::save(&file, Path::new(profile)).unwrap();
    }
    let (send, messages) = channel();
    send.send(json!({ "kind": "ready" })).unwrap();
    let screens = Screens::default();
    let page = FakePage(screens.clone(), RefCell::new(answers.iter().map(|all| all.to_vec()).collect()), send);
    let (world, started) = (Arc::new(Mutex::new(world)), Rc::new(RefCell::new(vec![])));
    let (fake, log) = (Fake(world.clone()), started.clone());
    let pane = Pane::new(page, messages, Arc::new(AtomicBool::new(false)));
    let start = Box::new(move |argument: &str| log.borrow_mut().push(argument.to_string()));
    Window::new(pane, Box::new(move |_| Ok(Box::new(fake.clone()))), file, start).run();
    std::fs::remove_dir_all(folder).ok();
    let (progress, screens): (Vec<_>, Vec<_>) = screens.take().into_iter().partition(|s| s["kind"] == "progress");
    assert_eq!(screens.last().unwrap()["kind"], "closed");
    Seen { screens, progress: progress.len(), started: started.take(), world }
}
fn open(path: &str, tool: &str) -> Value {
    json!({ "kind": "open", "path": path, "tool": tool })
}
fn kind(kind: &str) -> Value {
    json!({ "kind": kind })
}

#[test]
fn mostra_as_areas_as_contagens_e_o_que_nao_deu_para_ler() {
    let seen = play(world(), Some(PROFILE), &[]);
    let screen = &seen.screens[0];
    assert_eq!((&screen["state"], &screen["profile"]), (&json!("on"), &json!("primary.example")));
    assert_eq!((&screen["total"], &screen["changed"], &screen["conflicts"]), (&json!(5), &json!(2), &json!(1)));
    let areas: Vec<_> = screen["areas"].as_array().unwrap().iter().map(|area| &area["title"]).collect();
    assert_eq!(areas, ["pessoal", "trabalho", "Raiz"]);
    assert_eq!(
        screen["areas"][0]["projects"][0],
        json!({ "name": "site", "path": "pessoal/site", "head": "nova", "loose": false, "tone": "warning", "changed": true,
                "conflict": false, "summary": "1 preparado, 3 alterados, 2 novos", "counts": [
                    { "text": "~3", "label": "3 alterados", "tone": "warning" },
                    { "text": "+1", "label": "1 preparado", "tone": "ok" },
                    { "text": "?2", "label": "2 novos", "tone": "info" } ] })
    );
    let shop = &screen["areas"][1]["projects"][0];
    assert_eq!((&shop["tone"], &shop["counts"][0]["text"]), (&json!("error"), &json!("Conflito (2)")));
    let broken = &screen["areas"][1]["projects"][1];
    assert_eq!((&broken["head"], &broken["changed"]), (&json!(""), &json!(false)));
    assert!(broken["summary"].as_str().unwrap().contains("não é um repositório válido"));
    assert_eq!(screen["areas"][2]["projects"][0]["head"], "commit solto a1b2c3d");
    assert!(screen["notes"].to_string().contains("Um projeto não pôde ser lido"), "{}", screen["notes"]);
    assert_eq!((seen.world.lock().unwrap().read, seen.started.len()), (1, 0), "uma leitura, sem laço");
}
#[test]
fn abre_em_um_clique_e_so_o_que_esta_na_lista() {
    let seen = play(
        world(),
        Some(PROFILE),
        &[
            &[open("trabalho/loja", "lazygit"), open("trabalho/quebrado", "terminal"), open("../fora", "terminal")],
            &[open("pessoal/outro", "lazygit")],
        ],
    );
    assert_eq!(seen.world.lock().unwrap().opened, ["lazygit trabalho/loja", "terminal trabalho/quebrado"]);
    for screen in &seen.screens[1..3] {
        let text = screen["result"]["text"].as_str().unwrap();
        assert!(text.contains("não está mais na lista") && screen["quiet"] == true, "{text}");
        assert_eq!(screen["total"], 5, "a lista continua à vista");
    }
    assert_eq!(seen.world.lock().unwrap().read, 1);
}
#[test]
fn terminal_que_nao_abre_explica_sem_perder_a_lista() {
    let seen =
        play(World { fails: true, ..world() }, Some(PROFILE), &[&[open("solto", "lazygit")], &[kind("refresh")]]);
    let text = seen.screens[1]["result"]["text"].as_str().unwrap();
    assert_eq!(text, "Não foi possível abrir o lazygit: nenhum terminal abriu.");
    assert!(seen.screens[2]["result"].is_null(), "o erro não volta depois de atualizar");
}
#[test]
fn voltar_so_le_de_novo_depois_de_abrir_algo() {
    let back = || kind("focus");
    let seen =
        play(world(), Some(PROFILE), &[&[back(), back(), open("solto", "lazygit"), back()], &[back(), kind("close")]]);
    assert_eq!(seen.world.lock().unwrap().read, 2);
    assert_eq!((&seen.screens[0]["quiet"], &seen.screens[1]["quiet"]), (&json!(false), &json!(true)));
    assert_eq!(seen.progress, 1, "a segunda leitura não desabilita a tela");
}
#[test]
fn desligado_nao_entra_na_distro_e_oferece_ligar() {
    let seen = play(World { off: true, ..world() }, Some(PROFILE), &[]);
    let screen = &seen.screens[0];
    assert!(screen["off"] == true && screen["state"] == "off" && screen["areas"] == json!([]));
    assert_eq!(seen.world.lock().unwrap().entered, 0);

    let seen = play(World { off: true, ..world() }, Some(PROFILE), &[&[kind("on")]]);
    let screen = &seen.screens[1];
    assert!(screen["off"] == false && screen["total"] == 5, "{screen}");
    assert!(screen["result"]["text"].as_str().unwrap().starts_with("Ambiente ligado."), "{}", screen["result"]);
    assert_eq!(seen.started, [CHANGED]);
}
#[test]
fn com_outra_operacao_em_andamento_nao_entra_na_distro() {
    let seen = play(World { locked: true, ..world() }, Some(PROFILE), &[]);
    assert!(seen.screens[0]["problem"].as_str().unwrap().contains("outra operação em andamento"));
    assert_eq!(seen.world.lock().unwrap().entered, 0);
}
#[test]
fn sem_docker_a_lista_continua_valendo() {
    let screen = play(World { no_docker: true, ..world() }, Some(PROFILE), &[]).screens.remove(0);
    assert!(screen["state"].is_null() && screen["problem"].is_null() && screen["total"] == 5, "{screen}");
}
#[test]
fn sem_lazygit_avisa_uma_vez_so_se_ha_projetos() {
    let screen = play(World { lazygit: false, ..world() }, Some(PROFILE), &[]).screens.remove(0);
    assert!(screen["lazygit"] == false && screen["notes"][0].as_str().unwrap().contains("lazygit não está instalado"));
    let empty = play(World { lazygit: false, projects: vec![], ..world() }, Some(PROFILE), &[]).screens.remove(0);
    assert!(empty["notes"] == json!([]) && empty["total"] == 0);
}
#[test]
fn sem_perfil_oferece_a_preparacao_e_as_configuracoes() {
    let seen = play(world(), None, &[&[kind("settings"), kind("focus")], &[kind("prepare")]]);
    assert!(seen.screens[0]["noProfile"] == true && seen.screens[0]["problem"].as_str().unwrap().contains("perfil"));
    assert!(seen.screens.len() == 3, "ao voltar das configurações, olha de novo");
    assert_eq!(seen.started, [SETTINGS, PREPARE]);
    assert_eq!(seen.world.lock().unwrap().entered, 0);
}
