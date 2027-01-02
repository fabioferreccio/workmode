//! A bandeja contra uma tela e um ambiente falsos.

use super::*;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use workmode_core::automation::routine::{Automation, Daily, Idle};
use workmode_core::memory::reclaim::{Answer, Step};
use workmode_core::{Action, Container, Distro, Glance, Lock, Session, SessionKind, Snapshot};
use workmode_core::{
    Activity, Environment, Launcher, MemoryProbe, MemoryReclaimer, Programs, Repositories, VirtualDisk,
};
use workmode_core::{Folder, Tool};

const PROFILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../config/primary.example.json");

#[derive(Default)]
struct Seen {
    menus: Vec<Menu>,
    told: Vec<String>,
    /// Janelas abertas, pelo argumento.
    opened: Vec<String>,
    /// Textos do pedido de confirmação do "off".
    asked_off: Vec<String>,
    /// A pessoa clica em "Desligar". Enter, Esc e fechar chegam como "não".
    accepts: bool,
    quit: bool,
    drawing_fails: bool,
}

#[derive(Clone, Default)]
struct FakeScreen(Rc<RefCell<Seen>>, Rc<RefCell<Option<During>>>);

/// O que acontece no ambiente enquanto o diálogo está aberto.
type During = Box<dyn FnMut()>;

impl Screen for FakeScreen {
    fn show(&self, menu: &Menu) -> bool {
        let mut seen = self.0.borrow_mut();
        seen.menus.push(menu.clone());
        !seen.drawing_fails
    }
    fn tell(&self, text: &str) {
        self.0.borrow_mut().told.push(text.into());
    }
    fn confirm_off(&self, text: &str) -> bool {
        self.0.borrow_mut().asked_off.push(text.into());
        if let Some(during) = self.1.borrow_mut().as_mut() {
            during();
        }
        self.0.borrow().accepts
    }
    fn open(&self, window: &str) {
        self.0.borrow_mut().opened.push(window.into());
    }
    fn quit(&self) {
        self.0.borrow_mut().quit = true;
    }
}

struct World {
    terminals: usize,
    snapshot: Snapshot,
    usage: Usage,
    fails: bool,
    locked: bool,
    done: Vec<Action>,
    fails_at: Option<usize>,
    /// Consultas que entraram na distro.
    entered: usize,
    /// Consultas leves.
    glances: usize,
    /// Há quanto tempo ninguém digita, e quanto o ambiente já trabalhou.
    keyboard: Duration,
    processor: Duration,
}

#[derive(Clone)]
struct Fake(Arc<Mutex<World>>);

impl Environment for Fake {
    fn query(&self) -> Result<Snapshot, String> {
        let mut world = self.0.lock().unwrap();
        world.entered += 1;
        if world.fails { Err("sem resposta do Docker\ndetalhe".into()) } else { Ok(world.snapshot.clone()) }
    }
    fn glance(&self) -> Result<Glance, String> {
        let mut world = self.0.lock().unwrap();
        world.glances += 1;
        if world.fails {
            return Err("sem resposta do WSL\ndetalhe".into());
        }
        Ok(Glance { distro: world.snapshot.distro, other_distros: world.snapshot.other_distros.clone() })
    }
    fn lock(&self) -> Result<Lock, String> {
        if self.0.lock().unwrap().locked { Err("outra operação em andamento".into()) } else { Ok(Box::new(())) }
    }
    fn execute(&mut self, action: &Action) -> Result<(), String> {
        let mut world = self.0.lock().unwrap();
        if world.fails_at == Some(world.done.len()) {
            return Err("sem resposta".into());
        }
        world.done.push(action.clone());
        match action {
            Action::StopContainer { name, .. } => world.snapshot.containers.retain(|c| &c.name != name),
            Action::StopService { name } => world.snapshot.services.retain(|s| s != name),
            Action::TerminateDistro { .. } => {
                world.snapshot = Snapshot {
                    distro: Distro::Stopped,
                    held: false,
                    containers: vec![],
                    sessions: vec![],
                    ..world.snapshot.clone()
                };
                world.usage = Usage { available_mb: 12000, ..Usage::default() };
            }
            _ => world.snapshot = Snapshot { distro: Distro::Running, held: true, ..world.snapshot.clone() },
        }
        Ok(())
    }
}
impl MemoryProbe for Fake {
    fn measure(&self) -> Result<Usage, String> {
        Ok(self.0.lock().unwrap().usage)
    }
    fn measure_after_off(&self) -> Result<Usage, String> {
        self.measure()
    }
}
impl MemoryReclaimer for Fake {
    fn reclaim(&mut self, _: &Step) -> Result<Answer, String> {
        Err("não usado".into())
    }
}
impl Programs for Fake {}
impl Activity for Fake {
    fn keyboard_idle(&self) -> Result<Duration, String> {
        Ok(self.0.lock().unwrap().keyboard)
    }
    fn processor_used(&self) -> Result<Duration, String> {
        Ok(self.0.lock().unwrap().processor)
    }
}
impl VirtualDisk for Fake {}
impl Repositories for Fake {}
impl Launcher for Fake {
    fn open(&self, folder: &Folder, tool: Tool) -> Result<(), String> {
        assert_eq!((folder.path(), tool), ("", Tool::Terminal));
        let mut world = self.0.lock().unwrap();
        world.terminals += 1;
        if world.terminals == 1 { Ok(()) } else { Err("nenhum abriu".into()) }
    }
}

/// Bandeja pronta para usar, com pasta própria que some no fim.
struct Setup {
    desk: Desk<FakeScreen>,
    seen: Rc<RefCell<Seen>>,
    world: Arc<Mutex<World>>,
    during: Rc<RefCell<Option<During>>>,
    folder: PathBuf,
    /// Minutos desde a abertura.
    clock: Arc<AtomicUsize>,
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
    fn done(&self) -> Vec<Action> {
        self.world.lock().unwrap().done.clone()
    }
    fn told(&self) -> String {
        self.seen.borrow().told.last().cloned().unwrap_or_default()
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
        services: vec![],
        models: vec![],
        server: None,
    };
    let usage = Usage { available_mb: 10035, vm_resident_mb: 2253, vm_private_mb: 3000, ..Usage::default() };
    let world = Arc::new(Mutex::new(World {
        snapshot,
        usage,
        fails: false,
        locked: false,
        done: vec![],
        fails_at: None,
        entered: 0,
        terminals: 0,
        glances: 0,
        keyboard: Duration::ZERO,
        processor: Duration::ZERO,
    }));
    let screen = FakeScreen::default();
    let (seen, during) = (screen.0.clone(), screen.1.clone());
    let fake = Fake(world.clone());
    let open: Open = Box::new(move |_| Ok(Box::new(fake.clone())));
    let clock = Arc::new(AtomicUsize::new(0));
    let passed = clock.clone();
    let time = Box::new(move || {
        let minutes = passed.load(Ordering::Relaxed);
        let clock = Clock { day: 1 + minutes as u32 / 1440, weekday: 5, minute: ((1080 + minutes) % 1440) as u16 };
        (Duration::from_secs(60 * minutes as u64), Some(clock))
    });
    let desk = Desk::new(screen, open, folder.join("nova/bandeja.json")).with_time(time);
    Setup { desk, seen, world, during, folder, clock }
}
fn with_profile(distro: Distro) -> Setup {
    let setup = setup(distro);
    settings::save(&setup.settings(), Path::new(PROFILE)).unwrap();
    setup
}

#[test]
fn mostra_estado_e_memoria_entrando_na_distro_uma_vez() {
    let mut on = with_profile(Distro::Running);
    on.desk.start();
    assert_eq!(
        on.menu(),
        Menu {
            face: Face::On,
            headline: "Ligado · VM 2,2 GB · livres 9,8 GB".into(),
            notes: vec!["nada mantém a distro Ubuntu ligada: ela pode parar ao fechar o último terminal; ligar o ambiente resolve".into()],
            offers: &[Command::Pause, Command::Off],
            ready: true,
            terminal: true,
            busy: false,
        }
    );
    on.desk.refresh();
    assert_eq!((on.world.lock().unwrap().entered, on.seen.borrow().menus.len()), (1, 1));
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
fn detalhes_abrem_a_janela_sem_consultar_nada() {
    let mut tray = with_profile(Distro::Running);
    tray.desk.click(Click::Projects);
    tray.desk.click(Click::Details);
    assert_eq!(tray.seen.borrow().opened, [PROJECTS, DETAILS]);
    assert!(tray.seen.borrow().told.is_empty() && tray.world.lock().unwrap().entered == 0);
}
#[test]
fn aviso_de_outra_janela_nao_se_perde_entre_os_cliques() {
    let mut tray = with_profile(Distro::Running);
    let (send, clicks) = mpsc::channel();
    for click in [Click::Details, Click::Prepared, Click::Details] {
        send.send(click).unwrap();
    }
    drop(send);
    tray.desk.run(&clicks, Duration::from_secs(60));
    // A da abertura e a do aviso
    assert_eq!((tray.seen.borrow().opened.len(), tray.world.lock().unwrap().entered), (1, 2));
}
#[test]
fn primeiro_uso_abre_a_preparacao_e_usa_o_perfil_que_ela_gravou() {
    let mut tray = setup(Distro::Running);
    tray.desk.start();
    assert!(!tray.menu().ready && tray.seen.borrow().opened == [PREPARE]);
    settings::save(&tray.settings(), Path::new(PROFILE)).unwrap();
    tray.desk.click(Click::Prepared);
    assert!(tray.menu().ready);
    assert_eq!(settings::load(&tray.settings()).unwrap(), Path::new(PROFILE));
}
#[test]
fn preparar_abre_a_janela_sem_consultar_nem_alterar_nada() {
    let mut tray = with_profile(Distro::Running);
    tray.desk.start();
    assert!(tray.seen.borrow().opened.is_empty());
    tray.desk.click(Click::Prepare);
    assert_eq!((tray.seen.borrow().opened.len(), tray.done().len()), (1, 0));
    tray.desk.click(Click::Settings);
    assert_eq!(tray.seen.borrow().opened, [PREPARE, SETTINGS]);
    assert_eq!(tray.world.lock().unwrap().entered, 1, "só a consulta da abertura");
}
#[test]
fn cancelar_no_primeiro_uso_deixa_a_bandeja_esperando_um_perfil() {
    let mut tray = setup(Distro::Running);
    tray.desk.start();
    assert_eq!(
        tray.menu(),
        Menu {
            face: Face::Off,
            headline: "Escolha um perfil".into(),
            notes: vec![],
            offers: &[],
            ready: false,
            terminal: false,
            busy: false,
        }
    );
    tray.desk.refresh();
    assert_eq!((tray.seen.borrow().opened.len(), tray.world.lock().unwrap().entered), (1, 0), "não insiste");
}
#[test]
fn perfil_que_sumiu_e_explicado_e_pode_ser_trocado() {
    let mut tray = setup(Distro::Running);
    settings::save(&tray.settings(), &tray.folder.join("apagado.json")).unwrap();
    tray.desk.start();
    assert!(!tray.menu().ready && tray.menu().notes[0].contains("não foi possível ler o perfil"));
    assert_eq!(tray.menu().face, Face::Problem);
    settings::save(&tray.settings(), Path::new(PROFILE)).unwrap();
    tray.desk.click(Click::Prepared);
    assert!(tray.menu().ready);
}
#[test]
fn consulta_que_falha_aparece_no_menu_e_se_recupera() {
    let mut tray = with_profile(Distro::Running);
    tray.world.lock().unwrap().fails = true;
    tray.desk.start();
    assert_eq!(tray.menu().notes, ["sem resposta do WSL"]);
    assert_eq!(tray.menu().face, Face::Problem);
    assert!(tray.desk.without_icon().contains("sem resposta do Docker"));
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
    assert_eq!(tray.seen.borrow().opened.len(), 1);
}
#[test]
fn sair_so_fecha_a_bandeja() {
    let mut tray = with_profile(Distro::Running);
    tray.desk.click(Click::Quit);
    assert!(tray.seen.borrow().quit);
}

#[test]
fn desligar_sempre_pergunta_com_o_que_sera_encerrado() {
    let mut tray = with_profile(Distro::Running);
    tray.seen.borrow_mut().accepts = true;
    tray.desk.click(Click::Run(Command::Off));
    let asked = tray.seen.borrow().asked_off[0].clone();
    for part in ["Contêineres: db", "Sessões: nvim", "parar o contêiner db", "encerrar a distro Ubuntu", "uso pessoal"]
    {
        assert!(asked.contains(part), "{part}: {asked}");
    }
    assert!(matches!(tray.done().last(), Some(Action::TerminateDistro { .. })));
    assert!(tray.told().contains("Ambiente desligado.") && tray.told().contains("+1965 MB"), "{}", tray.told());
    assert!(tray.menu().headline.starts_with("Desligado") && !tray.menu().busy);
}
#[test]
fn cancelar_ou_fechar_o_dialogo_nao_altera_nada() {
    let mut tray = with_profile(Distro::Running);
    tray.desk.click(Click::Run(Command::Off));
    assert_eq!((tray.seen.borrow().asked_off.len(), tray.done().len(), tray.seen.borrow().told.len()), (1, 0, 0));
    assert!(tray.menu().headline.starts_with("Ligado") && !tray.menu().busy);
}
#[test]
fn se_algo_mudou_com_o_dialogo_aberto_nada_e_feito() {
    let mut tray = with_profile(Distro::Running);
    tray.seen.borrow_mut().accepts = true;
    let world = tray.world.clone();
    *tray.during.borrow_mut() = Some(Box::new(move || {
        world.lock().unwrap().snapshot.sessions.push(Session { kind: SessionKind::Agent, name: "claude".into() });
    }));
    tray.desk.click(Click::Run(Command::Off));
    assert!(tray.done().is_empty() && tray.told().contains("O ambiente mudou"), "{}", tray.told());
}
#[test]
fn ligar_e_pausar_nao_perguntam_e_avisam_o_que_ficou_de_fora() {
    let mut tray = with_profile(Distro::Stopped);
    tray.world.lock().unwrap().snapshot.containers.clear();
    tray.desk.click(Click::Run(Command::On));
    assert!(tray.told().starts_with("Ambiente ligado."), "{}", tray.told());
    tray.desk.click(Click::Run(Command::On));
    assert_eq!(tray.told(), text::NOTHING);
    tray.world.lock().unwrap().snapshot.containers.push(Container { name: "db".into(), compose_file: None });
    tray.desk.click(Click::Run(Command::Pause));
    assert!(tray.told().contains("Ambiente pausado.") && tray.told().contains("Atenção:"), "{}", tray.told());
    assert!(tray.seen.borrow().asked_off.is_empty());
}
#[test]
fn durante_a_operacao_o_menu_fica_ocupado_e_mostra_a_etapa() {
    let mut tray = with_profile(Distro::Running);
    tray.seen.borrow_mut().accepts = true;
    tray.desk.start();
    tray.desk.click(Click::Run(Command::Off));
    let menus = tray.seen.borrow().menus.clone();
    let (first, last) = (&menus[0], &menus[menus.len() - 1]);
    assert!(!first.busy && !last.busy && menus[1..menus.len() - 1].iter().all(|menu| menu.busy));
    assert!(menus.iter().any(|menu| menu.headline.contains("Desligando: parar o contêiner db")));
}
#[test]
fn falha_no_meio_ou_outra_operacao_e_explicada() {
    let mut tray = with_profile(Distro::Running);
    tray.seen.borrow_mut().accepts = true;
    tray.world.lock().unwrap().fails_at = Some(0);
    tray.desk.click(Click::Run(Command::Off));
    assert!(tray.told().contains("Não terminou: falha ao parar o contêiner db"), "{}", tray.told());
    assert!(!tray.menu().busy);
    tray.world.lock().unwrap().locked = true;
    tray.desk.click(Click::Run(Command::Off));
    assert!(tray.done().is_empty() && tray.told().contains("outra operação"));
}
/// A mesma situação, pelas duas portas: mesma lista antes de confirmar, mesma recusa e mesmas ações.
#[test]
fn a_bandeja_e_a_cli_fazem_exatamente_o_mesmo() {
    let changes: [fn(&mut Snapshot); 5] = [
        |_| (),
        |now| now.inside_distro = true,
        |now| now.distro = Distro::Missing,
        |now| now.other_distros.push("Debian".into()),
        |now| (now.held, now.models) = (true, vec!["llama3".into()]),
    ];
    for (case, change) in changes.iter().enumerate() {
        for (name, command) in [("on", Command::On), ("pause", Command::Pause), ("off", Command::Off)] {
            let (mut tray, terminal) = (with_profile(Distro::Running), with_profile(Distro::Running));
            for setup in [&tray, &terminal] {
                change(&mut setup.world.lock().unwrap().snapshot);
                setup.seen.borrow_mut().accepts = true;
            }
            tray.desk.click(Click::Run(command));
            let fake = Fake(terminal.world.clone());
            let args = [name, "--profile", PROFILE].map(String::from);
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let mut open = |_: &Profile| Ok(Box::new(fake.clone()) as Box<dyn Platform>);
            let desk = &mut workmode::prepare::Real;
            workmode::app::run(&args, &mut open, &mut |_| Some(true), desk, &mut out, &mut err);
            let (out, err) = (String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap());

            assert_eq!(tray.done(), terminal.done(), "caso {case}, {name}");
            if let Some(asked) = tray.seen.borrow().asked_off.first() {
                assert!(out.starts_with(asked.as_str()), "caso {case}, {name}: {asked}\n---\n{out}");
            }
            if !err.is_empty() {
                assert!(err.contains(&tray.told()), "caso {case}, {name}: {} | {err}", tray.told());
            }
        }
    }
}

#[test]
fn o_menu_so_traz_o_que_cabe_no_estado() {
    let mut tray = with_profile(Distro::Stopped);
    tray.world.lock().unwrap().snapshot.containers.clear();
    tray.seen.borrow_mut().accepts = true;
    tray.desk.start();
    assert_eq!(tray.menu().offers, [Command::On]);
    tray.desk.click(Click::Run(Command::On));
    assert_eq!(tray.menu().offers, [Command::Pause, Command::Off]);
    // Sem saber o estado, nenhuma ação some
    tray.world.lock().unwrap().fails = true;
    tray.desk.refresh();
    assert_eq!(tray.menu().offers.len(), 3);
    tray.world.lock().unwrap().fails = false;
    tray.desk.click(Click::Run(Command::Off));
    assert_eq!(tray.menu().offers, [Command::On]);
}
#[test]
fn pausado_oferece_ligar_e_desligar() {
    let mut tray = setup(Distro::Running);
    let mut profile: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(PROFILE).unwrap()).unwrap();
    profile["lifecycle"]["composeFiles"] = serde_json::json!(["/srv/api.yaml"]);
    let path = tray.folder.join("perfil.json");
    std::fs::write(&path, profile.to_string()).unwrap();
    settings::save(&tray.settings(), &path).unwrap();
    tray.world.lock().unwrap().snapshot.containers.clear();
    tray.desk.start();
    tray.desk.refresh();
    assert_eq!((tray.menu().face, tray.menu().offers), (Face::Paused, &[Command::On, Command::Off][..]));
}
#[test]
fn ao_iniciar_so_liga_se_a_pessoa_escolheu_e_so_fala_se_falhar() {
    let mut tray = with_profile(Distro::Stopped);
    tray.world.lock().unwrap().snapshot.containers.clear();
    tray.desk.turn_on_if_asked();
    assert!(tray.done().is_empty(), "o padrão é começar desligado");
    settings::save_turn_on(&tray.settings(), true).unwrap();
    tray.desk.turn_on_if_asked();
    assert!(matches!(tray.done()[..], [Action::HoldDistro { .. }]) && tray.seen.borrow().told.is_empty());
    // Abrir à mão nunca liga
    let mut tray = with_profile(Distro::Stopped);
    settings::save_turn_on(&tray.settings(), true).unwrap();
    tray.desk.start();
    assert!(tray.done().is_empty());
    tray.world.lock().unwrap().fails_at = Some(0);
    tray.desk.turn_on_if_asked();
    assert!(tray.told().contains("não ligou sozinho") && tray.told().contains("sem resposta"), "{}", tray.told());
    assert_eq!(tray.seen.borrow().told.len(), 1);
}
#[test]
fn perfil_apagado_com_a_bandeja_aberta_para_as_acoes_e_volta_sozinho() {
    let mut tray = setup(Distro::Running);
    let profile = tray.folder.join("perfil.json");
    std::fs::copy(PROFILE, &profile).unwrap();
    settings::save(&tray.settings(), &profile).unwrap();
    tray.desk.start();
    assert!(tray.menu().ready);
    std::fs::remove_file(&profile).unwrap();
    // O menu ainda está ativo até a próxima atualização: o clique explica e não altera nada
    tray.desk.click(Click::Run(Command::Off));
    assert!(tray.told().contains("não foi possível ler o perfil") && tray.done().is_empty());
    assert!(!tray.menu().ready && tray.menu().offers.is_empty());
    std::fs::copy(PROFILE, &profile).unwrap();
    tray.desk.refresh();
    assert!(tray.menu().ready);
}
#[test]
fn depois_de_uma_pausa_longa_atualiza_uma_vez_e_segue() {
    // Suspender e voltar aparece aqui como um intervalo que passou sem cliques, com o WSL demorando a responder
    let mut tray = with_profile(Distro::Running);
    let (send, clicks) = mpsc::channel();
    let world = tray.world.clone();
    // Espera duas consultas novas: a segunda com certeza começou depois da mudança anterior
    let two_looks = |world: &Mutex<World>| {
        let start = world.lock().unwrap().glances;
        while world.lock().unwrap().glances < start + 2 {
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    let computer = std::thread::spawn(move || {
        two_looks(&world);
        world.lock().unwrap().fails = true;
        two_looks(&world);
        world.lock().unwrap().fails = false;
        two_looks(&world);
        drop(send);
    });
    tray.desk.run(&clicks, Duration::from_millis(5));
    computer.join().unwrap();
    let headlines: Vec<_> = tray.seen.borrow().menus.iter().map(|menu| menu.headline.clone()).collect();
    assert_eq!(headlines.len(), 3, "{headlines:?}");
    assert!(headlines[1] == "Não foi possível consultar" && headlines[0] == headlines[2] && tray.told().is_empty());
}

#[test]
fn com_a_cli_no_meio_de_uma_operacao_nao_entra_na_distro() {
    let mut tray = with_profile(Distro::Running);
    tray.world.lock().unwrap().snapshot.held = true;
    tray.desk.click(Click::Prepared);
    let entered = tray.world.lock().unwrap().entered;
    tray.world.lock().unwrap().locked = true;
    tray.desk.refresh();
    assert!(tray.desk.without_icon().contains("outra operação"));
    assert_eq!(tray.world.lock().unwrap().entered, entered);
    // Terminou: volta a mostrar o ambiente por completo
    tray.world.lock().unwrap().locked = false;
    tray.desk.refresh();
    assert_eq!(tray.world.lock().unwrap().entered, entered + 1);
}
#[test]
fn menu_que_nao_foi_desenhado_e_tentado_de_novo() {
    let mut tray = with_profile(Distro::Running);
    tray.seen.borrow_mut().drawing_fails = true;
    tray.desk.start();
    tray.seen.borrow_mut().drawing_fails = false;
    tray.desk.refresh();
    tray.desk.refresh();
    assert_eq!(tray.seen.borrow().menus.len(), 2);
}

/// O mesmo ambiente falso, como se estivesse direto no Linux: "api" é do perfil e "db" não é.
#[cfg(not(windows))]
fn native() -> Setup {
    let setup = setup(Distro::Native);
    let mut profile: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(PROFILE).unwrap()).unwrap();
    profile.as_object_mut().unwrap().remove("wsl");
    profile["lifecycle"]["composeFiles"] = serde_json::json!(["/srv/api.yaml"]);
    profile["lifecycle"]["userServices"] = serde_json::json!(["tunel.service"]);
    let path = setup.folder.join("perfil.json");
    std::fs::write(&path, profile.to_string()).unwrap();
    settings::save(&setup.settings(), &path).unwrap();
    {
        let mut world = setup.world.lock().unwrap();
        world.snapshot.sessions.clear();
        world.snapshot.services = vec!["tunel.service".into()];
        world.snapshot.containers.push(Container { name: "api".into(), compose_file: Some("/srv/api.yaml".into()) });
        world.usage = Usage { available_mb: 9216, containers_mb: Some(1637), ..Usage::default() };
    }
    setup
}
#[test]
#[cfg(not(windows))]
fn no_linux_o_menu_mostra_os_conteineres_e_o_desligar_para_so_o_do_perfil() {
    let mut tray = native();
    tray.desk.start();
    assert_eq!(tray.menu().headline, "Ligado · contêineres 1,6 GB · livres 9,0 GB");
    tray.desk.click(Click::Run(Command::Off));
    let asked = tray.seen.borrow().asked_off[0].clone();
    assert!(asked.contains("parar o contêiner api") && asked.contains("1 contêiner fora"), "{asked}");
    assert!(tray.done().is_empty(), "Enter, Esc e fechar não desligam");

    tray.seen.borrow_mut().accepts = true;
    tray.desk.click(Click::Run(Command::Off));
    let service = Action::StopService { name: "tunel.service".into() };
    assert_eq!(tray.done(), [service, Action::StopContainer { name: "api".into(), timeout_seconds: 30 }]);
    assert!(
        tray.told().contains("Parou 1 contêiner e 1 serviço da conta do perfil") && !tray.told().contains("distro"),
        "{}",
        tray.told()
    );
    assert!(tray.menu().headline.starts_with("Desligado"));
}
#[test]
#[cfg(not(windows))]
fn sem_onde_mostrar_o_icone_explica_e_mostra_o_estado() {
    let mut tray = native();
    let text = tray.desk.without_icon();
    for part in [
        "AppIndicator",
        "comando workmode",
        "Ligado | Linux",
        "Contêineres: db, api",
        "Serviços da conta: tunel.service",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    assert!(tray.done().is_empty());

    let mut first = setup(Distro::Native);
    let text = first.desk.without_icon();
    assert!(text.contains("Escolha um perfil"), "{text}");
}

#[test]
fn o_icone_acompanha_o_estado_e_nao_muda_no_meio_da_operacao() {
    let mut tray = with_profile(Distro::Running);
    tray.seen.borrow_mut().accepts = true;
    tray.desk.start();
    tray.desk.click(Click::Run(Command::Off));
    let faces: Vec<_> = tray.seen.borrow().menus.iter().map(|menu| menu.face).collect();
    let (last, before) = faces.split_last().unwrap();
    assert!(*last == Face::Off && before.iter().all(|face| *face == Face::On), "{faces:?}");
}

/// Passa o tempo com a bandeja aberta, minuto a minuto, a partir das 18:00 de uma sexta-feira.
fn pass(tray: &mut Setup, minutes: u64, away: bool) {
    for _ in 0..minutes {
        let keyboard =
            if away { tray.world.lock().unwrap().keyboard + Duration::from_secs(60) } else { Duration::ZERO };
        tray.world.lock().unwrap().keyboard = keyboard;
        tray.clock.fetch_add(1, Ordering::Relaxed);
        tray.desk.refresh();
        tray.desk.automate();
    }
}
fn automated(distro: Distro, automation: &Automation) -> Setup {
    let mut tray = with_profile(distro);
    settings::save_automation(&tray.settings(), automation).unwrap();
    tray.desk.start();
    tray
}
fn idle(act: Act) -> Automation {
    Automation { idle: Idle { on: true, minutes: 30, act }, ..Automation::default() }
}

#[test]
fn sem_uso_so_pausa_uma_vez_e_nao_fecha_nada() {
    let mut tray = automated(Distro::Running, &idle(Act::Pause));
    pass(&mut tray, 35, false);
    pass(&mut tray, 30, true);
    assert!(tray.done().is_empty());
    pass(&mut tray, 45, true);
    assert!(matches!(&tray.done()[..], [Action::StopContainer { name, .. }] if name == "db"), "{:?}", tray.done());
    assert!(tray.told().starts_with("30 minutos sem uso.") && tray.told().contains("Ambiente pausado."));
    assert_eq!(tray.seen.borrow().told.len(), 1);
}
#[test]
fn desligar_sozinho_com_sessao_aberta_vira_pausa() {
    let mut tray = automated(Distro::Running, &idle(Act::Off));
    pass(&mut tray, 45, true);
    assert!(!tray.done().iter().any(|action| matches!(action, Action::TerminateDistro { .. })));
    assert!(tray.told().contains("porque há sessões abertas"), "{}", tray.told());

    // Sem sessão aberta, ou com a permissão da pessoa, desliga
    for allowed in [false, true] {
        let mut tray = automated(Distro::Running, &Automation { off_with_sessions: allowed, ..idle(Act::Off) });
        if !allowed {
            tray.world.lock().unwrap().snapshot.sessions.clear();
        }
        pass(&mut tray, 45, true);
        assert!(matches!(tray.done().last(), Some(Action::TerminateDistro { .. })), "{allowed}");
        assert_eq!((tray.menu().face, tray.seen.borrow().asked_off.len()), (Face::Off, 0));
    }
}
#[test]
fn rotina_do_horario_age_mesmo_com_a_pessoa_presente_e_uma_vez() {
    let daily = Daily { on: true, time: "18:30".into(), ..Daily::default() };
    let mut tray = automated(Distro::Running, &Automation { daily, ..Automation::default() });
    pass(&mut tray, 29, false);
    assert!(tray.done().is_empty());
    pass(&mut tray, 35, false);
    assert!(tray.done().len() == 1 && tray.told().starts_with("Horário da rotina: 18:30."), "{}", tray.told());
}
#[test]
fn automacao_desligada_ambiente_desligado_ou_ocupado_nao_faz_nada() {
    let daily = Daily { on: true, time: "18:30".into(), act: Act::Off, ..Daily::default() };
    let both = Automation { daily, ..idle(Act::Off) };
    for (distro, automation) in [(Distro::Running, &Automation::default()), (Distro::Stopped, &both)] {
        let mut tray = automated(distro, automation);
        pass(&mut tray, 45, true);
        assert!(tray.done().is_empty() && tray.seen.borrow().told.is_empty());
    }
    // A outra operação termina um minuto depois do horário: a rotina ainda vale
    let mut tray = automated(Distro::Running, &both);
    pass(&mut tray, 29, false);
    tray.world.lock().unwrap().locked = true;
    pass(&mut tray, 2, false);
    assert!(tray.done().is_empty());
    tray.world.lock().unwrap().locked = false;
    pass(&mut tray, 1, false);
    assert!(!tray.done().is_empty());
}
#[test]
fn terminal_so_abre_com_o_ambiente_ligado_e_so_fala_se_falhar() {
    let mut tray = with_profile(Distro::Running);
    tray.desk.start();
    assert!(tray.menu().terminal);
    tray.desk.click(Click::Terminal);
    assert!(tray.seen.borrow().told.is_empty());
    tray.desk.click(Click::Terminal);
    assert!(tray.told().contains("nenhum abriu"));
    for (distro, shown) in [(Distro::Stopped, false), (Distro::Native, true)] {
        let mut tray = with_profile(distro);
        if distro == Distro::Native {
            tray.world.lock().unwrap().usage.containers_mb = Some(0);
        }
        tray.desk.start();
        assert_eq!(tray.menu().terminal, shown, "{distro:?}");
    }
}
