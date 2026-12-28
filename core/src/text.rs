//! Os textos sobre o ambiente, iguais na CLI e na bandeja. Uma linha por item, sem quebra no fim.

use crate::cycle::{Memory, Prepared};
use crate::{Command, Profile, Snapshot, State, Usage};

pub const NOTHING: &str = "Nada a fazer.";
pub const CHANGED: &str = "O ambiente mudou desde a lista acima. Nada foi alterado; rode de novo.";

/// Quantos itens mostrar de cada lista. O que ficar de fora é sempre contado, nunca cortado em silêncio.
#[derive(Debug, Clone, Copy)]
pub struct Limit(pub usize);

impl Limit {
    pub const NONE: Self = Self(usize::MAX);
}

pub fn state(state: State) -> &'static str {
    match state {
        State::Off => "Desligado",
        State::On => "Ligado",
        State::Paused => "Pausado",
    }
}

pub fn status(now: &Snapshot, profile: &Profile, usage: &Usage, limit: Limit) -> Vec<String> {
    let mut lines = vec![
        format!("{} | distro {}", state(now.state(profile)), profile.wsl.distro),
        format!("Memória: VM {} MB, disponível no sistema {} MB", usage.vm_resident_mb, usage.available_mb),
    ];
    lines.extend(inventory(now, limit));
    lines.extend(now.notes(profile, usage).iter().map(|note| attention(note)));
    lines
}

pub fn inventory(now: &Snapshot, limit: Limit) -> Vec<String> {
    let containers: Vec<_> = now.containers.iter().map(|c| c.name.as_str()).collect();
    let sessions: Vec<_> = now.sessions.iter().map(|s| s.name.as_str()).collect();
    let models: Vec<_> = now.models.iter().map(String::as_str).collect();
    let distros: Vec<_> = now.other_distros.iter().map(String::as_str).collect();
    [("Contêineres", containers), ("Sessões", sessions), ("Modelos", models), ("Outras distros", distros)]
        .into_iter()
        .filter(|(_, items)| !items.is_empty())
        .map(|(title, items)| {
            let hidden = items.len().saturating_sub(limit.0);
            let shown = items[..items.len() - hidden].join(", ");
            let rest = if hidden > 0 { format!(" e mais {hidden}{SEE_ALL}") } else { String::new() };
            format!("{title}: {shown}{rest}")
        })
        .collect()
}

/// O que será feito e o que isso fecha. É o texto que a pessoa lê antes de confirmar.
pub fn plan(prepared: &Prepared, limit: Limit) -> Vec<String> {
    let mut lines = Vec::new();
    if prepared.command == Command::Off {
        lines.push("Aberto agora:".into());
        lines.extend(inventory(&prepared.now, limit));
    }
    lines.push("Será feito:".into());
    let actions = &prepared.plan.actions;
    // A última ação do "off" é encerrar a distro: se a lista for cortada, ela continua à vista
    let hidden = actions.len().saturating_sub(limit.0);
    let first = actions.len() - hidden;
    for (i, action) in actions.iter().enumerate() {
        if hidden > 0 && i == first - 1 {
            lines.push(format!("  - e mais {hidden} etapas{SEE_ALL}"));
        }
        if i < first - 1 || i == actions.len() - 1 || hidden == 0 {
            lines.push(format!("  - {action}"));
        }
    }
    lines.extend(warnings(prepared, limit));
    lines
}

/// Os avisos gerais vêm no fim da lista do plano; os de cada contêiner, no começo. Se não couber, somem os primeiros.
pub fn warnings(prepared: &Prepared, limit: Limit) -> Vec<String> {
    let warnings = &prepared.plan.warnings;
    let hidden = warnings.len().saturating_sub(limit.0);
    let mut lines = Vec::new();
    if hidden > 0 {
        lines.push(format!("Atenção: mais {hidden} avisos sobre contêineres{SEE_ALL}."));
    }
    lines.extend(warnings[hidden..].iter().map(|warning| attention(warning)));
    lines
}

pub fn memory(memory: &Memory) -> Vec<String> {
    let mut lines = vec![format!("Memória disponível: {:+} MB", memory.gained_mb)];
    if memory.vm_still_on {
        let vm = memory.usage.vm_resident_mb;
        lines.push(format!("A VM do WSL ainda ocupa {vm} MB. Confira depois com o status."));
    }
    lines
}

const SEE_ALL: &str = " (lista completa no \"workmode status\")";

fn attention(text: &str) -> String {
    format!("Atenção: {text}.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Action, Container, Distro, plan as make_plan};

    fn prepared(containers: usize) -> Prepared {
        let now = Snapshot {
            distro: Distro::Running,
            held: true,
            inside_distro: false,
            other_distros: vec![],
            containers: (1..=containers).map(|i| Container { name: format!("c{i}"), compose_file: None }).collect(),
            sessions: vec![],
            models: vec![],
        };
        let plan = make_plan(Command::Off, &now, &Profile::example()).unwrap();
        Prepared { command: Command::Off, now, plan }
    }

    #[test]
    fn lista_que_cabe_aparece_inteira() {
        let lines = plan(&prepared(3), Limit(4));
        assert!(!lines.join("\n").contains("e mais"), "{lines:?}");
        assert_eq!(lines, plan(&prepared(3), Limit::NONE));
    }
    #[test]
    fn lista_cortada_conta_o_que_falta_e_mantem_o_mais_importante() {
        let all = prepared(30);
        let text = plan(&all, Limit(5)).join("\n");
        assert!(text.contains("Contêineres: c1, c2, c3, c4, c5 e mais 25 (lista completa"), "{text}");
        assert!(text.contains("e mais 26 etapas") && text.contains("mais 26 avisos"), "{text}");
        assert_eq!(text.matches("  - parar").count() + 1 + 26, all.plan.actions.len());
        assert!(text.contains("encerrar a distro Ubuntu") && text.contains("inclusive uso pessoal"), "{text}");
        assert!(matches!(all.plan.actions.last(), Some(Action::TerminateDistro { .. })));
    }
}
