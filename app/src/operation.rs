//! Uma ação pedida pela pessoa, igual no menu e na janela de detalhes. As proteções são do ciclo do `core`.

use workmode_core::automation::routine::Act;
use workmode_core::text::{self, Limit};
use workmode_core::{Command, Consent, Finish, Platform, Prepared, Profile};

/// Quem pediu a ação.
pub trait Asker {
    fn progress(&mut self, text: &str);
    /// Mostra o que será encerrado e espera. Só "Desligar" é `true`; Enter, Esc e fechar são "não".
    fn confirm(&mut self, prepared: &Prepared, lines: &[String]) -> bool;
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
        if !asker.confirm(&prepared, &text::plan(&prepared, limit)) {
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

/// Pedida pela automação, sem ninguém para responder. Devolve o que foi feito; `None` se não havia nada a fazer.
/// Desligar com uma sessão aberta vira pausa, a menos que a pessoa tenha permitido.
pub fn alone(
    act: Act,
    with_sessions: bool,
    platform: &mut dyn Platform,
    profile: &Profile,
    limit: Limit,
    progress: &mut dyn FnMut(&str),
) -> Result<Option<String>, String> {
    let pause = act == Act::Pause || (!with_sessions && !platform.query()?.sessions.is_empty());
    let command = if pause { Command::Pause } else { Command::Off };
    let mut alone = Alone { with_sessions, progress };
    let text = run(command, platform, profile, limit, &mut alone)?;
    Ok(text.filter(|text| text != text::NOTHING).map(|text| match (act, pause) {
        (Act::Off, true) => format!("{text}\nNão foi desligado porque há sessões abertas."),
        _ => text,
    }))
}

struct Alone<'a> {
    with_sessions: bool,
    progress: &'a mut dyn FnMut(&str),
}

impl Asker for Alone<'_> {
    fn progress(&mut self, text: &str) {
        (self.progress)(text);
    }
    /// O ciclo confere, com a trava, se nada mudou desde a lista: um terminal aberto agora cancela o desligamento.
    fn confirm(&mut self, prepared: &Prepared, _: &[String]) -> bool {
        self.with_sessions || prepared.now.sessions.is_empty()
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
