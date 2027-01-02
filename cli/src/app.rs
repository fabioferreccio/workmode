use crate::args::{self, Kind, Options, Request, Server as Verb, Task};
use crate::automation;
use crate::prepare::{self, Desk};
use crate::updates;
use serde::Serialize;
use std::io::Write;
use std::path::Path;
use workmode_core::automation::routine::Automation;
use workmode_core::environment::ollama;
use workmode_core::environment::single::{self, Target};
use workmode_core::maintenance::disk::{self, Compacted, Disk};
use workmode_core::memory::{programs, reclaim};
use workmode_core::preparation::setup::Item;
use workmode_core::projects;
use workmode_core::text::{self, Limit};
use workmode_core::updates::{Installed, Update};
use workmode_core::{
    Command, Consent, Distro, Finish, Place, Plan, Platform, Prepared, Profile, Project, Projects, Ranking, Reclaimed,
    Server, Snapshot, State, Step, Usage, Vram,
};

const VERSION: &str = include_str!("../../VERSION");

pub(crate) type Open<'a> = &'a mut dyn FnMut(&Profile) -> Result<Box<dyn Platform>, String>;
type Confirm<'a> = &'a mut dyn FnMut(&str) -> Option<bool>;

/// Como o comando terminou. O texto e o código de saída saem daqui.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Outcome {
    Done,
    Nothing,
    Planned,
    NeedsConfirmation,
    Cancelled,
    /// O ambiente mudou enquanto a pessoa decidia.
    Changed,
    /// O programa recebeu o pedido e continua aberto.
    StillOpen,
    /// Falta reiniciar o Windows para continuar.
    Restart,
    Failed,
}

impl Outcome {
    fn code(self) -> u8 {
        match self {
            Self::Done | Self::Nothing => 0,
            Self::Failed => 1,
            Self::Planned
            | Self::NeedsConfirmation
            | Self::Cancelled
            | Self::Changed
            | Self::StillOpen
            | Self::Restart => 2,
        }
    }
}

/// Resposta do `--json`. Campo sem valor não aparece.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Report {
    pub(crate) result: Outcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<State>,
    #[serde(skip_serializing_if = "Option::is_none")]
    snapshot: Option<Snapshot>,
    #[serde(skip_serializing_if = "Option::is_none")]
    usage: Option<Usage>,
    /// Quem mais ocupa memória, no `status`.
    #[serde(skip_serializing_if = "Option::is_none")]
    ranking: Option<Ranking>,
    /// Placas de vídeo e quanto os modelos ocupam nelas, no `status`.
    #[serde(skip_serializing_if = "Option::is_none")]
    vram: Option<Vram>,
    /// Quanto de memória de vídeo voltou ao pausar ou desligar.
    #[serde(skip_serializing_if = "Option::is_none")]
    vram_freed_mb: Option<u64>,
    /// As regras em vigor, no `automation`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) automation: Option<Automation>,
    /// A versão deste programa, no `check-update`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) installed: Option<Installed>,
    /// O que a consulta trouxe, no `check-update`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) update: Option<Update>,
    /// O disco virtual do WSL, no `status` e no `compact --dry-run`.
    #[serde(skip_serializing_if = "Option::is_none")]
    disk: Option<Disk>,
    /// O servidor do Ollama, no `status` e no `ollama`.
    #[serde(skip_serializing_if = "Option::is_none")]
    ollama: Option<Server>,
    /// Os projetos, no `projects`.
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    projects: Option<Projects>,
    /// O projeto aberto pelo `lazygit` ou pelo `terminal`.
    #[serde(skip_serializing_if = "Option::is_none")]
    project: Option<Project>,
    /// O que o `compact` fez.
    #[serde(skip_serializing_if = "Option::is_none")]
    compact: Option<Compacted>,
    /// O alvo do `stop`, do `unload` ou do `end`.
    #[serde(skip_serializing_if = "Option::is_none")]
    target: Option<Target>,
    /// Processos que continuam abertos depois do `end`.
    #[serde(skip_serializing_if = "Option::is_none")]
    processes_left: Option<usize>,
    /// O que o `reclaim` fez, com a memória antes e depois.
    #[serde(skip_serializing_if = "Option::is_none")]
    reclaim: Option<Reclaimed>,
    /// O que o `reclaim --dry-run` faria.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    reclaim_plan: Vec<reclaim::Step>,
    /// O que explica um ambiente pela metade.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) notes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    plan: Option<Plan>,
    /// Quantas ações do plano terminaram.
    #[serde(skip_serializing_if = "Option::is_none")]
    completed: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gained_mb: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) error: Option<String>,
    /// Onde o `init` gravou, ou gravaria, o perfil.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) profile: Option<String>,
    /// O perfil que o `init --dry-run` gravaria.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) draft: Option<serde_json::Value>,
    /// Componentes, no `setup`: todos na simulação; depois, só o que ficou faltando ou diferente.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) items: Vec<Item>,
}

impl Report {
    pub(crate) fn new(result: Outcome) -> Self {
        Self {
            result,
            state: None,
            snapshot: None,
            usage: None,
            ranking: None,
            vram: None,
            vram_freed_mb: None,
            automation: None,
            installed: None,
            update: None,
            disk: None,
            ollama: None,
            projects: None,
            project: None,
            compact: None,
            target: None,
            processes_left: None,
            reclaim: None,
            reclaim_plan: vec![],
            notes: vec![],
            plan: None,
            completed: None,
            gained_mb: None,
            error: None,
            profile: None,
            draft: None,
            items: vec![],
        }
    }
}

pub fn run(
    args: &[String],
    open: Open,
    confirm: Confirm,
    desk: &mut dyn Desk,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let request = match args::parse(args) {
        Ok(Request::Help) => {
            write!(out, "{}", args::USAGE).ok();
            return 0;
        }
        Ok(Request::Version) => {
            writeln!(out, "workmode {}", VERSION.trim()).ok();
            return 0;
        }
        Ok(request) => request,
        Err(message) => {
            writeln!(err, "ERRO: {message}\n\n{}", args::USAGE).ok();
            return 1;
        }
    };
    let (json, wait) = match &request {
        Request::Run(options) => (options.json, false),
        Request::Prepare(options) => (options.json, options.wait),
        Request::Automation(options) => (options.json, false),
        Request::CheckUpdate(options) => (options.json, false),
        Request::Help | Request::Version => (false, false),
    };
    // Com --json, o texto para pessoas é descartado e só o relatório vai para a saída.
    let mut quiet = std::io::sink();
    let text: &mut dyn Write = if json { &mut quiet } else { &mut *out };
    let result = match &request {
        Request::Prepare(options) => prepare::run(options, desk, open, text),
        Request::Automation(options) => automation::run(options, desk, text),
        Request::CheckUpdate(options) => Ok(updates::run(options, desk, text)),
        Request::Run(Options { task: Task::Ollama(Some(Verb::Manage | Verb::System)), .. }) => {
            let Request::Run(options) = &request else { unreachable!("acabou de conferir") };
            desk.settings().and_then(|file| care(options, &file, open, text))
        }
        Request::Run(options) => execute(options, open, confirm, text),
        Request::Help | Request::Version => return 0,
    };
    let report = result.unwrap_or_else(|message| {
        let mut report = Report::new(Outcome::Failed);
        report.error = Some(message);
        report
    });
    if json {
        writeln!(out, "{}", serde_json::to_string(&report).expect("relatório sempre vira JSON")).ok();
    } else if let Some(message) = &report.error {
        writeln!(err, "ERRO: {message}").ok();
    }
    if wait {
        // Aberto pelo Windows depois de reiniciar: sem isto, a janela fecharia antes de a pessoa ler
        desk.ask("Aperte Enter para fechar.");
    }
    report.result.code()
}

/// Liga, como o comando `on`.
pub(crate) fn on(profile: &Path, open: Open, json: bool, out: &mut dyn Write) -> Result<Report, String> {
    let profile = profile.to_str().ok_or("o caminho do perfil tem caracteres que não podem ser usados")?.into();
    let options = Options { task: Task::Run(Command::On), profile, json, dry_run: false, yes: true };
    execute(&options, open, &mut |_| None, out)
}

fn execute(options: &Options, open: Open, confirm: Confirm, out: &mut dyn Write) -> Result<Report, String> {
    let profile = workmode_platform::load_profile(options.profile.as_ref())?;
    let mut platform = open(&profile)?;
    let mut say = |lines: Vec<String>| lines.iter().for_each(|line| _ = writeln!(out, "{line}"));

    let command = match &options.task {
        Task::One { kind, name, place } => {
            let target = find(platform.as_ref(), *kind, name, *place)?;
            return one(options, platform.as_mut(), &profile, target, confirm, out);
        }
        Task::Ollama(Some(verb)) => {
            let target = Target::Server { on: *verb == Verb::Start };
            return one(options, platform.as_mut(), &profile, target, confirm, out);
        }
        Task::Ollama(None) => {
            let server = platform.server()?;
            say(server.as_ref().map_or(vec![format!("Nada a mostrar: {}.", ollama::MISSING)], Server::lines));
            return Ok(Report { ollama: server, ..Report::new(Outcome::Done) });
        }
        Task::Projects => {
            let all = projects::list(platform.as_ref())?;
            say(text::projects(&all));
            return Ok(Report { projects: Some(all), ..Report::new(Outcome::Done) });
        }
        Task::Open { tool, project } => {
            let project = if options.dry_run {
                projects::find(&projects::list(platform.as_ref())?.projects, project)?.clone()
            } else {
                projects::open(platform.as_ref(), project, *tool)?
            };
            let (folder, done) = (project.folder.path(), if options.dry_run { "Seria aberto" } else { "Aberto" });
            say(vec![format!("{done}: {tool} em ~/projetos/{folder}")]);
            let result = if options.dry_run { Outcome::Planned } else { Outcome::Done };
            return Ok(Report { project: Some(project), ..Report::new(result) });
        }
        Task::Compact => return compact(options, platform.as_mut(), out),
        Task::Run(command) => Some(*command),
        Task::Reclaim => return reclaim(options, platform.as_mut(), out),
        Task::Status => None,
    };
    let Some(command) = command else {
        let now = platform.query()?;
        let usage = platform.measure()?;
        let ranking = platform.ranking();
        let vram = Vram::look(platform.as_ref(), &platform.loaded());
        // Só informa: sem ele, o resto do status continua valendo
        let disk = platform.disk().ok().flatten();
        let server = platform.server().ok().flatten();
        say(text::status(&now, &profile, &usage, Limit::NONE));
        say(text::vram(&vram));
        say(disk.iter().map(text::disk).collect());
        say(server.as_ref().map_or(vec![], Server::lines));
        say(text::ranking(&ranking, now.distro == Distro::Native));
        let mut report = Report::new(Outcome::Done);
        report.state = Some(now.state(&profile));
        report.notes = now.notes(&profile, &usage);
        report.snapshot = Some(now);
        report.usage = Some(usage);
        report.ranking = Some(ranking);
        report.vram = Some(vram);
        report.disk = disk;
        report.ollama = server;
        return Ok(report);
    };

    let prepared = Prepared::new(command, platform.as_ref(), &profile)?;
    let finish = |result| {
        let mut report = Report::new(result);
        report.plan = Some(prepared.plan.clone());
        report
    };
    if prepared.is_nothing() {
        say(vec![text::NOTHING.into()]);
        return Ok(finish(Outcome::Nothing));
    }
    say(text::plan(&prepared, Limit::NONE));
    if options.dry_run {
        say(vec!["Simulação: nada foi alterado.".into()]);
        return Ok(finish(Outcome::Planned));
    }
    let mut consent = Consent::NotAsked;
    if prepared.plan.needs_confirmation && !options.yes {
        match if options.json { None } else { confirm("Continuar?") } {
            None => {
                say(vec!["Falta confirmar: repita com --yes. Nada foi alterado.".into()]);
                let mut report = finish(Outcome::NeedsConfirmation);
                report.snapshot = Some(prepared.now.clone());
                return Ok(report);
            }
            Some(false) => {
                say(vec!["Cancelado. Nada foi alterado.".into()]);
                return Ok(finish(Outcome::Cancelled));
            }
            Some(true) => consent = Consent::Seen,
        }
    }

    let mut progress = |step: Step| {
        let arrow = if matches!(step, Step::Action(_)) { "-> " } else { "" };
        say(vec![format!("{arrow}{step}")]);
    };
    match prepared.run(platform.as_mut(), consent, &mut progress)? {
        Finish::Changed => {
            say(vec![text::CHANGED.into()]);
            Ok(finish(Outcome::Changed))
        }
        Finish::Failed { completed, error } => {
            let mut report = finish(Outcome::Failed);
            report.error = Some(error);
            report.completed = Some(completed);
            Ok(report)
        }
        Finish::Done { memory } => {
            let mut report = finish(Outcome::Done);
            report.completed = Some(prepared.plan.actions.len());
            say(text::left_open(&prepared).into_iter().collect());
            if let Some(memory) = memory {
                say(text::memory(&memory));
                report.gained_mb = Some(memory.gained_mb);
                report.vram_freed_mb = memory.vram_freed_mb;
                report.usage = Some(memory.usage);
            }
            Ok(report)
        }
    }
}

/// Não pergunta: só roda com o ambiente já desligado, e nenhum arquivo muda.
fn compact(options: &Options, platform: &mut dyn Platform, out: &mut dyn Write) -> Result<Report, String> {
    let mut say = |line: &str| _ = writeln!(out, "{line}");
    if platform.glance()?.distro == Distro::Native {
        say(&format!("Nada a fazer: {}.", disk::NATIVE));
        return Ok(Report { notes: vec![disk::NATIVE.into()], ..Report::new(Outcome::Nothing) });
    }
    if options.dry_run {
        let disk = disk::ready(platform)?;
        say(&text::disk(&disk));
        say("Simulação: nada foi alterado. Quanto volta só dá para saber compactando.");
        return Ok(Report { disk: Some(disk), ..Report::new(Outcome::Planned) });
    }
    let result = disk::compact(platform, &mut |step| say(&format!("-> {step}")))?;
    say(&text::compacted(&result));
    Ok(Report { compact: Some(result), ..Report::new(Outcome::Done) })
}

/// Muda quem cuida do servidor do Ollama. Não pergunta: o próprio comando é a escolha, e dá para voltar atrás.
fn care(options: &Options, settings: &Path, open: Open, out: &mut dyn Write) -> Result<Report, String> {
    let profile = workmode_platform::load_profile(options.profile.as_ref())?;
    let mut platform = open(&profile)?;
    let managed = options.task == Task::Ollama(Some(Verb::Manage));
    let server = ollama::ready(platform.as_ref())?;
    let mut say = |line: &str| _ = writeln!(out, "{line}");
    say(if managed {
        "Será feito: o Ollama deixa de iniciar com o sistema, e o Workmode o liga e o desliga com o ambiente."
    } else {
        "Será feito: o Ollama volta a iniciar com o sistema, e o Workmode não o liga nem desliga mais."
    });
    if options.dry_run {
        say("Simulação: nada foi alterado.");
        return Ok(Report { ollama: Some(server), ..Report::new(Outcome::Planned) });
    }
    ollama::control(platform.as_mut(), managed)?;
    workmode_platform::settings::save_ollama(settings, managed)?;
    say("Feito. O servidor continua como está agora.");
    let server = platform.server()?.map(|server| Server { managed, ..server });
    Ok(Report { ollama: server, ..Report::new(Outcome::Done) })
}

fn find(platform: &dyn Platform, kind: Kind, name: &str, place: Option<Place>) -> Result<Target, String> {
    let name = name.to_string();
    Ok(match kind {
        Kind::Container => Target::Container { name },
        Kind::Model => Target::Model { name },
        Kind::Program => {
            let mut all = programs::named(platform, &name)?;
            all.retain(|program| place.is_none_or(|place| program.place == place));
            match &all[..] {
                [program] => Target::Program { place: program.place, name: program.name.clone() },
                [] => return Err(format!("{name} não está aberto ali. Nada foi alterado")),
                _ => {
                    let hint = "acrescente --in environment ou --in computer. Nada foi alterado";
                    return Err(format!("{name} está aberto no ambiente e no resto do computador: {hint}"));
                }
            }
        }
    })
}

/// Parar um contêiner e encerrar um programa perguntam antes. Descarregar um modelo não: ele volta no próximo uso.
fn one(
    options: &Options,
    platform: &mut dyn Platform,
    profile: &Profile,
    target: Target,
    confirm: Confirm,
    out: &mut dyn Write,
) -> Result<Report, String> {
    let mut say = |line: &str| _ = writeln!(out, "{line}");
    let finish = |result| Report { target: Some(target.clone()), ..Report::new(result) };
    let lines = single::describe(platform, profile, &target)?;
    let warned = lines.len() > 1;
    lines.iter().for_each(|line| say(line));
    if options.dry_run {
        say("Simulação: nada foi alterado.");
        return Ok(finish(Outcome::Planned));
    }
    // Parar o servidor sem nenhum modelo carregado não interrompe nada
    let asks = match target {
        Target::Model { .. } | Target::Server { on: true } => false,
        Target::Server { on: false } => warned,
        _ => true,
    };
    if !options.yes && asks {
        match if options.json { None } else { confirm("Continuar?") } {
            Some(true) => {}
            Some(false) => {
                say("Cancelado. Nada foi alterado.");
                return Ok(finish(Outcome::Cancelled));
            }
            None => {
                say("Falta confirmar: repita com --yes. Nada foi alterado.");
                return Ok(finish(Outcome::NeedsConfirmation));
            }
        }
    }
    let done = single::run(platform, profile, &target)?;
    say(&single::done(&target, &done));
    let mut report = finish(if done.left == 0 { Outcome::Done } else { Outcome::StillOpen });
    report.vram_freed_mb = done.vram_freed_mb;
    report.processes_left = matches!(target, Target::Program { .. }).then_some(done.left);
    Ok(report)
}

/// Não pergunta: nada é fechado, e o que sai da memória volta quando for usado.
fn reclaim(options: &Options, platform: &mut dyn Platform, out: &mut dyn Write) -> Result<Report, String> {
    let mut say = |lines: Vec<String>| lines.iter().for_each(|line| _ = writeln!(out, "{line}"));
    let now = platform.query()?;
    let native = now.distro == Distro::Native;
    if options.dry_run {
        let steps = reclaim::plan(&now);
        say(text::reclaim_plan(&steps, native));
        say(vec!["Simulação: nada foi alterado.".into()]);
        let mut report = Report::new(Outcome::Planned);
        report.reclaim_plan = steps;
        return Ok(report);
    }
    let result = reclaim::run(platform, &mut |step| say(vec![format!("-> {step}")]))?;
    say(text::reclaimed(&result, native));
    let mut report = Report::new(match () {
        () if result.failed() => Outcome::Failed,
        () if result.nothing() => Outcome::Nothing,
        () => Outcome::Done,
    });
    if result.failed() {
        report.error = Some("parte da liberação falhou; o resto foi feito, e repetir é seguro".into());
    }
    report.gained_mb = result.before.zip(result.after).map(|(before, after)| before.gained_mb(&after));
    report.reclaim = Some(result);
    Ok(report)
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
