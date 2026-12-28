use crate::args::{self, Options, Request};
use serde::Serialize;
use std::io::Write;
use workmode_core::text::{self, Limit};
use workmode_core::{Consent, Finish, Plan, Platform, Prepared, Profile, Snapshot, State, Step, Usage};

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
    let mut say = |lines: Vec<String>| lines.iter().for_each(|line| _ = writeln!(out, "{line}"));

    let Some(command) = options.command else {
        let now = platform.query()?;
        let usage = platform.measure()?;
        say(text::status(&now, &profile, &usage, Limit::NONE));
        let mut report = Report::new(Outcome::Done);
        report.state = Some(now.state(&profile));
        report.notes = now.notes(&profile, &usage);
        report.snapshot = Some(now);
        report.usage = Some(usage);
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
            if let Some(memory) = memory {
                say(text::memory(&memory));
                report.gained_mb = Some(memory.gained_mb);
                report.usage = Some(memory.usage);
            }
            Ok(report)
        }
    }
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
