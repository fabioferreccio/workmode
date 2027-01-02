//! A janela de detalhes com uma página e um ambiente falsos.

use super::*;
use crate::settings;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use workmode_core::reclaim::{Answer, Step};
use workmode_core::{Action, Container, Glance, Lock, Platform, Session};

const PROFILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../config/primary.example.json");

struct World {
    now: Snapshot,
    usage: Usage,
    locked: bool,
    queries: usize,
    done: Vec<Action>,
    fails: bool,
    /// Nenhuma etapa de liberar cabe.
    skips: bool,
}
#[derive(Clone)]
struct Fake(Arc<Mutex<World>>);
impl Platform for Fake {
    fn query(&self) -> Result<Snapshot, String> {
        let mut world = self.0.lock().unwrap();
        world.queries += 1;
        Ok(world.now.clone())
    }
    fn glance(&self) -> Result<Glance, String> {
        Err("não usado".into())
    }
    fn measure(&self) -> Result<Usage, String> {
        Ok(self.0.lock().unwrap().usage)
    }
    fn measure_after_off(&self) -> Result<Usage, String> {
        self.measure()
    }
    fn loaded(&self) -> Vec<Loaded> {
        vec![Loaded { name: "bge-m3".into(), mb: 1229, vram_mb: 1229 }]
    }
    fn lock(&self) -> Result<Lock, String> {
        if self.0.lock().unwrap().locked { Err("outra operação em andamento".into()) } else { Ok(Box::new(())) }
    }
    fn ranking(&self) -> Ranking {
        let heavy = |name: &str, mb| Heavy { name: name.into(), mb, processes: 1, way: None };
        Ranking {
            environment: vec![heavy("db", 2048), heavy("claude", 700)],
            cache_mb: Some(1500),
            computer: vec![heavy("msedge", 1229)],
            problems: vec![],
        }
    }
    fn reclaim(&mut self, step: &Step) -> Result<Answer, String> {
        let mut world = self.0.lock().unwrap();
        if world.skips {
            return Ok(Answer::Skipped("sem permissão".into()));
        }
        if world.fails && *step == Step::DropCaches {
            return Err("sem resposta".into());
        }
        world.usage.vm_resident_mb -= 1000;
        world.usage.available_mb += 1500;
        Ok(Answer::Done(14))
    }
    fn execute(&mut self, action: &Action) -> Result<(), String> {
        let mut world = self.0.lock().unwrap();
        if world.fails {
            return Err("sem resposta".into());
        }
        world.done.push(action.clone());
        if matches!(action, Action::TerminateDistro { .. }) {
            world.now = Snapshot { distro: Distro::Stopped, ..empty() };
            world.usage.vm_resident_mb = 0;
        }
        Ok(())
    }
}

fn empty() -> Snapshot {
    Snapshot {
        distro: Distro::Running,
        held: true,
        inside_distro: false,
        other_distros: vec![],
        containers: vec![],
        sessions: vec![],
        services: vec![],
        models: vec![],
    }
}
fn busy() -> Snapshot {
    Snapshot {
        containers: vec![Container { name: "db".into(), compose_file: None }],
        sessions: vec![Session { kind: SessionKind::Agent, name: "claude".into() }],
        models: vec!["bge-m3".into(), "outro".into()],
        ..empty()
    }
}
fn world(now: Snapshot) -> World {
    let usage = Usage { available_mb: 10035, total_mb: 32768, vm_resident_mb: 9216, ..Usage::default() };
    World { now, usage, locked: false, queries: 0, done: vec![], fails: false, skips: false }
}

type Screens = Rc<RefCell<Vec<Value>>>;
/// Responde a cada tela que espera algo com a próxima da lista. Acabou: fecha.
struct FakePage(Screens, RefCell<VecDeque<&'static str>>, Sender<Value>);
impl Page for FakePage {
    fn show(&self, screen: &Value) {
        self.0.borrow_mut().push(screen.clone());
        if screen["kind"] != "progress" {
            let kind = self.1.borrow_mut().pop_front().unwrap_or("close");
            self.2.send(json!({ "kind": kind })).unwrap();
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
    progress: Vec<String>,
    started: Vec<String>,
    world: Arc<Mutex<World>>,
}
fn play(world: World, profile: Option<&str>, answers: &[&'static str]) -> Seen {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let folder = std::env::temp_dir().join(format!("workmode-detalhes-{}-{id}", std::process::id()));
    let file = folder.join("bandeja.json");
    if let Some(profile) = profile {
        settings::save(&file, Path::new(profile)).unwrap();
    }
    let (send, messages) = channel();
    send.send(json!({ "kind": "ready" })).unwrap();
    let screens = Screens::default();
    let page = FakePage(screens.clone(), RefCell::new(answers.iter().copied().collect()), send);
    let (world, started) = (Arc::new(Mutex::new(world)), Rc::new(RefCell::new(vec![])));
    let (fake, log) = (Fake(world.clone()), started.clone());
    let pane = Pane::new(page, messages, Arc::new(AtomicBool::new(false)));
    let start = Box::new(move |argument: &str| log.borrow_mut().push(argument.to_string()));
    Details::new(pane, Box::new(move |_| Ok(Box::new(fake.clone()))), file, start).run();
    std::fs::remove_dir_all(folder).ok();
    let (progress, screens): (Vec<_>, Vec<_>) = screens.take().into_iter().partition(|s| s["kind"] == "progress");
    let progress = progress.iter().map(|screen| screen["text"].as_str().unwrap().to_string()).collect();
    assert_eq!(screens.last().unwrap()["kind"], "closed");
    Seen { screens, progress, started: started.take(), world }
}

#[test]
fn mostra_estado_memoria_listas_e_acoes() {
    let seen = play(world(busy()), Some(PROFILE), &[]);
    let screen = &seen.screens[0];
    assert_eq!((&screen["state"], &screen["label"]), (&json!("on"), &json!("Ligado")));
    assert_eq!(screen["profile"], "primary.example");
    assert_eq!(screen["offers"], json!(["pause", "off"]));
    assert_eq!(
        screen["used"],
        json!({ "title": "Memória da VM", "value": "9,0 GB", "caption": "de 12 GB do perfil", "percent": 75, "tone": "warning" })
    );
    assert_eq!(
        screen["free"],
        json!({ "title": "Memória livre no PC", "value": "9,8 GB", "caption": "de 32,0 GB, disponíveis para uso" })
    );
    assert_eq!(screen["lists"][0]["items"], json!([{ "name": "db" }]));
    assert_eq!(screen["lists"][1]["items"], json!([{ "name": "claude", "detail": "agente" }]));
    assert_eq!(
        screen["lists"][2]["items"],
        json!([{ "name": "bge-m3", "detail": "1,2 GB" }, { "name": "outro", "detail": null }])
    );
    assert!(screen["calm"].is_null() && screen["incomplete"] == false);
    assert_eq!((seen.world.lock().unwrap().queries, seen.started.len()), (1, 0), "uma consulta, sem laço");
}
#[test]
fn a_cor_da_memoria_acompanha_o_limite_do_perfil() {
    let tone = |vm_resident_mb| {
        let mut world = world(busy());
        world.usage.vm_resident_mb = vm_resident_mb;
        let used = play(world, Some(PROFILE), &[]).screens[0]["used"].clone();
        (used["percent"].as_u64().unwrap(), used["tone"].as_str().unwrap().to_string())
    };
    assert_eq!(tone(0), (0, "ok".into()));
    assert_eq!(tone(8600), (69, "ok".into()));
    assert_eq!(tone(8602), (70, "warning".into()));
    assert_eq!(tone(11060), (90, "error".into()));
    assert_eq!(tone(20000), (100, "error".into()));
}
#[test]
fn desligado_e_uma_boa_noticia_e_listas_vazias_nao_parecem_falha() {
    let mut off = world(Snapshot { distro: Distro::Stopped, held: false, ..empty() });
    off.usage.vm_resident_mb = 0;
    let screen = play(off, Some(PROFILE), &[]).screens.remove(0);
    assert!(screen["calm"].as_str().unwrap().contains("está livre"));
    assert_eq!((&screen["offers"], &screen["lists"]), (&json!(["on"]), &json!([])));
    // A VM ainda de pé: a frase seria falsa
    let screen = play(world(Snapshot { distro: Distro::Stopped, ..empty() }), Some(PROFILE), &[]).screens.remove(0);
    assert!(screen["calm"].is_null() && screen["notes"][0].as_str().unwrap().contains("ainda ocupa"));
    let screen = play(world(empty()), Some(PROFILE), &[]).screens.remove(0);
    assert_eq!(
        screen["lists"][0],
        json!({ "title": "Contêineres ativos", "empty": "Nenhum contêiner em execução", "items": [] })
    );
}
#[test]
fn ambiente_pela_metade_oferece_ligar_o_que_falta() {
    let screen = play(world(Snapshot { held: false, ..busy() }), Some(PROFILE), &[]).screens.remove(0);
    assert!(screen["incomplete"] == true && screen["notes"][0].as_str().unwrap().contains("nada mantém"));
}
#[test]
fn no_linux_nao_afirma_nada_sobre_sessoes_nem_vm() {
    let mut linux =
        world(Snapshot { distro: Distro::Native, held: false, services: vec!["x.service".into()], ..empty() });
    linux.usage = Usage { available_mb: 8192, total_mb: 16384, containers_mb: Some(512), ..Usage::default() };
    let screen = play(linux, Some(PROFILE), &[]).screens.remove(0);
    let text = screen.to_string();
    assert!(!text.contains("Sess") && !text.contains("VM") && text.contains("x.service"), "{text}");
    assert_eq!(screen["used"]["value"], "0,5 GB");
}
#[test]
fn desligar_pergunta_executa_mostra_o_resultado_e_avisa_a_bandeja() {
    let seen = play(world(busy()), Some(PROFILE), &["off", "confirm"]);
    let lines = seen.screens[1]["lines"].to_string();
    assert_eq!(seen.screens[1]["kind"], "confirm");
    for part in ["Contêineres: db", "Sessões: claude", "encerrar a distro", "não foi salvo se perde"] {
        assert!(lines.contains(part), "{part}: {lines}");
    }
    assert!(seen.screens[2]["result"]["text"].as_str().unwrap().starts_with("Ambiente desligado."));
    assert_eq!((&seen.screens[2]["result"]["tone"], &seen.screens[2]["state"]), (&json!("ok"), &json!("off")));
    assert!(seen.progress.iter().any(|text| text.contains("Desligando: parar o contêiner db")), "{:?}", seen.progress);
    assert_eq!(seen.started, [CHANGED]);
}
#[test]
fn mostra_quem_mais_ocupa_memoria_com_a_explicacao_ao_lado_do_botao() {
    let screen = play(world(busy()), Some(PROFILE), &[]).screens.remove(0);
    let heavy = &screen["heavy"];
    assert_eq!(heavy["lists"][0]["title"], "No ambiente");
    assert_eq!(
        heavy["lists"][0]["items"],
        json!([{ "name": "db", "detail": "2,0 GB" }, { "name": "claude", "detail": "700 MB" }])
    );
    assert_eq!(heavy["lists"][1]["items"], json!([{ "name": "msedge", "detail": "1,2 GB" }]));
    assert!(heavy["cache"].as_str().unwrap().ends_with("cerca de 1,5 GB"));
    assert!(heavy["hint"].as_str().unwrap().contains("não fecha nada"));
}
#[test]
fn liberar_memoria_nao_pergunta_nem_fecha_nada_e_mostra_antes_e_depois() {
    let seen = play(world(busy()), Some(PROFILE), &["reclaim"]);
    assert_eq!(seen.screens[1]["kind"], "details", "sem pergunta");
    let result = &seen.screens[1]["result"];
    assert_eq!(result["tone"], "ok");
    // Dois modelos, o cache e os aplicativos: quatro etapas
    assert_eq!(
        result["changes"],
        json!([
            { "title": "Memória da VM", "before": "9,0 GB", "after": "5,1 GB", "change": "−3,9 GB" },
            { "title": "Memória livre no PC", "before": "9,8 GB", "after": "15,7 GB", "change": "+5,9 GB" },
        ])
    );
    assert!(result["steps"].to_string().contains("14 aplicativos enxugados."), "{result}");
    assert!(result["note"].as_str().unwrap().contains("voltam quando eles as usam"));
    assert!(
        seen.progress.iter().any(|text| text == "Liberando memória: liberar o cache do Linux"),
        "{:?}",
        seen.progress
    );
    assert!(seen.world.lock().unwrap().done.is_empty());
    assert_eq!(seen.started, [CHANGED]);

    let seen = play(World { skips: true, ..world(busy()) }, Some(PROFILE), &["reclaim"]);
    let result = &seen.screens[1]["result"];
    assert_eq!((&result["tone"], &result["text"]), (&json!("warning"), &json!("Nada foi liberado")));

    let seen = play(World { fails: true, ..world(busy()) }, Some(PROFILE), &["reclaim", "refresh"]);
    let result = &seen.screens[1]["result"];
    assert!(
        result["tone"] == "warning" && result["steps"].to_string().contains("Falha ao liberar o cache"),
        "{result}"
    );
    assert!(seen.screens[2]["result"].is_null(), "some ao atualizar");
}
#[test]
fn cancelar_fechar_ou_pedir_outra_coisa_na_pergunta_nao_desliga() {
    for answers in [&["off", "cancel"][..], &["off"], &["off", "close"]] {
        let seen = play(world(busy()), Some(PROFILE), answers);
        assert!(seen.world.lock().unwrap().done.is_empty(), "{answers:?}");
    }
}
#[test]
fn falha_e_outra_operacao_sao_explicadas_e_da_para_repetir() {
    let seen = play(World { fails: true, ..world(busy()) }, Some(PROFILE), &["pause", "refresh"]);
    let result = &seen.screens[1]["result"];
    assert!(result["tone"] == "error" && result["text"].as_str().unwrap().contains("Não terminou"), "{result}");
    assert!(seen.screens[2]["result"].is_null(), "some ao atualizar");
    let seen = play(World { locked: true, ..world(busy()) }, Some(PROFILE), &["refresh"]);
    assert!(seen.screens[0]["error"].as_str().unwrap().contains("outra operação"));
    assert_eq!(seen.world.lock().unwrap().queries, 0, "não entra na distro enquanto outro programa a desliga");
}
#[test]
fn sem_perfil_oferece_preparar_o_computador() {
    let seen = play(world(busy()), None, &["prepare"]);
    assert!(seen.screens[0]["noProfile"] == true && seen.screens[0]["state"] == "problem");
    assert_eq!(seen.started, [PREPARE]);
    let seen = play(world(busy()), Some("/nao/existe.json"), &[]);
    assert!(seen.screens[0]["noProfile"] == false && seen.screens[0]["error"].as_str().unwrap().contains("perfil"));
}
