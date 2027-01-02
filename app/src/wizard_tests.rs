//! A janela de preparação com uma página e um computador falsos.

use super::*;
use serde_json::json;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::fs;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use workmode_core::memory::reclaim::{Answer, Step};
use workmode_core::preparation::setup::{Elevated, Found, Item};
use workmode_core::{Action, Distro, Glance, Lock, Snapshot, Usage};
use workmode_core::{
    Activity, Environment, Launcher, MemoryProbe, MemoryReclaimer, Programs, Repositories, VirtualDisk,
};

/// O que aconteceu, na ordem, e o que ainda falta no computador.
#[derive(Default)]
struct World {
    did: Vec<String>,
    items: Vec<(&'static str, Found)>,
    scheduled: bool,
    fails_to_turn_on: bool,
    screens: Vec<Value>,
    /// Uma resposta para cada tela que espera algo. Acabou: fecha a janela.
    answers: VecDeque<Value>,
    picks: Option<PathBuf>,
    /// Fecha a janela quando esta etapa começa.
    closes_during: &'static str,
}
#[derive(Clone)]
struct Fake(Rc<RefCell<World>>);

struct FakePage(Fake, Sender<Value>, Arc<AtomicBool>);

impl Page for FakePage {
    fn show(&self, screen: &Value) {
        let mut world = self.0.0.borrow_mut();
        world.screens.push(screen.clone());
        let busy = screen["kind"] == "busy";
        let text = screen["text"].as_str().unwrap_or_default();
        let closing = !world.closes_during.is_empty() && text.contains(world.closes_during);
        if closing {
            self.2.store(true, Ordering::Relaxed);
        }
        if closing || !busy {
            let answer = if closing { None } else { world.answers.pop_front() };
            self.1.send(answer.unwrap_or_else(|| json!({ "kind": "close" }))).unwrap();
        }
    }
    fn pick_profile(&self) -> Option<PathBuf> {
        self.0.0.borrow_mut().picks.take()
    }
    fn close(&self) {
        self.0.0.borrow_mut().did.push("fechou".into());
    }
}
impl Host for Fake {
    fn simulate(&self) -> Result<Report, String> {
        let items = self.0.borrow().items.iter().map(|(name, state)| Item::new(name, *state, "")).collect();
        Ok(Report { items, ..Report::default() })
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
        let mut world = self.0.borrow_mut();
        world.did.push(format!("aplicou {} trocando {}", only.join(","), overwrite.join(",")));
        world
            .items
            .iter_mut()
            .filter(|item| only.iter().any(|name| name == item.0))
            .for_each(|item| item.1 = Found::Ok);
        Ok(())
    }
    fn create_linux_user(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn open_ollama(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn schedule(&mut self) -> Result<(), String> {
        self.0.borrow_mut().scheduled = true;
        Ok(())
    }
    fn unschedule(&mut self) -> Result<(), String> {
        self.0.borrow_mut().scheduled = false;
        Ok(())
    }
}
impl Environment for Fake {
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
    fn execute(&mut self, _: &Action) -> Result<(), String> {
        let mut world = self.0.borrow_mut();
        if world.fails_to_turn_on {
            return Err("sem resposta".into());
        }
        world.did.push("ligou".into());
        Ok(())
    }
}
impl MemoryProbe for Fake {
    fn measure(&self) -> Result<Usage, String> {
        Ok(Usage::default())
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
impl Activity for Fake {}
impl VirtualDisk for Fake {}
impl Repositories for Fake {}
impl Launcher for Fake {}
struct FakeGround(Fake, PathBuf);
impl Ground for FakeGround {
    fn computer(&self) -> Result<Computer, String> {
        Ok(Computer { system: System::Windows, user: "ana".into(), memory_gb: Some(16), processors: 8 })
    }
    fn default_profile(&self) -> Result<PathBuf, String> {
        Ok(self.1.join("perfil.json"))
    }
    fn host(&self, _: &Path, _: &Profile) -> Result<Box<dyn Host>, String> {
        Ok(Box::new(self.0.clone()))
    }
    fn platform(&self, _: &Profile) -> Result<Box<dyn Platform>, String> {
        Ok(Box::new(self.0.clone()))
    }
    fn cancel_resume(&self) -> Result<(), String> {
        self.0.0.borrow_mut().scheduled = false;
        Ok(())
    }
}

/// Pasta própria, que some no fim.
struct Scene(Fake, PathBuf);
impl Drop for Scene {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.1).ok();
    }
}
impl Scene {
    fn new(name: &str, items: &[(&'static str, Found)]) -> Self {
        let folder = std::env::temp_dir().join(format!("workmode-janela-{name}-{}", std::process::id()));
        fs::remove_dir_all(&folder).ok();
        fs::create_dir_all(&folder).unwrap();
        Self(Fake(Rc::new(RefCell::new(World { items: items.to_vec(), ..World::default() }))), folder)
    }
    fn run(&self, start: Start, answers: &[Value]) {
        let (send, messages) = channel();
        send.send(json!({ "kind": "ready" })).unwrap();
        let closed = Arc::new(AtomicBool::new(false));
        {
            let mut world = self.0.0.borrow_mut();
            world.answers = answers.iter().cloned().collect();
            world.screens.clear();
            world.did.clear();
        }
        let page = FakePage(self.0.clone(), send, closed.clone());
        let ground = FakeGround(self.0.clone(), self.1.clone());
        Wizard::new(Pane::new(page, messages, closed), ground, self.1.join("bandeja.json")).run(start);
        assert_eq!(self.did().last().unwrap(), "fechou");
    }
    fn did(&self) -> Vec<String> {
        self.0.0.borrow().did.clone()
    }
    /// As telas que esperam a pessoa.
    fn kinds(&self) -> Vec<String> {
        let world = self.0.0.borrow();
        let kinds = world.screens.iter().map(|screen| screen["kind"].as_str().unwrap().to_string());
        kinds.filter(|kind| kind != "busy").collect()
    }
    fn last(&self) -> Value {
        self.0.0.borrow().screens.last().unwrap().clone()
    }
    fn screen(&self, kind: &str) -> Value {
        self.0.0.borrow().screens.iter().rfind(|screen| screen["kind"] == kind).unwrap().clone()
    }
}
fn new_profile() -> Value {
    json!({ "kind": "save", "secondary": false, "answers": { "empresa": "Acme" } })
}
fn says(kind: &str) -> Value {
    json!({ "kind": kind })
}

#[test]
fn do_primeiro_uso_ao_ligado_sem_editar_nada() {
    let scene = Scene::new("novo", &[("distro", Found::Ok), ("vscode", Found::Absent), ("edge", Found::Different)]);
    let apply = json!({ "kind": "apply", "overwrite": ["edge", "inventado"] });
    scene.run(Start::Welcome, &[says("new"), new_profile(), apply]);
    assert_eq!(scene.kinds(), ["welcome", "form", "review", "end"]);
    assert_eq!(scene.did(), ["aplicou edge trocando edge", "aplicou vscode trocando edge", "ligou", "fechou"]);
    assert_eq!((&scene.last()["title"], &scene.last()["tone"]), (&"Tudo pronto".into(), &"ok".into()));
    let saved = settings::load(&scene.1.join("bandeja.json")).unwrap();
    assert!(fs::read_to_string(saved).unwrap().contains("Acme"));
}
#[test]
fn resposta_ruim_volta_com_o_motivo_e_o_que_foi_digitado() {
    let scene = Scene::new("ruim", &[]);
    let bad = json!({ "kind": "save", "secondary": false, "answers": { "git-email": "ruim" } });
    scene.run(Start::Welcome, &[says("new"), bad]);
    let form = scene.last();
    assert!(form["errors"][0].as_str().unwrap().contains("formato inválido"));
    assert_eq!(form["answers"]["git-email"], "ruim");
    assert!(!scene.1.join("perfil.json").exists());
}
#[test]
fn trocar_o_tipo_da_conta_troca_as_perguntas_e_mantem_o_que_vale() {
    let scene = Scene::new("tipo", &[]);
    let mode = json!({ "kind": "mode", "secondary": true, "answers": { "empresa": "Acme", "edge": "não" } });
    scene.run(Start::Welcome, &[says("new"), mode]);
    let form = scene.last();
    assert_eq!((&form["secondary"], &form["answers"]), (&true.into(), &json!({ "empresa": "Acme" })));
    assert!(form["questions"].as_array().unwrap().iter().all(|question| question["key"] != "edge"));
}
#[test]
fn escolher_arquivo_invalido_explica_e_nao_grava() {
    let scene = Scene::new("arquivo", &[]);
    let invalid = scene.1.join("x.json");
    fs::write(&invalid, "{}").unwrap();
    scene.0.0.borrow_mut().picks = Some(invalid);
    scene.run(Start::Welcome, &[says("pick"), says("pick")]);
    assert_eq!(scene.kinds(), ["welcome", "welcome", "welcome"]);
    assert!(scene.0.0.borrow().screens[1]["error"].as_str().unwrap().contains("perfil inválido"));
    assert_eq!(settings::load(&scene.1.join("bandeja.json")), None);
}
#[test]
fn reinicio_fica_agendado_ao_fechar_e_some_se_a_pessoa_nao_quiser() {
    for (answer, scheduled) in [("close", true), ("forget", false)] {
        let scene = Scene::new(answer, &[("wsl", Found::Absent), ("distro", Found::Ok)]);
        scene.run(Start::Welcome, &[says("new"), new_profile(), says("apply"), says(answer)]);
        assert!(scene.screen("end")["title"].as_str().unwrap().contains(if scheduled {
            "reiniciar"
        } else {
            "cancelada"
        }));
        assert_eq!(scene.0.0.borrow().scheduled, scheduled, "{answer}");
        // Depois de reiniciar, vai direto ao que falta. Abrir e desistir apaga o agendamento
        scene.run(Start::Resume, &[]);
        assert!(!scene.kinds().contains(&"welcome".into()) && !scene.0.0.borrow().scheduled);
    }
}
#[test]
fn fechar_em_qualquer_tela_ou_etapa_nao_deixa_agendamento_nem_liga() {
    let items = [("wsl", Found::Absent), ("distro", Found::Absent)];
    let answers = [says("new"), new_profile(), says("apply")];
    for count in 0..answers.len() {
        let scene = Scene::new(&format!("fecha{count}"), &items);
        scene.0.0.borrow_mut().scheduled = true;
        scene.run(Start::Welcome, &answers[..count]);
        assert_eq!((scene.did(), scene.0.0.borrow().scheduled), (vec!["fechou".to_string()], false), "{count}");
    }
    for step in ["Conferindo o que", "permissão de administrador", "na outra janela", "Ligando"] {
        let scene = Scene::new("etapa", &items);
        if step != "permissão de administrador" {
            scene.0.0.borrow_mut().items[0].1 = Found::Ok;
        }
        scene.0.0.borrow_mut().closes_during = step;
        scene.run(Start::Welcome, &answers);
        assert!(!scene.0.0.borrow().scheduled, "{step}");
    }
}
#[test]
fn falha_ao_ligar_e_explicada_e_pode_ser_repetida() {
    let scene = Scene::new("falha", &[("distro", Found::Ok)]);
    scene.0.0.borrow_mut().fails_to_turn_on = true;
    scene.run(Start::Welcome, &[says("new"), new_profile(), says("retry")]);
    assert_eq!(scene.kinds(), ["welcome", "form", "end", "end"]);
    assert!(scene.last()["lines"][0].as_str().unwrap().contains("sem resposta"));
}

#[test]
fn pendencias_do_ubuntu_aparecem_na_lista_e_no_fim() {
    let items = [("distro", Found::Ok), ("linux", Found::Absent), ("git", Found::Different)];
    let scene = Scene::new("ubuntu", &items);
    scene.run(Start::Welcome, &[says("new"), new_profile(), says("apply")]);
    for kind in ["review", "end"] {
        let screen = scene.screen(kind);
        let titles: Vec<_> = screen["items"].as_array().unwrap().iter().map(|item| &item["title"]).collect();
        assert!(titles.contains(&&"Ubuntu: Nome e e-mail do Git".into()), "{kind}: {titles:?}");
        assert!(!titles.contains(&&"Programas dentro do Ubuntu".into()), "{kind}: {titles:?}");
    }
}

#[test]
fn criar_comeca_nas_perguntas_e_voltar_mostra_o_inicio() {
    let scene = Scene::new("criar", &[("vscode", Found::Absent)]);
    scene.run(Start::Create, &[new_profile()]);
    assert_eq!(scene.kinds(), ["form", "review"]);
    scene.run(Start::Create, &[says("back")]);
    assert_eq!(scene.kinds(), ["form", "welcome"]);
}
