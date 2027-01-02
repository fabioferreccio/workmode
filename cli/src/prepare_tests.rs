//! `init` e `setup` contra um computador e uma pessoa falsos.

use crate::app::run;
use crate::prepare::Desk;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use workmode_core::memory::reclaim::{Answer, Step};
use workmode_core::preparation::draft::{Computer, System};
use workmode_core::preparation::setup::{Elevated, Found, Host, Item, Report};
use workmode_core::updates::{Failure, Reply, Version};
use workmode_core::{Action, Distro, Glance, Lock, Platform, Profile, Snapshot, Usage};
use workmode_core::{
    Activity, Environment, Launcher, MemoryProbe, MemoryReclaimer, Programs, Releases, Repositories, VirtualDisk,
};

/// O que falta no computador e o que foi feito nele. Aplicar resolve tudo.
#[derive(Clone)]
struct Pc(Rc<RefCell<(Report, Vec<String>)>>);

impl Host for Pc {
    fn simulate(&self) -> Result<Report, String> {
        Ok(self.0.borrow().0.clone())
    }
    fn linux_user_exists(&self) -> Result<bool, String> {
        Ok(true)
    }
    fn lock(&self) -> Result<Lock, String> {
        Ok(Box::new(()))
    }
    fn apply_machine(&mut self, only: &[String], overwrite: &[String]) -> Result<Elevated, String> {
        self.apply_account(only, overwrite)?;
        Ok(Elevated::Ran(Ok("Resumo: fim".into())))
    }
    fn apply_account(&mut self, only: &[String], overwrite: &[String]) -> Result<(), String> {
        let mut pc = self.0.borrow_mut();
        pc.1.push(format!("aplicar {} trocando {}", only.join(","), overwrite.join(",")));
        pc.0.items.iter_mut().filter(|item| only.contains(&item.name)).for_each(|item| item.state = Found::Ok);
        Ok(())
    }
    fn create_linux_user(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn open_ollama(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn schedule(&mut self) -> Result<(), String> {
        self.0.borrow_mut().1.push("agendar".into());
        Ok(())
    }
    fn unschedule(&mut self) -> Result<(), String> {
        Ok(())
    }
}
impl Environment for Pc {
    fn query(&self) -> Result<Snapshot, String> {
        Ok(Snapshot {
            distro: Distro::Stopped,
            held: false,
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
        Err("não usado".into())
    }
    fn lock(&self) -> Result<Lock, String> {
        Ok(Box::new(()))
    }
    fn execute(&mut self, action: &Action) -> Result<(), String> {
        self.0.borrow_mut().1.push(action.to_string());
        Ok(())
    }
}
impl MemoryProbe for Pc {
    fn measure(&self) -> Result<Usage, String> {
        Ok(Usage::default())
    }
    fn measure_after_off(&self) -> Result<Usage, String> {
        self.measure()
    }
}
impl MemoryReclaimer for Pc {
    fn reclaim(&mut self, _: &Step) -> Result<Answer, String> {
        Err("não usado".into())
    }
}
impl Programs for Pc {}
impl Activity for Pc {}
impl VirtualDisk for Pc {}
impl Repositories for Pc {}
impl Launcher for Pc {}

/// Pasta própria, que some no fim. `answers` vazia é fim da entrada; sem ela, não há terminal.
struct Scene {
    pc: Pc,
    system: System,
    answers: Option<VecDeque<&'static str>>,
    asked: Vec<String>,
    folder: PathBuf,
    /// A lista de versões do GitHub. Vazia, não há internet.
    feed: &'static str,
}
impl Scene {
    fn new(name: &str, system: System) -> Self {
        let folder = std::env::temp_dir().join(format!("workmode-cli-{name}-{}", std::process::id()));
        fs::remove_dir_all(&folder).ok();
        fs::create_dir_all(&folder).unwrap();
        let report = Report { manual: system == System::Linux, ..Report::default() };
        Self { pc: Pc(Rc::new(RefCell::new((report, vec![])))), system, answers: None, asked: vec![], folder, feed: "" }
    }
    fn needs(self, items: &[(&str, Found)]) -> Self {
        self.pc.0.borrow_mut().0.items = items.iter().map(|(name, state)| Item::new(name, *state, "x")).collect();
        self
    }
    fn types(mut self, answers: &[&'static str]) -> Self {
        self.answers = Some(answers.iter().copied().collect());
        self
    }
    fn profile(&self) -> PathBuf {
        self.folder.join("perfil.json")
    }
    fn saved(&self) -> Value {
        serde_json::from_str(&fs::read_to_string(self.profile()).unwrap()).unwrap()
    }
    fn did(&self) -> Vec<String> {
        self.pc.0.borrow().1.clone()
    }
    fn cli(&mut self, args: &[&str]) -> (u8, String, String) {
        let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
        let (mut out, mut err, pc) = (vec![], vec![], self.pc.clone());
        let mut open = |_: &Profile| Ok(Box::new(pc.clone()) as Box<dyn Platform>);
        let code = run(&args, &mut open, &mut |_| None, self, &mut out, &mut err);
        (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
    }
}
impl Drop for Scene {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.folder).ok();
    }
}
struct Feed(&'static str);
impl Releases for Feed {
    fn releases(&self) -> Result<Reply, Failure> {
        if self.0.is_empty() { Err(Failure::Offline) } else { Ok(Reply { status: 200, body: self.0.into() }) }
    }
    fn open_page(&self, _: Version) -> Result<(), String> {
        unreachable!("a CLI só mostra o endereço")
    }
}
impl Desk for Scene {
    fn releases(&self) -> Box<dyn Releases> {
        Box::new(Feed(self.feed))
    }
    fn supported(&self) -> Result<(), String> {
        Ok(())
    }
    fn computer(&self) -> Result<Computer, String> {
        Ok(Computer { system: self.system, user: "ana".into(), memory_gb: Some(16), processors: 8 })
    }
    fn default_profile(&self) -> Result<PathBuf, String> {
        Ok(self.profile())
    }
    fn settings(&self) -> Result<PathBuf, String> {
        Ok(self.profile().with_file_name("bandeja.json"))
    }
    fn host(&self, _: &Path, _: &Profile, _: bool) -> Result<Box<dyn Host>, String> {
        Ok(Box::new(self.pc.clone()))
    }
    fn ask(&mut self, question: &str) -> Option<String> {
        self.asked.push(question.into());
        self.answers.as_mut()?.pop_front().map(String::from)
    }
}

#[test]
fn init_pergunta_repete_a_resposta_ruim_e_grava_um_perfil_valido() {
    // Principal, duas contas, empresa, áreas, nome, e-mail errado e certo, e o resto no padrão
    let typed = ["", "", "Acme", "", "Ana", "ruim", "", "", "", "", "", "", "", "s"];
    let mut scene = Scene::new("init", System::Windows).types(&typed);
    let (code, out, err) = scene.cli(&["init"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(
        out.contains("Seu e-mail nos commits do Git: formato inválido") && out.contains("workmode setup\n"),
        "{out}"
    );
    assert_eq!(
        (&scene.saved()["workspace"]["company"], &scene.saved()["git"]["name"]),
        (&"Acme".into(), &"Ana".into())
    );
    workmode_platform::load_profile(&scene.profile()).unwrap();
    // O que já existe nunca é trocado
    let (code, _, err) = scene.cli(&["init", "--yes"]);
    assert!(code == 1 && err.contains("já existe"));
}
#[test]
fn init_com_opcoes_nao_pergunta() {
    let mut scene = Scene::new("opcoes", System::Windows);
    let (code, out, _) =
        scene.cli(&["init", "--yes", "--json", "--mode", "secondary", "--empresa", "Acme", "--gpu", "não"]);
    assert_eq!(code, 0);
    let report: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((&report["result"], report["profile"].as_str()), (&"done".into(), scene.profile().to_str()));
    assert_eq!((&scene.saved()["mode"], &scene.saved()["linux"]["gpu"]), (&"secondary".into(), &false.into()));
    assert!(scene.asked.is_empty());
}
#[test]
fn init_simulado_ou_sem_resposta_nao_grava() {
    let mut scene = Scene::new("nada", System::Linux);
    let (code, out, _) = scene.cli(&["init", "--dry-run", "--json", "--servicos", "api.service"]);
    let report: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, &report["draft"]["lifecycle"]["userServices"][0]), (2, &"api.service".into()));
    for args in [&["init"][..], &["init", "--json"]] {
        assert_eq!(scene.cli(args).0, 2);
    }
    let mut scene = Scene::new("nao", System::Linux).types(&["", "", "", "n"]);
    let (code, out, _) = scene.cli(&["init"]);
    assert!(code == 2 && out.contains("Cancelado") && !scene.profile().exists(), "{out}");
    let (code, _, err) = scene.cli(&["init", "--yes", "--git-email", "x"]);
    assert!(code == 1 && err.contains("não se aplica"));
}
#[test]
fn opcoes_no_comando_errado_sao_recusadas() {
    let mut scene = Scene::new("args", System::Windows);
    for args in [
        &["setup", "--gpu", "sim"][..],
        &["init", "--wait"],
        &["init", "--overwrite", "edge"],
        &["init", "--mode", "outro"],
        &["init", "--empresa"],
        &["on", "--mode", "primary", "--profile", "x"],
        &["setup", "--yes"],
        &["setup", "--profile", "/nao/existe.json"],
    ] {
        let (code, _, err) = scene.cli(args);
        assert!(code == 1 && err.starts_with("ERRO:"), "{args:?}: {err}");
    }
    scene.cli(&["init", "--yes"]);
    assert!(scene.cli(&["setup", "--yes", "--overwrite", "nada"]).2.contains("componente desconhecido"));
}
#[test]
fn setup_simulado_mostra_e_nao_altera() {
    let mut scene = Scene::new("simula", System::Windows).needs(&[("wsl", Found::Ok), ("vscode", Found::Absent)]);
    scene.cli(&["init", "--yes"]);
    let (code, out, _) = scene.cli(&["setup", "--dry-run"]);
    assert!(code == 2 && out.contains("VS Code (vscode): x") && out.contains("fica como está: wsl"), "{out}");
    let report: Value = serde_json::from_str(&scene.cli(&["setup", "--dry-run", "--json"]).1).unwrap();
    assert_eq!((&report["items"][1]["name"], &report["items"][1]["state"]), (&"vscode".into(), &"absent".into()));
    assert_eq!(scene.cli(&["setup", "--json"]).0, 2, "sem --yes, o JSON não aplica");
    assert_eq!(scene.cli(&["setup"]).0, 2, "sem terminal, não aplica");
    assert!(scene.did().is_empty());
}
#[test]
fn setup_pergunta_cada_troca_aplica_e_liga() {
    let needs =
        [("distro", Found::Ok), ("vscode", Found::Absent), ("ollama", Found::Different), ("shell", Found::Different)];
    let mut scene = Scene::new("aplica", System::Windows).needs(&needs).types(&["s", "n", "s", ""]);
    scene.cli(&["init", "--yes"]);
    let (code, out, err) = scene.cli(&["setup", "--wait"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert_eq!(scene.did(), ["aplicar vscode,ollama trocando ollama", "ligar a distro Ubuntu e mantê-la ligada"]);
    assert!(out.contains("Ficou como estava") && out.contains("(shell)"), "{out}");
    assert!(scene.asked.last().unwrap().contains("fechar"));
}
#[test]
fn setup_desistindo_ou_faltando_reiniciar_sai_com_dois_e_nao_liga() {
    let needs = [("wsl", Found::Absent), ("distro", Found::Absent)];
    let mut scene = Scene::new("desiste", System::Windows).needs(&needs).types(&["n"]);
    scene.cli(&["init", "--yes"]);
    let (code, out, _) = scene.cli(&["setup"]);
    assert!(code == 2 && out.contains("Cancelado") && scene.did().is_empty());
    let (code, out, _) = scene.cli(&["setup", "--yes", "--json"]);
    let report: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, &report["result"]), (2, &"restart".into()));
    assert_eq!(scene.did(), ["aplicar wsl trocando ", "agendar"]);
}
/// O perfil do Linux não tem a seção `wsl`, e o Windows o recusa ao ler.
#[test]
#[cfg(not(windows))]
fn setup_sem_perfil_cria_um_antes_e_no_linux_so_confere() {
    let mut scene = Scene::new("linux", System::Linux).needs(&[("docker", Found::Failed)]).types(&["", "", "", ""]);
    let (code, out, err) = scene.cli(&["setup"]);
    assert!(scene.profile().exists() && out.contains("Ainda não há perfil"), "{out}");
    assert!(code == 1 && err.contains("não instala no Linux") && scene.did().is_empty(), "{err}");
}

#[test]
fn setup_mostra_cada_pendencia_do_ubuntu() {
    let needs = [("distro", Found::Ok), ("linux", Found::Absent), ("git", Found::Different)];
    let mut scene = Scene::new("ubuntu", System::Windows).needs(&needs).types(&["n", "s", ""]);
    scene.cli(&["init", "--yes"]);
    let out = scene.cli(&["setup", "--dry-run"]).1;
    assert!(out.contains("Ubuntu: Nome e e-mail do Git (git): x") && !out.contains("Programas dentro"), "{out}");
    // No JSON, o resumo fica: é por ele que se sabe do conjunto
    let report: Value = serde_json::from_str(&scene.cli(&["setup", "--dry-run", "--json"]).1).unwrap();
    assert_eq!(report["items"].as_array().unwrap().len(), 3);
    let out = scene.cli(&["setup"]).1;
    assert!(scene.asked[0].contains("Ubuntu: Nome e e-mail do Git"), "{:?}", scene.asked);
    assert!(out.contains("Ficou como estava") && !out.contains("Programas dentro"), "{out}");
}

#[test]
fn automacao_mostra_muda_so_o_pedido_e_recusa_o_que_nao_entende() {
    let mut scene = Scene::new("automacao", System::Windows);
    let (code, out, _) = scene.cli(&["automation"]);
    assert!(
        code == 0 && out.contains("Sem uso: não faz nada.") && !out.contains("bandeja do Workmode aberta"),
        "{out}"
    );
    assert_eq!(scene.cli(&["automation", "--idle", "45", "--dry-run"]).0, 2);
    assert!(scene.cli(&["automation"]).1.contains("Sem uso: não faz nada."));
    let (code, out, _) = scene.cli(&["automation", "--idle", "45", "--daily", "18:30", "--daily-action", "off"]);
    assert_eq!(code, 0);
    for text in ["depois de 45 minutos, pausa.", "às 18:30, de segunda a sexta, desliga; com sessão aberta, só pausa."]
    {
        assert!(out.contains(text), "{text}: {out}");
    }
    let (_, out, _) = scene.cli(&["automation", "--idle", "off", "--json"]);
    let report: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(report["automation"]["idle"]["on"], false);
    assert_eq!(
        (&report["automation"]["daily"]["time"], &report["automation"]["offWithSessions"]),
        (&"18:30".into(), &false.into())
    );
    for args in
        [&["--idle", "1"][..], &["--idle", "x"], &["--daily", "25:00"], &["--days", "x"], &["--idle-action", "on"]]
    {
        assert_eq!(scene.cli(&[&["automation"], args].concat()).0, 1, "{args:?}");
    }
    assert!(scene.cli(&["automation"]).1.contains("às 18:30"));
    assert_eq!(scene.cli(&["status", "--idle", "30"]).0, 1);
}

#[test]
fn amostras_da_preparacao_e_da_automacao() {
    let commands = [
        "init",
        "init --yes",
        "init --yes",
        "setup --dry-run",
        "setup --dry-run --json",
        "setup",
        "setup --yes --overwrite nada",
        "setup --yes",
        "setup --yes --json",
        "automation",
        "automation --json",
        "automation --idle 30 --daily 19:00 --days all --dry-run",
        "automation --idle 30 --idle-action off --daily 19:00",
        "automation --json",
        "automation --off-with-sessions talvez",
        "automation --daily 25:00",
    ];
    for (name, system) in [("preparar-windows", System::Windows), ("preparar-linux", System::Linux)] {
        // O Windows recusa um perfil sem WSL, e cada resposta viraria essa recusa
        if cfg!(windows) && system == System::Linux {
            continue;
        }
        let needs = [("wsl", Found::Ok), ("wslconfig", Found::Absent), ("linux", Found::Different)];
        let mut scene = Scene::new(name, system).needs(&needs);
        let folder = scene.folder.display().to_string();
        let talk = |args: &&str| {
            let (code, out, err) = scene.cli(&args.split(' ').collect::<Vec<_>>());
            // A pasta muda a cada teste, e no Windows a barra também
            let clean = |text: String| {
                let text = text.replace(&folder.replace('\\', "\\\\"), "<pasta>").replace(&folder, "<pasta>");
                text.replace("<pasta>\\\\", "<pasta>/").replace("<pasta>\\", "<pasta>/")
            };
            (args.to_string(), (code, clean(out), clean(err)))
        };
        let talks: Vec<_> = commands.iter().map(talk).collect();
        crate::samples_tests::check(name, &talks);
    }
}

#[test]
fn check_update_mostra_a_versao_mesmo_sem_internet_e_segue_a_opcao_salva() {
    let mut scene = Scene::new("versoes", System::Linux);
    let (code, out, err) = scene.cli(&["check-update"]);
    assert!(code == 1 && out.starts_with("Versão instalada: ") && err.contains("Confira a internet"), "{out}{err}");
    let (_, out, _) = scene.cli(&["check-update", "--json"]);
    let report: Value = serde_json::from_str(&out).unwrap();
    assert!(report["result"] == "failed" && report["installed"]["version"].is_string() && report["error"].is_string());

    scene.feed = r####"[{"tag_name":"v999.0.0","prerelease":true,"body":"### Corrigido\n- **Um** defeito"},{"tag_name":"v0.1.0","prerelease":false}]"####;
    let (code, out, _) = scene.cli(&["check-update"]);
    assert!(
        code == 0 && out.contains("Há um pré-lançamento mais novo: 999.0.0") && !out.contains("Para baixar"),
        "{out}"
    );
    let (_, flag, _) = scene.cli(&["check-update", "--include-prereleases"]);
    assert!(flag.ends_with("  Corrigido:\n    - Um defeito\nPara baixar: https://github.com/fabioferreccio/workmode/releases/tag/v999.0.0\n"));
    workmode_platform::settings::save_prereleases(&scene.profile().with_file_name("bandeja.json"), true).unwrap();
    assert_eq!(scene.cli(&["check-update"]).1, flag);
    let report: Value = serde_json::from_str(&scene.cli(&["check-update", "--json"]).1).unwrap();
    assert_eq!((&report["result"], &report["update"]["available"]["version"]), (&"done".into(), &"999.0.0".into()));
    assert_eq!(report["update"]["includesPrereleases"], true);

    for args in [["check-update", "--yes"], ["check-update", "--dry-run"], ["status", "--include-prereleases"]] {
        assert_eq!(scene.cli(&args).0, 1, "{args:?}");
    }
}
