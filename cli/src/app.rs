use crate::args::{self, Options, Request};
use serde::Serialize;
use std::io::Write;
use workmode_core::{Action, Command, Plan, Platform, Profile, Snapshot, State, Usage, plan};

const VERSION: &str = include_str!("../../VERSION");

type Open<'a> = &'a mut dyn FnMut(&Profile) -> Result<Box<dyn Platform>, String>;
type Confirm<'a> = &'a mut dyn FnMut(&str) -> Option<bool>;

/// Como o comando terminou. O texto e o código de saída saem daqui.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Outcome {
    Done,
    Nothing,
    Planned,
    NeedsConfirmation,
    Cancelled,
    /// O ambiente mudou enquanto a pessoa decidia.
    Changed,
    Failed,
}

impl Outcome {
    fn code(self) -> u8 {
        match self {
            Self::Done | Self::Nothing => 0,
            Self::Failed => 1,
            Self::Planned | Self::NeedsConfirmation | Self::Cancelled | Self::Changed => 2,
        }
    }
}

/// Resposta do `--json`. Campo sem valor não aparece.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    result: Outcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<State>,
    #[serde(skip_serializing_if = "Option::is_none")]
    snapshot: Option<Snapshot>,
    #[serde(skip_serializing_if = "Option::is_none")]
    usage: Option<Usage>,
    /// O que explica um ambiente pela metade.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    notes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    plan: Option<Plan>,
    /// Quantas ações do plano terminaram.
    #[serde(skip_serializing_if = "Option::is_none")]
    completed: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gained_mb: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

impl Report {
    fn new(result: Outcome) -> Self {
        Self {
            result,
            state: None,
            snapshot: None,
            usage: None,
            notes: vec![],
            plan: None,
            completed: None,
            gained_mb: None,
            error: None,
        }
    }
}

pub fn run(args: &[String], open: Open, confirm: Confirm, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let options = match args::parse(args) {
        Ok(Request::Help) => {
            write!(out, "{}", args::USAGE).ok();
            return 0;
        }
        Ok(Request::Version) => {
            writeln!(out, "workmode {}", VERSION.trim()).ok();
            return 0;
        }
        Ok(Request::Run(options)) => options,
        Err(message) => {
            writeln!(err, "ERRO: {message}\n\n{}", args::USAGE).ok();
            return 1;
        }
    };
    // Com --json, o texto para pessoas é descartado e só o relatório vai para a saída.
    let mut quiet = std::io::sink();
    let text: &mut dyn Write = if options.json { &mut quiet } else { &mut *out };
    let report = execute(&options, open, confirm, text).unwrap_or_else(|message| {
        let mut report = Report::new(Outcome::Failed);
        report.error = Some(message);
        report
    });
    if options.json {
        writeln!(out, "{}", serde_json::to_string(&report).expect("relatório sempre vira JSON")).ok();
    } else if let Some(message) = &report.error {
        writeln!(err, "ERRO: {message}").ok();
    }
    report.result.code()
}

fn execute(options: &Options, open: Open, confirm: Confirm, out: &mut dyn Write) -> Result<Report, String> {
    let text = std::fs::read_to_string(&options.profile)
        .map_err(|e| format!("não foi possível ler o perfil {}: {e}", options.profile))?;
    let profile = Profile::parse(&text).map_err(|errors| format!("perfil inválido:\n{}", errors.join("\n")))?;
    let mut platform = open(&profile)?;
    let now = platform.query()?;

    let Some(command) = options.command else {
        let usage = platform.measure()?;
        show_status(out, &now, &profile, &usage);
        let notes = now.notes(&profile, &usage);
        for note in &notes {
            writeln!(out, "Atenção: {note}.").ok();
        }
        let mut report = Report::new(Outcome::Done);
        report.state = Some(now.state(&profile));
        report.snapshot = Some(now);
        report.usage = Some(usage);
        report.notes = notes;
        return Ok(report);
    };

    let plan = plan(command, &now, &profile).map_err(|refusal| refusal.to_string())?;
    let finish = |result, plan| {
        let mut report = Report::new(result);
        report.plan = Some(plan);
        Ok(report)
    };
    if plan.actions.is_empty() {
        writeln!(out, "Nada a fazer.").ok();
        return finish(Outcome::Nothing, plan);
    }
    show_plan(out, command, &now, &plan);
    if options.dry_run {
        writeln!(out, "Simulação: nada foi alterado.").ok();
        return finish(Outcome::Planned, plan);
    }
    if plan.needs_confirmation && !options.yes {
        match if options.json { None } else { confirm("Continuar?") } {
            None => {
                writeln!(out, "Falta confirmar: repita com --yes. Nada foi alterado.").ok();
                let mut report = Report::new(Outcome::NeedsConfirmation);
                report.snapshot = Some(now);
                report.plan = Some(plan);
                return Ok(report);
            }
            Some(false) => {
                writeln!(out, "Cancelado. Nada foi alterado.").ok();
                return finish(Outcome::Cancelled, plan);
            }
            Some(true) if platform.query()? != now => {
                writeln!(out, "O ambiente mudou desde a lista acima. Nada foi alterado; rode de novo.").ok();
                return finish(Outcome::Changed, plan);
            }
            Some(true) => {}
        }
    }

    // A medição é informativa: se falhar, não impede ligar nem desligar.
    let before = platform.measure().ok();
    for (done, action) in plan.actions.iter().enumerate() {
        writeln!(out, "-> {action}").ok();
        if let Err(reason) = platform.execute(action) {
            let mut report = Report::new(Outcome::Failed);
            report.error = Some(format!(
                "falha ao {action}: {reason}. As etapas seguintes não foram executadas; veja como ficou com o status. \
                 Repetir o comando é seguro"
            ));
            report.completed = Some(done);
            report.plan = Some(plan);
            return Ok(report);
        }
    }
    let mut report = Report::new(Outcome::Done);
    let terminated = plan.actions.iter().any(|action| matches!(action, Action::TerminateDistro { .. }));
    let after = if terminated {
        writeln!(out, "Distro encerrada. Esperando a memória voltar; pode levar 2 minutos.").ok();
        platform.measure_after_off()
    } else {
        platform.measure()
    };
    if let (Some(before), Ok(after)) = (before, after) {
        let gained = before.gained_mb(&after);
        writeln!(out, "Memória disponível: {gained:+} MB").ok();
        if terminated && after.vm_resident_mb > 0 {
            writeln!(out, "A VM do WSL ainda ocupa {} MB. Confira depois com o status.", after.vm_resident_mb).ok();
        }
        report.gained_mb = Some(gained);
        report.usage = Some(after);
    }
    report.completed = Some(plan.actions.len());
    report.plan = Some(plan);
    Ok(report)
}

fn show_status(out: &mut dyn Write, now: &Snapshot, profile: &Profile, usage: &Usage) {
    let state = match now.state(profile) {
        State::Off => "Desligado",
        State::On => "Ligado",
        State::Paused => "Pausado",
    };
    writeln!(out, "{state} | distro {}", profile.wsl.distro).ok();
    writeln!(out, "Memória: VM {} MB, disponível no sistema {} MB", usage.vm_resident_mb, usage.available_mb).ok();
    show_inventory(out, now);
}

fn show_inventory(out: &mut dyn Write, now: &Snapshot) {
    let containers: Vec<_> = now.containers.iter().map(|c| c.name.as_str()).collect();
    let sessions: Vec<_> = now.sessions.iter().map(|s| s.name.as_str()).collect();
    let models: Vec<_> = now.models.iter().map(String::as_str).collect();
    let distros: Vec<_> = now.other_distros.iter().map(String::as_str).collect();
    let lists = [("Contêineres", containers), ("Sessões", sessions), ("Modelos", models), ("Outras distros", distros)];
    for (title, items) in lists.iter().filter(|(_, items)| !items.is_empty()) {
        writeln!(out, "{title}: {}", items.join(", ")).ok();
    }
}

fn show_plan(out: &mut dyn Write, command: Command, now: &Snapshot, plan: &Plan) {
    if command == Command::Off {
        writeln!(out, "Aberto agora:").ok();
        show_inventory(out, now);
    }
    writeln!(out, "Será feito:").ok();
    for action in &plan.actions {
        writeln!(out, "  - {action}").ok();
    }
    for warning in &plan.warnings {
        writeln!(out, "Atenção: {warning}.").ok();
    }
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
