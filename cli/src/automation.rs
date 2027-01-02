//! `workmode automation`: mostra e muda quando a bandeja pausa ou desliga sozinha. Só grava a preferência; quem age é a bandeja.

use crate::app::{Outcome, Report};
use crate::prepare::Desk;
use std::io::Write;
use workmode_core::automation::routine::{Act, Automation, Days};
use workmode_platform::settings;

/// As opções, cada uma com um valor.
pub const KEYS: [&str; 6] = ["idle", "idle-action", "daily", "daily-action", "days", "off-with-sessions"];

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Na ordem em que vieram.
    pub changes: Vec<(String, String)>,
    pub json: bool,
    pub dry_run: bool,
}

pub(crate) fn run(options: &Options, desk: &dyn Desk, out: &mut dyn Write) -> Result<Report, String> {
    let file = desk.settings()?;
    let mut rules = settings::read(&file).automation;
    for (key, value) in &options.changes {
        change(&mut rules, key, value)?;
    }
    rules.check()?;
    let mut say = |line: &str| _ = writeln!(out, "{line}");
    rules.lines().iter().for_each(|line| say(line));
    let result = match () {
        () if options.changes.is_empty() => Outcome::Nothing,
        () if options.dry_run => {
            say("Simulação: nada foi alterado.");
            Outcome::Planned
        }
        () => {
            settings::save_automation(&file, &rules)?;
            say("Preferência gravada.");
            Outcome::Done
        }
    };
    if rules.summary().is_some() {
        say("Só vale com a bandeja do Workmode aberta.");
    }
    let mut report = Report::new(result);
    report.automation = Some(rules);
    Ok(report)
}

fn change(rules: &mut Automation, key: &str, value: &str) -> Result<(), String> {
    let act = || match value {
        "pause" => Ok(Act::Pause),
        "off" => Ok(Act::Off),
        _ => Err(format!("--{key} é pause ou off, não {value}")),
    };
    match key {
        "idle" if value == "off" => rules.idle.on = false,
        "idle" => {
            rules.idle.minutes =
                value.parse().map_err(|_| format!("--idle é um número de minutos ou off, não {value}"))?;
            rules.idle.on = true;
        }
        "idle-action" => rules.idle.act = act()?,
        "daily" if value == "off" => rules.daily.on = false,
        "daily" => {
            rules.daily.time = value.into();
            rules.daily.on = true;
        }
        "daily-action" => rules.daily.act = act()?,
        "days" => {
            rules.daily.days = match value {
                "weekdays" => Days::Weekdays,
                "all" => Days::All,
                _ => return Err(format!("--days é weekdays ou all, não {value}")),
            }
        }
        "off-with-sessions" => {
            rules.off_with_sessions = match value {
                "yes" => true,
                "no" => false,
                _ => return Err(format!("--off-with-sessions é yes ou no, não {value}")),
            }
        }
        _ => return Err(format!("opção desconhecida: --{key}")),
    }
    Ok(())
}
