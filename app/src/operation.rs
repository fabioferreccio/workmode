//! Uma ação pedida pela pessoa, igual no menu e na janela de detalhes. As proteções são do ciclo do `core`.

use workmode_core::text::{self, Limit};
use workmode_core::{Command, Consent, Finish, Platform, Prepared, Profile};

/// Quem pediu a ação.
pub trait Asker {
    fn progress(&mut self, text: &str);
    /// Mostra o que será encerrado e espera. Só "Desligar" é `true`; Enter, Esc e fechar são "não".
    fn confirm(&mut self, lines: &[String]) -> bool;
}

/// Devolve o texto do resultado; `None` quando a pessoa desistiu.
pub fn run(
    command: Command,
    platform: &mut dyn Platform,
    profile: &Profile,
    limit: Limit,
    asker: &mut dyn Asker,
) -> Result<Option<String>, String> {
    let mut progress = |step: &str| asker.progress(&format!("{}: {step}", doing(command)));
    progress("consultando o ambiente");
    let prepared = Prepared::new(command, platform, profile)?;
    if prepared.is_nothing() {
        return Ok(Some(text::NOTHING.into()));
    }
    let mut consent = Consent::NotAsked;
    if prepared.plan.needs_confirmation {
        progress("esperando a sua resposta");
        if !asker.confirm(&text::plan(&prepared, limit)) {
            return Ok(None);
        }
        consent = Consent::Seen;
    }
    let mut progress = |step: workmode_core::Step| asker.progress(&format!("{}: {step}", doing(command)));
    match prepared.run(platform, consent, &mut progress)? {
        Finish::Changed => Err(text::CHANGED.into()),
        Finish::Failed { error, .. } => Err(format!("Não terminou: {error}.")),
        Finish::Done { memory } => {
            let mut lines = vec![done(command).to_string()];
            lines.extend(text::left_open(&prepared));
            // Avisos do que não estava na pergunta: o "pause" não pergunta nada
            if consent == Consent::NotAsked {
                lines.extend(text::warnings(&prepared, limit));
            }
            lines.extend(memory.iter().flat_map(text::memory));
            Ok(Some(lines.join("\n")))
        }
    }
}

fn doing(command: Command) -> &'static str {
    match command {
        Command::On => "Ligando",
        Command::Pause => "Pausando",
        Command::Off => "Desligando",
    }
}

fn done(command: Command) -> &'static str {
    match command {
        Command::On => "Ambiente ligado.",
        Command::Pause => "Ambiente pausado.",
        Command::Off => "Ambiente desligado.",
    }
}
