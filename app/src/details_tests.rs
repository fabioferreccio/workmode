//! A janela de detalhes com uma página e um ambiente falsos.

use super::*;
use crate::settings;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use workmode_core::memory::programs::{Ended, Program, Way};
use workmode_core::memory::reclaim::{Answer, Step};
use workmode_core::{Action, Container, Glance, Gpu, Lock, Session};
use workmode_core::{
    Activity, Environment, Launcher, MemoryProbe, MemoryReclaimer, Programs, Repositories, VirtualDisk,
};
use workmode_core::{Folder, Tool};

const PROFILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../config/primary.example.json");

struct World {
    now: Snapshot,
    usage: Usage,
    locked: bool,
    /// Depois de tantas travas, outra operação começa.
    locks_after: Option<usize>,
    rankings: usize,
    queries: usize,
    done: Vec<Action>,
    fails: bool,
    /// Nenhuma etapa de liberar cabe.
    skips: bool,
    /// Programas que continuam abertos depois do pedido.
    left: usize,
    ended: Vec<(Place, String)>,
    small: bool,
}
#[derive(Clone)]
struct Fake(Arc<Mutex<World>>);
impl Environment for Fake {
    fn query(&self) -> Result<Snapshot, String> {
        let mut world = self.0.lock().unwrap();
        world.queries += 1;
        Ok(world.now.clone())
    }
    fn glance(&self) -> Result<Glance, String> {
        let now = self.0.lock().unwrap().now.clone();
        Ok(Glance { distro: now.distro, other_distros: now.other_distros })
    }
    fn about_containers(&self) -> Vec<(String, String)> {
        vec![("db".into(), "postgres:16 · há 2 h".into())]
    }
    fn server(&self) -> Result<Option<Server>, String> {
        let running = !self.0.lock().unwrap().done.contains(&Action::StopServer);
        Ok(Some(Server { running, ..Server::default() }))
    }
    fn lock(&self) -> Result<Lock, String> {
        let mut world = self.0.lock().unwrap();
        world.locked |= world.locks_after == Some(0);
        world.locks_after = world.locks_after.map(|left| left.saturating_sub(1));
        if world.locked { Err("outra operação em andamento".into()) } else { Ok(Box::new(())) }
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
impl MemoryProbe for Fake {
    fn measure(&self) -> Result<Usage, String> {
        Ok(self.0.lock().unwrap().usage)
    }
    fn measure_after_off(&self) -> Result<Usage, String> {
        self.measure()
    }
    fn loaded(&self) -> Vec<Loaded> {
        vec![Loaded { name: "bge-m3".into(), mb: 1229, vram_mb: 1229 }]
    }
    fn gpus(&self) -> Result<Vec<Gpu>, String> {
        Ok(vec![Gpu { name: "RTX".into(), used_mb: 5325, total_mb: 12288 }])
    }
    fn ranking(&self) -> Ranking {
        self.0.lock().unwrap().rankings += 1;
        let heavy = |name: &str, mb, way| Heavy { name: name.into(), mb, processes: 1, way };
        Ranking {
            environment: vec![heavy("db", 2048, Some(Way::Stop)), heavy("claude", 700, None)],
            cache_mb: Some(1500),
            computer: vec![heavy("msedge", 1229, Some(Way::End))],
            problems: vec![],
        }
    }
}
impl MemoryReclaimer for Fake {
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
}
impl Programs for Fake {
    fn programs(&self) -> Result<Vec<Program>, String> {
        Ok(vec![Program { place: Place::Computer, name: "msedge".into(), processes: 3, mb: 1229 }])
    }
    fn end(&mut self, place: Place, name: &str) -> Result<Ended, String> {
        let mut world = self.0.lock().unwrap();
        world.ended.push((place, name.into()));
        Ok(Ended { asked: 3, left: world.left })
    }
}
impl Activity for Fake {}
impl VirtualDisk for Fake {
    fn disk(&self) -> Result<Option<Disk>, String> {
        if self.0.lock().unwrap().now.distro == Distro::Native {
            return Ok(None);
        }
        let mb = if self.0.lock().unwrap().small { 29798 } else { 43827 };
        Ok(Some(Disk { path: "ext4.vhdx".into(), mb, drive: "C:".into(), free_mb: 51200, sparse: false }))
    }
    fn compact(&mut self) -> Result<(), String> {
        self.0.lock().unwrap().small = true;
        Ok(())
    }
}
impl Repositories for Fake {}
impl Launcher for Fake {
    fn open(&self, folder: &Folder, tool: Tool) -> Result<(), String> {
        assert_eq!((folder.path(), tool), ("", Tool::Terminal));
        if self.0.lock().unwrap().left > 0 { Err("nenhum abriu".into()) } else { Ok(()) }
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
        server: None,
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
    World {
        now,
        usage,
        locked: false,
        locks_after: None,
        rankings: 0,
        queries: 0,
        done: vec![],
        fails: false,
        skips: false,
        left: 0,
        ended: vec![],
        small: false,
    }
}

type Screens = Rc<RefCell<Vec<Value>>>;
/// Responde a cada tela que espera algo com a próxima da lista. Acabou: fecha.
struct FakePage(Screens, RefCell<VecDeque<&'static str>>, Sender<Value>);
impl Page for FakePage {
    fn show(&self, screen: &Value) {
        self.0.borrow_mut().push(screen.clone());
        if screen["kind"] != "progress" {
            let answer = self.1.borrow_mut().pop_front().unwrap_or("close");
            // Só o nome, ou o pedido inteiro
            let answer =
                if answer.starts_with('{') { serde_json::from_str(answer).unwrap() } else { json!({ "kind": answer }) };
            self.2.send(answer).unwrap();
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
    Details::new(pane, Box::new(move |_| Ok(Box::new(fake.clone()))), file, None, start).run();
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
        screen["meters"],
        json!([
            { "title": "Memória da VM", "value": "9,0 GB", "total": "/ 12 GB", "percent": 75, "tone": "warning",
              "caption": "Cerca de 1,5 GB de cache liberável" },
            { "title": "Memória livre no PC", "value": "9,8 GB", "total": "de 32,0 GB", "percent": 30, "tone": "info",
              "caption": "Disponível para uso" },
            { "title": "GPU / VRAM (NVIDIA)", "value": "5,2 GB", "total": "/ 12,0 GB", "percent": 43, "tone": "ok",
              "caption": "1,2 GB recuperáveis ao descarregar" },
        ])
    );
    assert_eq!(screen["containers"], json!([{ "name": "db", "detail": "postgres:16 · há 2 h", "foreign": true }]));
    assert_eq!(screen["sessions"], json!([{ "name": "claude", "detail": "agente" }]));
    assert_eq!(
        screen["models"],
        json!([{ "name": "bge-m3", "detail": "1,2 GB VRAM" }, { "name": "outro", "detail": null }])
    );
    assert_eq!(screen["profiles"][0]["current"], true);
    assert!(screen["calm"].is_null() && screen["incomplete"] == false);
    assert_eq!((seen.world.lock().unwrap().queries, seen.started.len()), (1, 0), "uma consulta, sem laço");
}
#[test]
fn a_cor_da_memoria_acompanha_o_limite_do_perfil() {
    let tone = |vm_resident_mb| {
        let mut world = world(busy());
        world.usage.vm_resident_mb = vm_resident_mb;
        let used = play(world, Some(PROFILE), &[]).screens[0]["meters"][0].clone();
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
    assert_eq!((&screen["offers"], &screen["meters"][0]["caption"]), (&json!(["on"]), &json!("Ambiente desligado")));
    assert!(screen["disk"]["refusal"].is_null() && screen["disk"]["size"] == "42,8 GB", "{}", screen["disk"]);
    // A VM ainda de pé: a frase seria falsa
    let screen = play(world(Snapshot { distro: Distro::Stopped, ..empty() }), Some(PROFILE), &[]).screens.remove(0);
    assert!(screen["calm"].is_null() && screen["notes"][0].as_str().unwrap().contains("ainda ocupa"));
    let screen = play(world(empty()), Some(PROFILE), &[]).screens.remove(0);
    assert_eq!((&screen["containers"], &screen["sessions"], &screen["calm"]), (&json!([]), &json!([]), &Value::Null));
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
    assert!(
        screen["sessions"].is_null()
            && !text.contains("da VM")
            && !text.contains("Windows")
            && text.contains("x.service"),
        "{text}"
    );
    assert_eq!(screen["meters"][0]["value"], "0,5 GB");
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
    assert_eq!(heavy["lists"][0]["title"], "No ambiente (WSL)");
    assert_eq!(
        heavy["lists"][0]["items"],
        json!([{ "name": "db", "detail": "2,0 GB", "action": "stop", "mb": 2048 }, { "name": "claude", "detail": "700 MB", "action": null, "mb": 700 }])
    );
    assert_eq!(
        heavy["lists"][1]["items"],
        json!([{ "name": "msedge", "detail": "1,2 GB", "action": "end", "mb": 1229 }])
    );
    let note = |index: usize| heavy["lists"][index]["endNote"].as_str().unwrap();
    assert!(!note(0).contains("Windows") && note(0).ends_with("se perder."), "{}", note(0));
    assert!(note(1).ends_with("se você quer salvar."), "{}", note(1));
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

#[test]
fn age_em_uma_coisa_so_e_mostra_o_resultado() {
    let answers = [
        r#"{"kind":"stop","name":"db"}"#,
        r#"{"kind":"unload","name":"bge-m3"}"#,
        r#"{"kind":"end","place":"computer","name":"msedge"}"#,
        r#"{"kind":"end","place":"environment","name":"msedge"}"#,
        r#"{"kind":"stop","name":"sumiu"}"#,
        r#"{"kind":"server","on":false}"#,
    ];
    let seen = play(world(busy()), Some(PROFILE), &answers);
    let world = seen.world.lock().unwrap();
    assert!(
        matches!(&world.done[..], [Action::StopContainer { name, .. }, Action::UnloadModel { .. }, Action::StopServer] if name == "db")
    );
    assert_eq!(world.ended, [(Place::Computer, "msedge".to_string())], "no outro lado, não há o que encerrar");
    let tones: Vec<_> = seen.screens[1..7].iter().map(|screen| screen["result"]["tone"].as_str().unwrap()).collect();
    assert_eq!(tones, ["ok", "ok", "ok", "error", "error", "ok"]);
    assert_eq!(
        (&seen.screens[0]["ollama"]["running"], &seen.screens[6]["ollama"]["running"]),
        (&json!(true), &json!(false))
    );

    let seen = play(World { left: 1, ..self::world(busy()) }, Some(PROFILE), &answers[2..3]);
    assert_eq!(seen.screens[1]["result"]["tone"], "warning", "continua aberto");
}
#[test]
fn compactar_so_com_o_ambiente_desligado_e_mostra_antes_e_depois() {
    let seen = play(world(busy()), Some(PROFILE), &["compact"]);
    assert!(seen.screens[0]["disk"]["mustBeOff"] == true && !seen.world.lock().unwrap().small);
    assert!(seen.screens[1]["result"]["text"].as_str().unwrap().contains("precisa estar desligado"));

    let off = world(Snapshot { distro: Distro::Stopped, held: false, ..empty() });
    let seen = play(off, Some(PROFILE), &["compact"]);
    assert_eq!(
        seen.screens[1]["result"]["compacted"],
        json!({ "before": "42,8 GB", "after": "29,1 GB", "freed": "13,7 GB devolvidos ao C:" })
    );
}
#[test]
fn trocar_de_perfil_diz_o_resultado_e_um_arquivo_ruim_nao_vale() {
    let pick = |path: &str| -> &'static str { json!({ "kind": "profile", "path": path }).to_string().leak() };
    let seen = play(world(busy()), Some(PROFILE), &[pick(PROFILE), pick("/nao/existe.json")]);
    assert!(seen.screens[1]["result"]["text"].as_str().unwrap().starts_with("Perfil em uso: primary.example."));
    assert_eq!(
        (&seen.screens[2]["result"]["tone"], &seen.screens[2]["profile"]),
        (&json!("error"), &json!("primary.example"))
    );
    assert!(seen.world.lock().unwrap().done.is_empty(), "trocar não liga nem desliga nada");
    let seen = play(world(busy()), Some(PROFILE), &["settings", "automation"]);
    assert_eq!(seen.started, [SETTINGS, AUTOMATION]);
}
#[test]
fn terminal_abre_de_detalhes_e_a_falha_aparece_na_janela() {
    let seen = play(world(busy()), Some(PROFILE), &["terminal"]);
    assert!(seen.screens[0]["terminal"] == true && seen.screens[1]["result"].is_null() && seen.started.is_empty());
    let seen = play(World { left: 1, ..world(busy()) }, Some(PROFILE), &["terminal"]);
    assert!(seen.screens[1]["result"]["text"].as_str().unwrap().contains("nenhum abriu"));
    let off = world(Snapshot { distro: Distro::Stopped, held: false, ..empty() });
    assert_eq!(play(off, Some(PROFILE), &[]).screens[0]["terminal"], false, "abrir ligaria a distro");
}
#[test]
fn atualiza_sozinho_sem_andamento_e_sem_perder_o_resultado() {
    let fast = play(world(busy()), Some(PROFILE), &["reclaim", "tick", "tick"]);
    let kinds: Vec<_> = fast.screens.iter().map(|screen| screen["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["details", "details", "fresh", "fresh", "closed"]);
    assert_eq!(fast.screens[3]["screen"]["result"], fast.screens[1]["result"], "o resultado fica até a próxima ação");
    assert_eq!(fast.progress, play(world(busy()), Some(PROFILE), &["reclaim"]).progress, "nenhum aviso a mais");
    assert_eq!(fast.world.lock().unwrap().rankings, 2, "o que custa mais não entra em todas");
    let slow = play(world(busy()), Some(PROFILE), &["tick"; 6]);
    assert_eq!(slow.world.lock().unwrap().rankings, 2);
}
#[test]
fn atualizar_sozinho_nao_segura_a_distro_nem_atropela_outra_operacao() {
    // Ninguém a mantém ligada: entrar nela de tempos em tempos a impediria de parar
    let seen = play(world(Snapshot { held: false, ..busy() }), Some(PROFILE), &["tick"; 8]);
    let (world, last) = (seen.world.lock().unwrap(), &seen.screens[8]["screen"]);
    assert_eq!((world.queries, &last["containers"]), (1, &seen.screens[0]["containers"]));
    let seen = play(World { locks_after: Some(1), ..self::world(busy()) }, Some(PROFILE), &["tick"]);
    assert_eq!((seen.screens[1]["kind"].as_str(), seen.world.lock().unwrap().queries), (Some("same"), 1));
}
