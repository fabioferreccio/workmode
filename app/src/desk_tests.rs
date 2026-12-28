//! A bandeja contra uma tela e um ambiente falsos.

use super::*;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use workmode_core::{Action, Container, Distro, Glance, Lock, Session, SessionKind, Snapshot};

const PROFILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../config/primary.example.json");

#[derive(Default)]
struct Seen {
    menus: Vec<Menu>,
    told: Vec<String>,
    /// O que a pessoa escolhe em cada diálogo de arquivo. Vazio é cancelar.
    picks: VecDeque<PathBuf>,
    asked_file: usize,
    quit: bool,
}

#[derive(Clone, Default)]
struct FakeScreen(Rc<RefCell<Seen>>);

impl Screen for FakeScreen {
    fn show(&self, menu: &Menu) {
        self.0.borrow_mut().menus.push(menu.clone());
    }
    fn tell(&self, text: &str) {
        self.0.borrow_mut().told.push(text.into());
    }
    fn pick_profile(&self) -> Option<PathBuf> {
        let mut seen = self.0.borrow_mut();
        seen.asked_file += 1;
        seen.picks.pop_front()
    }
    fn quit(&self) {
        self.0.borrow_mut().quit = true;
    }
}

struct World {
    snapshot: Snapshot,
    usage: Usage,
    fails: bool,
    /// Consultas que entraram na distro.
    entered: usize,
}

#[derive(Clone)]
struct Fake(Arc<Mutex<World>>);

impl Platform for Fake {
    fn query(&self) -> Result<Snapshot, String> {
        let mut world = self.0.lock().unwrap();
        world.entered += 1;
        if world.fails { Err("sem resposta do Docker\ndetalhe".into()) } else { Ok(world.snapshot.clone()) }
    }
    fn glance(&self) -> Result<Glance, String> {
        let world = self.0.lock().unwrap();
        if world.fails {
            return Err("sem resposta do WSL\ndetalhe".into());
        }
        Ok(Glance { distro: world.snapshot.distro, other_distros: world.snapshot.other_distros.clone() })
    }
    fn measure(&self) -> Result<Usage, String> {
        Ok(self.0.lock().unwrap().usage)
    }
    fn measure_after_off(&self) -> Result<Usage, String> {
        self.measure()
    }
    fn lock(&self) -> Result<Lock, String> {
        Ok(Box::new(()))
    }
    fn execute(&mut self, action: &Action) -> Result<(), String> {
        panic!("não deveria alterar nada: {action}")
    }
}

/// Bandeja pronta para usar, com pasta própria que some no fim.
struct Setup {
    desk: Desk<FakeScreen>,
    seen: Rc<RefCell<Seen>>,
    world: Arc<Mutex<World>>,
    folder: PathBuf,
}
impl Drop for Setup {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.folder).ok();
    }
}
impl Setup {
    fn settings(&self) -> PathBuf {
        self.folder.join("nova/bandeja.json")
    }
    fn menu(&self) -> Menu {
        self.seen.borrow().menus.last().unwrap().clone()
    }
}

fn setup(distro: Distro) -> Setup {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let folder = std::env::temp_dir().join(format!("workmode-bandeja-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let snapshot = Snapshot {
        distro,
        held: false,
        inside_distro: false,
        other_distros: vec![],
        containers: vec![Container { name: "db".into(), compose_file: None }],
        sessions: vec![Session { kind: SessionKind::Editor, name: "nvim".into() }],
        models: vec![],
    };
    let usage = Usage { available_mb: 10035, vm_resident_mb: 2253, vm_private_mb: 3000 };
    let world = Arc::new(Mutex::new(World { snapshot, usage, fails: false, entered: 0 }));
    let screen = FakeScreen::default();
    let seen = screen.0.clone();
    let fake = Fake(world.clone());
    let open: Open = Box::new(move |_| Ok(Box::new(fake.clone())));
    let desk = Desk::new(screen, open, folder.join("nova/bandeja.json"));
    Setup { desk, seen, world, folder }
}
fn with_profile(distro: Distro) -> Setup {
    let setup = setup(distro);
    settings::save(&setup.settings(), Path::new(PROFILE)).unwrap();
    setup
}

#[test]
fn mostra_estado_e_memoria_sem_entrar_na_distro() {
    let mut on = with_profile(Distro::Running);
    on.desk.start();
    assert_eq!(on.menu(), Menu { headline: "Ligado · VM 2,2 GB · livres 9,8 GB".into(), notes: vec![], ready: true });
    assert_eq!((on.world.lock().unwrap().entered, on.seen.borrow().asked_file), (0, 0));
    let mut off = with_profile(Distro::Stopped);
    off.desk.start();
    assert!(off.menu().headline.starts_with("Desligado") && off.menu().notes[0].contains("ainda ocupa"));
}
#[test]
fn so_redesenha_quando_algo_muda() {
    let mut tray = with_profile(Distro::Running);
    tray.desk.start();
    tray.desk.refresh();
    assert_eq!(tray.seen.borrow().menus.len(), 1);
    tray.world.lock().unwrap().usage.vm_resident_mb = 4096;
    tray.desk.refresh();
    assert_eq!(tray.seen.borrow().menus.len(), 2);
}
#[test]
fn detalhes_mostram_o_inventario_com_o_texto_da_cli() {
    let mut tray = with_profile(Distro::Running);
    tray.desk.click(Click::Details);
    let text = tray.seen.borrow().told[0].clone();
    for part in ["Ligado | distro Ubuntu", "Contêineres: db", "Sessões: nvim", "Atenção: nada mantém"] {
        assert!(text.contains(part), "{part}: {text}");
    }
}
#[test]
fn primeiro_uso_pede_o_perfil_e_lembra_a_escolha() {
    let mut tray = setup(Distro::Running);
    tray.seen.borrow_mut().picks.push_back(PROFILE.into());
    tray.desk.start();
    assert!(tray.menu().ready);
    assert_eq!(settings::load(&tray.settings()).unwrap(), Path::new(PROFILE));
}
#[test]
fn cancelar_no_primeiro_uso_deixa_a_bandeja_esperando_um_perfil() {
    let mut tray = setup(Distro::Running);
    tray.desk.start();
    assert_eq!(tray.menu(), Menu { headline: "Escolha um perfil".into(), notes: vec![], ready: false });
    tray.desk.refresh();
    assert_eq!((tray.seen.borrow().asked_file, tray.world.lock().unwrap().entered), (1, 0));
}
#[test]
fn perfil_invalido_e_explicado_e_nao_substitui_o_atual() {
    let mut tray = with_profile(Distro::Running);
    let invalid = tray.folder.join("invalido.json");
    std::fs::write(&invalid, "{}").unwrap();
    tray.seen.borrow_mut().picks.push_back(invalid);
    tray.desk.click(Click::ChooseProfile);
    assert!(tray.seen.borrow().told[0].contains("perfil inválido:\nperfil."));
    assert_eq!(settings::load(&tray.settings()).unwrap(), Path::new(PROFILE));
    assert!(tray.menu().ready);
}
#[test]
fn perfil_que_sumiu_e_explicado_e_pode_ser_trocado() {
    let mut tray = setup(Distro::Running);
    settings::save(&tray.settings(), &tray.folder.join("apagado.json")).unwrap();
    tray.desk.start();
    assert!(!tray.menu().ready && tray.menu().notes[0].contains("não foi possível ler o perfil"));
    tray.seen.borrow_mut().picks.push_back(PROFILE.into());
    tray.desk.click(Click::ChooseProfile);
    assert!(tray.menu().ready);
}
#[test]
fn consulta_que_falha_aparece_no_menu_e_se_recupera() {
    let mut tray = with_profile(Distro::Running);
    tray.world.lock().unwrap().fails = true;
    tray.desk.start();
    assert_eq!(tray.menu().notes, ["sem resposta do WSL"]);
    tray.desk.click(Click::Details);
    assert!(tray.seen.borrow().told[0].contains("sem resposta do Docker"));
    tray.world.lock().unwrap().fails = false;
    tray.desk.refresh();
    assert!(tray.menu().headline.starts_with("Ligado"));
}
#[test]
fn cliques_repetidos_durante_um_atendimento_sao_descartados() {
    let mut tray = with_profile(Distro::Running);
    let (send, clicks) = mpsc::channel();
    for _ in 0..3 {
        send.send(Click::Details).unwrap();
    }
    drop(send);
    tray.desk.run(&clicks, Duration::from_secs(60));
    assert_eq!(tray.seen.borrow().told.len(), 1);
}
#[test]
fn sair_so_fecha_a_bandeja() {
    let mut tray = with_profile(Distro::Running);
    tray.desk.click(Click::Quit);
    assert!(tray.seen.borrow().quit);
}
