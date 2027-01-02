//! Os exemplos que o teste das páginas desenha (`tests/tela/cenas.json`). Saem dos mesmos tipos que o programa usa: um campo que muda aqui
//! muda lá.
//!
//! Mudou de propósito? Grave de novo com `WORKMODE_GRAVAR_AMOSTRAS=1 cargo test -p workmode-bandeja cenas` e confira a diferença no commit.

use super::*;
use std::path::Path;
use workmode_core::automation::routine::{Act, Daily, Idle};
use workmode_core::environment::single;
use workmode_core::preparation::draft::Kind;
use workmode_core::preparation::setup::{self, Found};
use workmode_core::text;
use workmode_core::updates::{Group, Version};

const MAIN: &str = r"C:\Users\ana\.workmode\principal.json";
const LIGHT: &str = r"D:\perfis\leve.json";

fn some(text: &str) -> Option<String> {
    Some(text.into())
}
fn line(name: &str, detail: &str) -> Line {
    Line { name: name.into(), detail: some(detail) }
}
fn meter(title: &'static str, value: &str, total: &str, percent: u64, tone: Tone, caption: &str) -> Meter {
    let (value, caption) = (value.into(), caption.into());
    Meter { title, value, caption, total: some(total), percent: Some(percent), tone: Some(tone), muted: false }
}
fn items(list: &[(&str, &str, u64, Option<Way>)]) -> Vec<HeavyItem> {
    let item = |&(name, detail, mb, action): &(&str, &str, u64, _)| HeavyItem {
        name: name.into(),
        detail: detail.into(),
        action,
        mb,
    };
    list.iter().map(item).collect()
}

fn on() -> Details {
    let (end, stop) = (Some(Way::End), Some(Way::Stop));
    let environment = HeavyList {
        title: "No ambiente (WSL)",
        place: Place::Environment,
        origin: "no WSL",
        empty: "Nada em execução",
        items: items(&[
            ("postgres-dev", "1,1 GB", 1126, stop),
            ("agente-1", "620 MB", 620, None),
            ("node", "412 MB", 412, end),
            ("dockerd", "96 MB", 96, None),
            ("redis-cache", "24 MB", 24, stop),
        ]),
        end_note: "O que não foi salvo nele pode se perder.".into(),
    };
    let computer = HeavyList {
        title: "No Windows",
        place: Place::Computer,
        origin: "no Windows",
        empty: "Sem medida",
        items: items(&[
            ("msedge", "1,2 GB", 1229, end),
            ("Code", "980 MB", 980, end),
            ("msedgewebview2", "755 MB", 755, None),
            ("nome-de-programa-muito-comprido-mesmo", "459 MB", 459, end),
            ("explorer", "342 MB", 342, None),
        ]),
        end_note: "O que não foi salvo nele pode se perder. No Windows, programa com janela aberta recebe o pedido de fechar e pode \
                   perguntar se você quer salvar."
            .into(),
    };
    let choice = |path: &str, name: &str, current, change: &str| Choice {
        path: path.into(),
        name: name.into(),
        current,
        change: change.into(),
    };
    let container = |name: &str, detail, foreign| Container { name: name.into(), detail: some(detail), foreign };
    Details {
        state: State::On,
        label: "Ligado".into(),
        profile: "principal".into(),
        profiles: vec![
            choice(MAIN, "principal", true, "Nada muda."),
            choice(
                LIGHT,
                "leve",
                false,
                "O limite de memória dele é 6 GB, e não 12 GB. O novo limite só vale depois de preparar este computador de novo e \
                 reiniciar o ambiente.",
            ),
        ],
        automation: some("Pausa após 30 min sem uso"),
        notes: vec![],
        incomplete: false,
        offers: State::On.offers().to_vec(),
        terminal: true,
        meters: vec![
            meter("Memória da VM", "3,1 GB", "/ 12 GB", 26, Tone::Ok, "Cerca de 1,4 GB de cache liberável"),
            meter("Memória livre no PC", "14,7 GB", "de 31,5 GB", 46, Tone::Info, "Disponível para uso"),
            meter("GPU / VRAM (NVIDIA)", "5,2 GB", "/ 12,0 GB", 43, Tone::Ok, "4,7 GB recuperáveis ao descarregar"),
        ],
        heavy: Heavy {
            lists: vec![environment, computer],
            cache: some("Cache do Linux que pode ser liberado: cerca de 1,4 GB"),
            problems: vec![],
            hint: text::reclaim_hint(false).into(),
        },
        sessions: Some(vec![
            line("bash", "terminal"),
            line("bash", "terminal"),
            line("agente-1", "agente"),
            line("code", "editor"),
            line("bash", "terminal"),
            line("agente-2", "agente"),
        ]),
        containers: vec![
            container("api-gateway", "node:22 · há 45 min", true),
            container("postgres-dev", "postgres:16 · há 2 h", false),
            container("redis-cache", "redis:7 · há 2 h", false),
        ],
        models: vec![line("qwen2.5-coder:7b", "4,7 GB VRAM")],
        ollama: Some(Server { running: true, unknown: false, refusal: None, stop_note: single::STOP_NOTE }),
        services: vec![],
        other_distros: vec![],
        disk: Disk {
            path: some(r"%USERPROFILE%\AppData\Local\wsl\{a1b2}\ext4.vhdx"),
            size: some("42,8 GB"),
            drive: some("C:"),
            free: some("84,2 GB"),
            must_be_off: true,
            refusal: some("Para compactar o disco virtual com segurança, o ambiente precisa estar desligado."),
        },
        calm: None,
        result: None,
    }
}

fn off() -> Details {
    let mut off = Details {
        state: State::Off,
        label: "Desligado".into(),
        offers: State::Off.offers().to_vec(),
        meters: vec![
            meter("Memória da VM", "0,0 GB", "/ 12 GB", 0, Tone::Ok, "Ambiente desligado"),
            meter("Memória livre no PC", "22,4 GB", "de 31,5 GB", 71, Tone::Info, "Disponível para uso"),
            meter("GPU / VRAM (NVIDIA)", "0,3 GB", "/ 12,0 GB", 2, Tone::Ok, "Nenhum modelo carregado"),
        ],
        sessions: Some(vec![]),
        containers: vec![],
        models: vec![],
        calm: Some("Ambiente desligado. A memória que ele usava está livre."),
        ..on()
    };
    off.heavy.lists[0].items.clear();
    off.heavy.cache = None;
    (off.disk.must_be_off, off.disk.refusal) = (false, None);
    off
}

fn paused() -> Details {
    let mut paused = Details {
        state: State::Paused,
        label: "Pausado".into(),
        automation: None,
        offers: State::Paused.offers().to_vec(),
        containers: vec![],
        models: vec![],
        result: Some(Outcome::ok("Ambiente pausado.\nMemória disponível: +1800 MB")),
        ..on()
    };
    paused.meters[2] = Meter {
        title: "GPU / VRAM (NVIDIA)",
        value: "Indisponível".into(),
        caption: "Nenhuma GPU NVIDIA detectada".into(),
        total: None,
        percent: None,
        tone: None,
        muted: true,
    };
    paused
}

fn reclaimed() -> Outcome {
    let change = |title: &str, before: &str, after: &str, change: &str| Change {
        title: title.into(),
        before: before.into(),
        after: after.into(),
        change: change.into(),
    };
    Outcome {
        changes: vec![
            change("Memória da VM", "9,2 GB", "4,1 GB", "−5,1 GB"),
            change("Memória livre no PC", "6,0 GB", "13,8 GB", "+7,8 GB"),
        ],
        steps: ["Modelo descarregado: qwen2.5-coder:7b.", "Cache do Linux liberado.", "14 aplicativos enxugados."]
            .map(String::from)
            .to_vec(),
        note: some(text::reclaim_note(false)),
        ..Outcome::ok("Memória liberada")
    }
}

fn compacted() -> Outcome {
    let (before, after) = ("42,8 GB".into(), "29,1 GB".into());
    let compacted = Some(Compacted { before, after, freed: "13,7 GB devolvidos ao C:".into() });
    Outcome { compacted, ..Outcome::ok("Disco compactado.") }
}

fn notes(title: &str, items: &[&str]) -> Notes {
    Notes {
        groups: vec![Group { title: title.into(), items: items.iter().map(|item| item.to_string()).collect() }],
        more: 0,
    }
}

fn settings() -> Settings {
    let known = |path: &str, name: &str, current, summary: Option<&str>, error: Option<&str>| Known {
        path: path.into(),
        name: name.into(),
        current,
        summary: summary.map(Into::into),
        error: error.map(Into::into),
    };
    let wrong = "perfil inválido:\nperfil.wsl: campo obrigatório no Windows";
    Settings {
        tab: "general",
        windows: true,
        saved: Saved {
            startup: true,
            turn_on: false,
            prereleases: false,
            automation: Automation { idle: Idle { on: true, ..Idle::default() }, ..Automation::default() },
        },
        draft: serde_json::json!({}),
        profiles: vec![
            known(MAIN, "principal", true, Some("Ubuntu · até 12 GB · 2 arquivos do Compose"), None),
            known(LIGHT, "leve", false, Some("Ubuntu · até 6 GB · sem contêineres próprios"), None),
            known(r"D:\perfis\pessoal.json", "pessoal", false, None, Some(wrong)),
        ],
        ollama: Some(OllamaChoice { choice: "system", ..OllamaChoice::default() }),
        installed: Installed {
            version: Version::parse("0.7.0").unwrap(),
            notes: notes(
                "Adicionado",
                &["Janela \"Projetos\": abre o lazygit na pasta certa.", "Comandos novos na CLI."],
            ),
        },
        update: None,
        checked: false,
        result: None,
    }
}

fn projects() -> Projects {
    let count = |text: &str, label: &str, tone| Count { text: text.into(), label: label.into(), tone };
    let row = |path: &str, head: &str, tone, counts: Vec<Count>| Row {
        name: path.split_once('/').map_or(path, |(_, name)| name).into(),
        path: path.into(),
        head: head.into(),
        loose: head.starts_with("commit"),
        tone,
        changed: !counts.is_empty(),
        conflict: counts.iter().any(|count| count.tone == Tone::Error),
        summary: counts.iter().map(|count| count.label.as_str()).collect::<Vec<_>>().join(", "),
        counts,
    };
    let broken = Row {
        summary: "não foi possível ler: o Git não respondeu em 5 s".into(),
        ..row("sandbox/modelo-pesado", "", Tone::Info, vec![])
    };
    let area = |name: &str, title: &str, projects| Area { name: name.into(), title: title.into(), projects };
    let (amber, green) = (Tone::Warning, Tone::Ok);
    Projects {
        state: Some(State::On),
        label: "Ligado".into(),
        profile: "principal".into(),
        lazygit: true,
        notes: vec!["Um projeto não pôde ser lido. O motivo está na linha dele.".into()],
        total: 9,
        changed: 4,
        conflicts: 1,
        areas: vec![
            area(
                "pessoal",
                "pessoal",
                vec![
                    row(
                        "pessoal/site",
                        "feat/nova-capa",
                        amber,
                        vec![count("~2", "2 alterados", amber), count("?1", "1 novo", Tone::Info)],
                    ),
                    row("pessoal/anotações de aula", "main", green, vec![]),
                    row("pessoal/receitas", "commit solto a1b2c3d", green, vec![]),
                ],
            ),
            area(
                "sandbox",
                "sandbox",
                vec![row("sandbox/jogo", "main", amber, vec![count("+4", "4 preparados", green)]), broken],
            ),
            area(
                "trabalho",
                "trabalho",
                vec![
                    row(
                        "trabalho/cliente-a/api-pagamentos",
                        "main",
                        Tone::Error,
                        vec![count("Conflito (2)", "2 em conflito", Tone::Error), count("~1", "1 alterado", amber)],
                    ),
                    row(
                        "trabalho/cliente-a/portal",
                        "feat/uma-branch-de-nome-muito-comprido-mesmo",
                        amber,
                        vec![
                            count("~3", "3 alterados", amber),
                            count("+1", "1 preparado", green),
                            count("?12", "12 novos", Tone::Info),
                        ],
                    ),
                    row("trabalho/cliente-b/cobrança", "main", green, vec![]),
                ],
            ),
            area("", "Raiz", vec![row("rascunho", "main", green, vec![])]),
        ],
        ..Projects::default()
    }
}

fn scenes() -> Vec<(&'static str, Screen)> {
    let details = |details| Screen::Details(Box::new(details));
    let projects_with = |projects| Screen::Projects(Box::new(projects));
    let nothing = || Projects {
        state: Some(State::On),
        label: "Ligado".into(),
        profile: "principal".into(),
        lazygit: true,
        ..Projects::default()
    };
    let settings_with = |settings| Screen::Settings(Box::new(settings));
    let rules = Automation {
        idle: Idle { on: true, minutes: 45, act: Act::Off },
        daily: Daily { on: true, ..Daily::default() },
        ..Automation::default()
    };
    let question = |key, label, help, kind, default: &str| Question { key, label, help, kind, default: default.into() };
    let item = |name: &str, state, detail: &str, changes: &[&str]| Item {
        changes: changes.iter().map(|change| (*change).into()).collect(),
        ..Item::new(name, state, detail)
    };
    let lines = |lines: &[&str]| lines.iter().map(|line| (*line).into()).collect::<Vec<String>>();
    let hold = "Atenção: nada mantém a distro Ubuntu ligada: ela pode parar ao fechar o último terminal; ligar o ambiente resolve.";
    let missing =
        "Ainda não há um perfil escolhido. Prepare este computador para criar um, ou escolha um que já existe.";
    vec![
        ("detalhes", details(on())),
        ("desligado", details(off())),
        ("pausado", details(paused())),
        ("liberou", details(Details { result: Some(reclaimed()), ..on() })),
        ("compactado", details(Details { result: Some(compacted()), ..off() })),
        ("avisos", details(Details { notes: lines(&[hold]), incomplete: true, ..on() })),
        (
            "semPerfil",
            Screen::Problem(Problem {
                state: "problem",
                label: "Atenção",
                error: missing.into(),
                no_profile: true,
                result: None,
            }),
        ),
        (
            "desligar",
            Screen::Confirm {
                lines: lines(&[
                    "Aberto agora:",
                    "Contêineres: postgres-dev, redis-cache",
                    "Sessões: bash, agente-1",
                    "Será feito:",
                    "  - parar o contêiner postgres-dev (prazo de 30 s)",
                    "  - encerrar a distro Ubuntu",
                    "Atenção: tudo o que estiver aberto na distro Ubuntu será encerrado, inclusive uso pessoal; o que não foi salvo se \
                     perde.",
                ]),
            },
        ),
        ("configuracoes", settings_with(settings())),
        ("automacao", settings_with(Settings { draft: serde_json::json!({ "automation": rules }), ..settings() })),
        (
            "ollamaVoltou",
            settings_with(Settings {
                ollama: Some(OllamaChoice { choice: "workmode", came_back: true, ..OllamaChoice::default() }),
                ..settings()
            }),
        ),
        (
            "versaoNova",
            settings_with(Settings {
                draft: serde_json::json!({ "prereleases": true }),
                update: Some(UpdateAnswer {
                    tone: Tone::Info,
                    text: "Há uma versão mais nova: 0.8.0, um pré-lançamento. A sua é a 0.7.0.".into(),
                    notes: Some(Notes { more: 2, ..notes("Corrigido", &["Um texto de fora com <img src=x onerror=alert(1)>."]) }),
                }),
                checked: true,
                ..settings()
            }),
        ),
        ("consultando", Screen::Progress { text: "Consultando o GitHub…".into() }),
        ("projetos", projects_with(projects())),
        (
            "projetosSemLazygit",
            projects_with(Projects {
                lazygit: false,
                notes: lines(&["O lazygit não está instalado no ambiente."]),
                result: Some(Outcome::error("Não foi possível abrir o terminal: nenhum abriu.")),
                ..projects()
            }),
        ),
        (
            "projetosDesligado",
            projects_with(Projects { state: Some(State::Off), label: "Desligado".into(), off: true, ..nothing() }),
        ),
        ("projetosVazio", projects_with(nothing())),
        (
            "projetosSemPerfil",
            projects_with(Projects { problem: some(missing), no_profile: true, ..Projects::default() }),
        ),
        ("inicio", Screen::Welcome { existing: some(r"C:\Users\ana\.workmode\perfil.json"), windows: true, error: None }),
        (
            "formulario",
            Screen::Form {
                windows: true,
                secondary: false,
                questions: vec![
                    question("git-email", "Seu e-mail nos commits do Git", "Vazio: o Git fica como está", Kind::Text, ""),
                    question(
                        "memoria",
                        "Memória máxima para o Ubuntu, em GB",
                        "O que ele não usar continua livre",
                        Kind::Number,
                        "8",
                    ),
                    question(
                        "gpu",
                        "Usar a placa de vídeo NVIDIA no Docker?",
                        "Só se este computador tiver uma",
                        Kind::YesNo,
                        "sim",
                    ),
                ],
                answers: Answers::from([("git-email".into(), "ruim".into())]),
                errors: lines(&["Seu e-mail nos commits do Git: formato inválido"]),
            },
        ),
        (
            "revisao",
            Screen::Review {
                manual: false,
                items: setup::shown(&[
                    item("wsl", Found::Ok, "3.0.5", &[]),
                    item("distro", Found::Ok, "Ubuntu", &[]),
                    item("vscode", Found::Absent, "será instalada a 1.151.1", &["instalar VS Code 1.151.1 nesta conta"]),
                    // O resumo sai da lista e dá o "Ubuntu:" aos itens de dentro dele
                    item("linux", Found::Absent, "", &[]),
                    item(
                        "docker",
                        Found::Absent,
                        "será instalada a 29.10.2",
                        &["adicionar o repositório oficial do Docker", "instalar Docker Engine 29.10.2"],
                    ),
                    item("git", Found::Different, "diferente do perfil: user.name", &[]),
                ]),
            },
        ),
        (
            "espera",
            Screen::Busy {
                text: "Instalando o que falta na sua conta, na outra janela. Pode demorar bastante. Se ela pedir uma senha, é a do seu \
                       usuário do Ubuntu ou a da nova chave SSH."
                    .into(),
            },
        ),
        (
            "fim",
            Screen::End {
                title: "Ainda falta algo".into(),
                tone: Tone::Warning,
                lines: lines(&[
                    "A permissão de administrador não foi concedida, e nada foi alterado na máquina.",
                    "Nada ficou agendado. Repetir é seguro: o que já foi feito não é refeito.",
                ]),
                items: vec![Item { title: "<b>HTML</b> não vale".into(), ..item("x", Found::Failed, "acesso negado", &[]) }],
                buttons: vec!["retry", "back"],
            },
        ),
    ]
}

/// Um objeto na ordem da lista: as etapas do topo dependem da tela anterior.
struct InOrder(Vec<(&'static str, Screen)>);
impl Serialize for InOrder {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(name, screen)| (name, screen)))
    }
}

#[test]
fn cenas_do_teste_das_paginas_saem_dos_tipos() {
    let now = serde_json::to_string_pretty(&InOrder(scenes())).unwrap() + "\n";
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/tela/cenas.json");
    if std::env::var_os("WORKMODE_GRAVAR_AMOSTRAS").is_some() {
        return std::fs::write(file, now).unwrap();
    }
    let saved = std::fs::read_to_string(file).unwrap();
    if let Some((line, (is, was))) = now.lines().zip(saved.lines()).enumerate().find(|(_, (is, was))| is != was) {
        panic!("cenas.json, linha {}:\n  era: {was}\n  é:   {is}", line + 1);
    }
    assert_eq!(now, saved);
}
