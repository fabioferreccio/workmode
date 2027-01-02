//! A janela de configurações com uma página e um sistema falsos.

use super::*;
use crate::settings::Settings;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::fs;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Sender, channel};
use workmode_core::updates::{Failure, Reply, Version};

const EXAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../config/primary.example.json");

#[derive(Default)]
struct World {
    screens: RefCell<Vec<Value>>,
    answers: RefCell<VecDeque<Value>>,
    pick: RefCell<Option<PathBuf>>,
    started: RefCell<Vec<String>>,
    at_login: Cell<bool>,
    entries: Cell<usize>,
    fails: Cell<bool>,
    server: RefCell<Option<Server>>,
    /// Como o GitHub responde. Vazio, não há internet.
    feed: RefCell<Option<Value>>,
    asked: Cell<usize>,
    pages: RefCell<Vec<String>>,
}
struct FakeReleases(Rc<World>);
impl Releases for FakeReleases {
    fn releases(&self) -> Result<Reply, Failure> {
        self.0.asked.set(self.0.asked.get() + 1);
        let body = self.0.feed.borrow().as_ref().map(Value::to_string);
        body.map(|body| Reply { status: 200, body }).ok_or(Failure::Offline)
    }
    fn open_page(&self, version: Version) -> Result<(), String> {
        self.0.pages.borrow_mut().push(version.page());
        if self.0.fails.get() { Err("sem navegador".into()) } else { Ok(()) }
    }
}
struct FakePage(Rc<World>, Sender<Value>);
impl FakePage {
    fn answer(&self) {
        let answer = self.0.answers.borrow_mut().pop_front().unwrap_or_else(|| json!({ "kind": "close" }));
        // Voltar para a janela pode não redesenhar nada: a resposta seguinte já vai junto
        let quiet = ["focus", "new", "openRelease"].contains(&answer["kind"].as_str().unwrap());
        self.1.send(answer).unwrap();
        if quiet {
            self.answer();
        }
    }
}
impl Page for FakePage {
    fn show(&self, screen: &Value) {
        // Uma etapa em andamento não espera resposta
        if screen["kind"] == "progress" {
            return;
        }
        self.0.screens.borrow_mut().push(screen.clone());
        self.answer();
    }
    fn pick_profile(&self) -> Option<PathBuf> {
        self.0.pick.take()
    }
    fn close(&self) {}
}
struct FakeSystem(Rc<World>, PathBuf);
impl System for FakeSystem {
    fn opens_at_login(&self) -> bool {
        self.0.at_login.get()
    }
    fn open_at_login(&self, on: bool) -> Result<(), String> {
        if self.0.fails.get() {
            return Err("acesso negado".into());
        }
        self.0.entries.set(self.0.entries.get() + 1);
        self.0.at_login.set(on);
        Ok(())
    }
    fn profiles(&self) -> Option<PathBuf> {
        Some(self.1.clone())
    }
    fn ollama(&self) -> Result<Option<Server>, String> {
        let managed = settings::read(&self.1.with_file_name("bandeja.json")).ollama;
        Ok(self.0.server.borrow().clone().map(|server| Server { managed, ..server }))
    }
    fn control_ollama(&self, managed: bool) -> Result<(), String> {
        if self.0.fails.get() {
            return Err("exige a senha de administrador".into());
        }
        self.0.server.borrow_mut().as_mut().unwrap().at_login = !managed;
        Ok(())
    }
    fn releases(&self) -> Box<dyn Releases> {
        Box::new(FakeReleases(self.0.clone()))
    }
    fn start(&self, argument: &str) {
        self.0.started.borrow_mut().push(argument.into());
    }
}

/// Uma pasta com "perfil.json", já escolhido, "outro.json" e um JSON que não é perfil.
struct Scene(Rc<World>, PathBuf);
impl Drop for Scene {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.1).ok();
    }
}
impl Scene {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("workmode-config-{name}-{}", std::process::id()));
        fs::create_dir_all(folder.join("perfis")).unwrap();
        for name in ["perfil", "outro"] {
            fs::copy(EXAMPLE, folder.join(format!("perfis/{name}.json"))).unwrap();
        }
        fs::write(folder.join("perfis/nada.json"), "{}").unwrap();
        settings::save(&folder.join("bandeja.json"), &folder.join("perfis").join("perfil.json")).unwrap();
        Self(Rc::default(), folder)
    }
    fn profile(&self, name: &str) -> String {
        self.1.join("perfis").join(format!("{name}.json")).to_string_lossy().into_owned()
    }
    fn saved(&self) -> Settings {
        settings::read(&self.1.join("bandeja.json"))
    }
    fn run(&self, answers: &[Value]) -> Vec<Value> {
        *self.0.answers.borrow_mut() = answers.iter().cloned().collect();
        let (send, messages) = channel();
        send.send(json!({ "kind": "ready" })).unwrap();
        let pane = Pane::new(FakePage(self.0.clone(), send), messages, Arc::new(AtomicBool::new(false)));
        let system = FakeSystem(self.0.clone(), self.1.join("perfis"));
        Preferences::new(pane, system, self.1.join("bandeja.json"), "general").run();
        self.0.screens.take()
    }
}
fn save(draft: Value) -> Value {
    json!({ "kind": "save", "draft": draft })
}

#[test]
fn mostra_o_que_vale_hoje_e_os_perfis_conhecidos() {
    let scene = Scene::new("mostra");
    let screen = scene.run(&[]).remove(0);
    assert_eq!((&screen["saved"]["startup"], &screen["saved"]["turnOn"]), (&json!(false), &json!(false)));
    let idle = &screen["saved"]["automation"]["idle"];
    assert_eq!((&idle["on"], &idle["act"]), (&json!(false), &json!("pause")), "nada sozinho sem a pessoa pedir");
    assert_eq!(screen["profiles"][1]["current"], true);
    let names: Vec<_> = screen["profiles"].as_array().unwrap().iter().map(|item| item["name"].clone()).collect();
    assert_eq!(names, ["outro", "perfil"], "outro JSON da pasta não entra");
    assert!(scene.0.started.borrow().is_empty());
}
#[test]
fn salva_so_o_que_mudou_e_avisa_a_bandeja() {
    let scene = Scene::new("salva");
    let screens = scene.run(&[save(json!({ "turnOn": true }))]);
    assert_eq!(screens[1]["result"]["tone"], "ok");
    assert_eq!(screens[1]["draft"], json!({}));
    let saved = scene.saved();
    assert!(saved.turn_on && saved.profile.unwrap() == Path::new(&scene.profile("perfil")));
    assert_eq!((scene.0.entries.get(), scene.0.at_login.get()), (0, false), "não cria o que ninguém pediu");
    assert_eq!(*scene.0.started.borrow(), [CHANGED]);

    scene.run(&[save(json!({ "startup": true }))]);
    let saved = scene.saved();
    assert!(saved.turn_on && saved.profile.unwrap() == Path::new(&scene.profile("perfil")));
    assert!(scene.0.at_login.get());
    // Com a entrada ligada, salvar qualquer coisa a refaz
    scene.run(&[save(json!({ "turnOn": false }))]);
    assert_eq!((scene.0.entries.get(), scene.0.at_login.get(), scene.saved().turn_on), (2, true, false));
    scene.run(&[save(json!({ "startup": false }))]);
    assert!(!scene.0.at_login.get());
}
#[test]
fn fechar_ou_cancelar_nao_grava_nada() {
    let scene = Scene::new("cancela");
    let before = scene.saved();
    scene.run(&[json!({ "kind": "focus", "draft": { "turnOn": true, "startup": true } })]);
    assert_eq!(scene.saved(), before);
    assert!(scene.0.started.borrow().is_empty() && scene.0.entries.get() == 0);
}
#[test]
fn ativar_um_perfil_vale_na_hora_e_mantem_o_que_ja_tinha_mudado() {
    let scene = Scene::new("escolhe");
    let other = scene.1.join("longe.json");
    fs::copy(EXAMPLE, &other).unwrap();
    *scene.0.pick.borrow_mut() = Some(other.clone());
    let screens = scene.run(&[json!({ "kind": "pick", "draft": { "turnOn": true } })]);
    assert_eq!(screens[1]["draft"], json!({ "turnOn": true }));
    assert!(
        screens[1]["profiles"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["name"] == "longe" && item["current"] == true)
    );
    assert_eq!((scene.saved().profile.unwrap(), scene.saved().turn_on), (other, false));
    assert_eq!(*scene.0.started.borrow(), [CHANGED]);

    let screens = scene.run(&[json!({ "kind": "activate", "path": scene.profile("outro"), "draft": {} })]);
    assert_eq!(screens[1]["result"]["tone"], "ok");
    assert_eq!(scene.saved().profile.unwrap(), Path::new(&scene.profile("outro")));

    *scene.0.pick.borrow_mut() = Some(scene.profile("nada").into());
    let screens = scene.run(&[json!({ "kind": "pick", "draft": {} })]);
    assert!(screens[1]["result"]["text"].as_str().unwrap().contains("perfil inválido"));
    assert_eq!(scene.saved().profile.unwrap(), Path::new(&scene.profile("outro")));
}
#[test]
fn salva_a_automacao_e_recusa_a_que_nao_faz_sentido() {
    let scene = Scene::new("automacao");
    let mut rules = scene.run(&[]).remove(0)["saved"]["automation"].clone();
    rules["idle"] = json!({ "on": true, "minutes": 60, "act": "pause" });
    let screens = scene.run(&[save(json!({ "automation": rules }))]);
    assert_eq!((&screens[1]["result"]["tone"], &screens[1]["saved"]["automation"]), (&json!("ok"), &rules));
    assert!(scene.saved().automation.idle.on && !scene.saved().automation.off_with_sessions);
    for (group, field, bad) in
        [("idle", "minutes", json!(0)), ("daily", "time", json!("25:00")), ("idle", "act", json!("x"))]
    {
        let mut wrong = rules.clone();
        wrong[group][field] = bad;
        let screens = scene.run(&[save(json!({ "automation": wrong }))]);
        assert_eq!(screens[1]["result"]["tone"], "error", "{group}.{field}");
        assert_eq!(scene.saved().automation.idle.minutes, 60);
    }
}
#[test]
fn falha_e_explicada_sem_perder_o_que_a_pessoa_mudou() {
    let scene = Scene::new("falha");
    scene.0.fails.set(true);
    let screens = scene.run(&[save(json!({ "startup": true }))]);
    assert!(screens[1]["result"]["text"].as_str().unwrap().contains("acesso negado"));
    assert_eq!((&screens[1]["draft"], &screens[1]["saved"]["startup"]), (&json!({ "startup": true }), &json!(false)));
    // O perfil sumiu entre mostrar e ativar
    let screens = scene.run(&[json!({ "kind": "activate", "path": scene.profile("sumiu"), "draft": {} })]);
    assert_eq!(screens[1]["result"]["tone"], "error");
    assert_eq!(scene.saved().profile.unwrap(), Path::new(&scene.profile("perfil")));
}
#[test]
fn perfil_atual_com_problema_aparece_com_o_motivo() {
    let scene = Scene::new("problema");
    fs::write(scene.profile("perfil"), "{}").unwrap();
    let screen = scene.run(&[]).remove(0);
    let current = screen["profiles"].as_array().unwrap().iter().find(|item| item["name"] == "perfil").unwrap();
    assert!(current["error"].as_str().unwrap().contains("perfil inválido"));
}
#[test]
fn criar_abre_o_assistente_e_voltar_a_janela_so_redesenha_com_novidade() {
    let scene = Scene::new("cria");
    let focus = || json!({ "kind": "focus", "draft": {} });
    let screens = scene.run(&[json!({ "kind": "new", "draft": {} }), focus(), focus()]);
    assert_eq!(screens.len(), 1);
    assert_eq!(*scene.0.started.borrow(), [CREATE]);
}
#[test]
fn o_ollama_so_muda_de_dono_quando_a_pessoa_salva_e_o_sistema_aceita() {
    let scene = Scene::new("ollama");
    assert!(scene.run(&[]).remove(0)["ollama"].is_null(), "sem Ollama, sem cartão");
    *scene.0.server.borrow_mut() = Some(Server { at_login: true, ..Server::default() });
    let screens = scene.run(&[save(json!({ "turnOn": true }))]);
    assert_eq!((&screens[1]["ollama"]["choice"], scene.saved().ollama), (&json!("system"), false), "nada muda sozinho");

    scene.0.fails.set(true);
    let screens = scene.run(&[save(json!({ "ollama": "workmode" }))]);
    assert!(screens[1]["result"]["text"].as_str().unwrap().contains("senha") && !scene.saved().ollama);
    scene.0.fails.set(false);
    let screens = scene.run(&[save(json!({ "ollama": "workmode" }))]);
    assert_eq!((&screens[1]["ollama"]["choice"], scene.saved().ollama), (&json!("workmode"), true));
    assert_eq!(screens[1]["ollama"]["cameBack"], false);

    // Uma atualização do Ollama recriou o atalho
    scene.0.server.borrow_mut().as_mut().unwrap().at_login = true;
    let screens = scene.run(&[json!({ "kind": "ollama", "draft": {} })]);
    assert_eq!((&screens[0]["ollama"]["cameBack"], &screens[1]["ollama"]["cameBack"]), (&json!(true), &json!(false)));
    scene.run(&[save(json!({ "ollama": "system" }))]);
    assert!(!scene.saved().ollama && scene.0.server.borrow().as_ref().unwrap().at_login);
}
#[test]
fn so_consulta_as_versoes_quando_a_pessoa_pede_e_com_o_que_esta_marcado_na_tela() {
    let scene = Scene::new("versoes");
    *scene.0.feed.borrow_mut() = Some(json!([
        { "tag_name": "v999.0.0", "prerelease": true, "body": "### Adicionado\n- **Nova:** janela", "html_url": "https://exemplo.invalid" },
        { "tag_name": "v0.1.0", "prerelease": false },
    ]));
    let quiet = [
        json!({ "kind": "focus", "draft": {} }),
        json!({ "kind": "openRelease", "draft": {} }),
        save(json!({ "turnOn": true })),
    ];
    let screens = scene.run(&quiet);
    assert_eq!((scene.0.asked.get(), scene.0.pages.borrow().len()), (0, 0), "abrir, voltar e salvar não consultam");
    assert!(screens.iter().all(|screen| screen["update"].is_null() && screen["checked"] == false));
    assert!(!screens[0]["installed"]["notes"]["groups"].as_array().unwrap().is_empty(), "sem internet");

    let check = |draft: Value| json!({ "kind": "checkUpdate", "draft": draft });
    let screens =
        scene.run(&[check(json!({})), check(json!({ "prereleases": true })), json!({ "kind": "openRelease" })]);
    assert_eq!((&screens[1]["checked"], &screens[1]["update"]["notes"]), (&json!(true), &Value::Null));
    assert!(screens[1]["update"]["text"].as_str().unwrap().contains("Há um pré-lançamento mais novo: 999.0.0"));
    assert_eq!(screens[2]["update"]["notes"]["groups"][0]["items"], json!(["Nova: janela"]));
    assert_eq!((&screens[2]["draft"], scene.saved().prereleases), (&json!({ "prereleases": true }), false));
    assert_eq!(*scene.0.pages.borrow(), ["https://github.com/fabioferreccio/workmode/releases/tag/v999.0.0"]);
    assert_eq!(scene.0.asked.get(), 2);

    scene.run(&[save(json!({ "prereleases": true }))]);
    assert!(scene.saved().prereleases);
    assert!(scene.run(&[check(json!({}))])[1]["update"]["notes"].is_object(), "vale a opção salva");
}
#[test]
fn sem_internet_ou_sem_navegador_a_janela_explica() {
    let scene = Scene::new("sem-rede");
    let screens = scene.run(&[json!({ "kind": "checkUpdate", "draft": { "turnOn": true } })]);
    assert_eq!((&screens[1]["update"]["tone"], &screens[1]["draft"]["turnOn"]), (&json!("error"), &json!(true)));
    assert!(screens[1]["update"]["text"].as_str().unwrap().contains("Confira a internet"));
    *scene.0.feed.borrow_mut() = Some(json!([{ "tag_name": "v999.0.0", "prerelease": false }]));
    scene.0.fails.set(true);
    let check = json!({ "kind": "checkUpdate", "draft": {} });
    let screens = scene.run(&[check, json!({ "kind": "openRelease" }), json!({ "kind": "close" })]);
    assert!(screens[2]["result"]["text"].as_str().unwrap().contains("sem navegador") && screens[2]["checked"] == false);
}
