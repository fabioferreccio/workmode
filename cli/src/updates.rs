//! `workmode check-update`: a versão instalada, o que mudou nela e se há uma mais nova. Não baixa nem instala nada.

use crate::app::{Outcome, Report};
use crate::prepare::Desk;
use std::io::Write;
use workmode_core::updates;
use workmode_platform::settings;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Mesmo que a opção esteja desligada nas configurações.
    pub prereleases: bool,
    pub json: bool,
}

/// O que já se sabe sem internet aparece mesmo que a consulta falhe.
pub(crate) fn run(options: &Options, desk: &dyn Desk, out: &mut dyn Write) -> Report {
    let mut say = |line: &str| _ = writeln!(out, "{line}");
    let installed = updates::installed();
    say(&format!("Versão instalada: {}", installed.version));
    installed.notes.lines().iter().for_each(|line| say(&format!("  {line}")));
    say("");
    let saved = desk.settings().is_ok_and(|file| settings::read(&file).prereleases);
    let mut report = Report::new(Outcome::Done);
    match updates::check(desk.releases().as_ref(), options.prereleases || saved) {
        Ok(update) => {
            say(&update.summary());
            if let Some(release) = &update.available {
                release.notes.lines().iter().for_each(|line| say(&format!("  {line}")));
                say(&format!("Para baixar: {}", release.page));
            }
            report.update = Some(update);
        }
        Err(error) => {
            report.result = Outcome::Failed;
            report.error = Some(error);
        }
    }
    report.installed = Some(installed);
    report
}
