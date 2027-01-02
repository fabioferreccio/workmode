//! Os textos sobre o ambiente, iguais na CLI e na bandeja. Uma linha por item, sem quebra no fim.

use crate::environment::cycle::{Memory, Prepared};
use crate::environment::plan::count;
use crate::memory::reclaim::{Outcome, Reclaimed, Status, Step};
use crate::preparation::setup::{End, Found, Item, Report, shown};
use crate::projects::{GitState, Head, Project, Projects};
use crate::{Action, Command, Compacted, Disk, Distro, Heavy, Profile, Ranking, Snapshot, State, Usage, Vram};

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
    let place = if now.distro == Distro::Native { "Linux".into() } else { format!("distro {}", profile.distro()) };
    let used = match usage.containers_mb {
        Some(containers) => format!("contêineres {containers} MB"),
        None => format!("VM {} MB", usage.vm_resident_mb),
    };
    let mut lines = vec![
        format!("{} | {place}", state(now.state(profile))),
        format!("Memória: {used}, disponível no sistema {} MB", usage.available_mb),
    ];
    lines.extend(inventory(now, limit));
    lines.extend(now.notes(profile, usage).iter().map(|note| attention(note)));
    lines
}

/// Quem mais ocupa memória. Só nomes de programa e de contêiner.
pub fn ranking(ranking: &Ranking, native: bool) -> Vec<String> {
    let mut lines = vec![];
    let mut add = |title: &str, items: &[Heavy]| {
        if !items.is_empty() {
            lines.push(format!("Maior consumo de memória {title}:"));
            lines.extend(items.iter().map(|heavy| format!("  {:>6} MB  {}", heavy.mb, heavy.name)));
        }
    };
    add("no ambiente", &ranking.environment);
    add(if native { "no resto do computador" } else { "no Windows, fora do WSL" }, &ranking.computer);
    lines.extend(ranking.cache_mb.map(|mb| format!("Cache do Linux que pode ser liberado: cerca de {mb} MB")));
    lines.extend(ranking.problems.iter().map(|problem| attention(problem)));
    lines
}

/// Os projetos, por área, com o que pede atenção primeiro.
pub fn projects(all: &Projects) -> Vec<String> {
    let list = &all.projects;
    if list.is_empty() {
        return vec!["Nenhum repositório Git em ~/projetos.".into()];
    }
    let head = |project: &Project| match &project.state {
        GitState::Read { head: Head::Branch(name), .. } => name.clone(),
        GitState::Read { head: Head::Commit(id), .. } => format!("commit solto {id}"),
        GitState::Unreadable { .. } => "-".into(),
    };
    let widest = |text: &dyn Fn(&Project) -> usize| list.iter().map(text).max().unwrap_or_default().min(40);
    let (names, heads) = (widest(&|p| p.name.chars().count()), widest(&|p| head(p).chars().count()));
    let mut lines = vec![];
    for (index, project) in list.iter().enumerate() {
        if index == 0 || list[index - 1].area != project.area {
            lines.push(if project.area.is_empty() { "Fora das áreas:".into() } else { format!("{}:", project.area) });
        }
        lines.push(format!("  {:names$}  {:heads$}  {}", project.name, head(project), git_state(&project.state)));
    }
    if !all.lazygit {
        lines.push(attention("o lazygit não está instalado no ambiente"));
    }
    lines
}

pub fn git_state(state: &GitState) -> String {
    let changes = match state {
        GitState::Read { changes, .. } if changes.any() => changes,
        GitState::Read { .. } => return "sem alterações".into(),
        GitState::Unreadable { reason } => return format!("não foi possível ler: {reason}"),
    };
    let some = |number, one: &str, many: &str| match number {
        0 => None,
        1 => Some(format!("1 {one}")),
        _ => Some(format!("{number} {many}")),
    };
    let parts = [
        some(changes.conflicts, "em conflito", "em conflito"),
        some(changes.staged, "preparado", "preparados"),
        some(changes.modified, "alterado", "alterados"),
        some(changes.untracked, "novo", "novos"),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

/// "42,8 GB"; abaixo de 1 GB, em MB.
pub fn size(megabytes: u64) -> String {
    if megabytes < 1000 {
        return format!("{megabytes} MB");
    }
    format!("{:.1} GB", megabytes as f64 / 1024.0).replace('.', ",")
}

pub fn disk(disk: &Disk) -> String {
    format!("Disco do WSL (.vhdx): {} em {}, com {} livres", size(disk.mb), disk.drive, size(disk.free_mb))
}

pub fn compacted(result: &Compacted) -> String {
    let freed = match result.freed_mb() {
        0 => "não havia espaço para devolver".into(),
        mb => format!("{} devolvidos a {}", size(mb), result.after.drive),
    };
    format!("Disco do WSL: {} -> {} ({freed}).", size(result.before.mb), size(result.after.mb))
}

/// Sem placa NVIDIA não há o que dizer.
pub fn vram(vram: &Vram) -> Vec<String> {
    let mut lines: Vec<_> = vram
        .gpus
        .iter()
        .map(|gpu| format!("GPU: {}, {} MB em uso de {} MB", gpu.name, gpu.used_mb, gpu.total_mb))
        .collect();
    if vram.recoverable_mb > 0 {
        lines
            .push(format!("Memória de vídeo que volta ao descarregar os modelos: cerca de {} MB", vram.recoverable_mb));
    }
    lines.extend(
        vram.problem.iter().map(|problem| attention(&format!("não foi possível ver a memória de vídeo: {problem}"))),
    );
    lines
}

/// Aparece antes e depois de liberar: enxugar não é o mesmo que ter a memória de volta.
pub const TRIM_NOTE: &str = "No Windows, as páginas paradas dos aplicativos vão para a espera ou para o arquivo de paginação e voltam quando eles \
    as usam: por alguns instantes, eles podem ficar mais lentos. Já a memória do cache do Linux e dos modelos volta a ficar livre de fato.";
pub const CACHE_NOTE: &str = "No Linux, o cache já conta como memória disponível: liberá-lo quase não muda esse número. O que volta de fato é a \
    memória dos modelos.";

/// O mesmo, em uma linha, para ficar ao lado do botão.
pub fn reclaim_hint(native: bool) -> &'static str {
    if native {
        "Liberar não fecha nada: descarrega os modelos e, se a sua conta puder, libera o cache do Linux."
    } else {
        "Liberar não fecha nada. A parte dos aplicativos do Windows volta quando eles a usarem."
    }
}

pub fn reclaim_note(native: bool) -> &'static str {
    if native { CACHE_NOTE } else { TRIM_NOTE }
}

pub fn reclaim_plan(steps: &[Step], native: bool) -> Vec<String> {
    let mut lines = vec!["Será feito:".to_string()];
    lines.extend(steps.iter().map(|step| format!("  - {step}")));
    lines.push("Nenhum terminal, editor, agente, contêiner ou aplicativo é fechado.".into());
    lines.push(reclaim_note(native).into());
    lines
}

/// O que aconteceu em cada etapa, sem os números da memória.
pub fn reclaim_steps(result: &Reclaimed) -> Vec<String> {
    let line = |outcome: &Outcome| match (&outcome.reason, outcome.status) {
        (Some(reason), Status::Skipped) => format!("Não foi feito: {}. Motivo: {reason}.", outcome.step),
        (Some(reason), _) => format!("Falha ao {}: {reason}.", outcome.step),
        (None, _) => match (&outcome.step, outcome.apps) {
            (Step::UnloadModel { name }, _) => format!("Modelo descarregado: {name}."),
            (Step::DropCaches, _) => "Cache do Linux liberado.".into(),
            (Step::TrimApps, Some(0)) => "Nenhum aplicativo precisou ser enxugado.".into(),
            (Step::TrimApps, apps) => {
                format!("{}.", count(apps.unwrap_or(0), "aplicativo enxugado", "aplicativos enxugados"))
            }
        },
    };
    result.steps.iter().map(line).collect()
}

pub fn reclaimed(result: &Reclaimed, native: bool) -> Vec<String> {
    let mut lines = vec![];
    if let Some((before, after)) = result.before.zip(result.after) {
        let mut add = |title: &str, before: u64, after: u64| {
            lines.push(format!("{title}: {before} MB -> {after} MB ({:+} MB)", after as i64 - before as i64));
        };
        if before.vm_resident_mb > 0 {
            add("Memória da VM", before.vm_resident_mb, after.vm_resident_mb);
        }
        add("Memória livre no PC", before.available_mb, after.available_mb);
        if let Some((before, after)) = result.vram_before_mb.zip(result.vram_after_mb) {
            add("Memória de vídeo em uso", before, after);
        }
    } else {
        lines.push("Não foi possível medir a memória antes e depois.".into());
    }
    lines.extend(reclaim_steps(result));
    lines.push(reclaim_note(native).into());
    lines
}

pub fn inventory(now: &Snapshot, limit: Limit) -> Vec<String> {
    let containers: Vec<_> = now.containers.iter().map(|c| c.name.as_str()).collect();
    let sessions: Vec<_> = now.sessions.iter().map(|s| s.name.as_str()).collect();
    let services: Vec<_> = now.services.iter().map(String::as_str).collect();
    let models: Vec<_> = now.models.iter().map(String::as_str).collect();
    let distros: Vec<_> = now.other_distros.iter().map(String::as_str).collect();
    let lists = [
        ("Contêineres", containers),
        ("Sessões", sessions),
        ("Serviços da conta", services),
        ("Modelos", models),
        ("Outras distros", distros),
    ];
    lists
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

/// No Linux, "desligar" para menos do que o nome sugere: diz o que parou e o que ficou. No Windows não há o que dizer.
pub fn left_open(prepared: &Prepared) -> Option<String> {
    if prepared.command != Command::Off || prepared.now.distro != Distro::Native {
        return None;
    }
    let total = |kind: fn(&Action) -> bool| prepared.plan.actions.iter().filter(|action| kind(action)).count();
    let containers = total(|action| matches!(action, Action::StopContainer { .. }));
    let services = total(|action| matches!(action, Action::StopService { .. }));
    let what = match (containers, services) {
        (0, 0) => "Nenhum contêiner nem serviço do perfil estava rodando".into(),
        (_, 0) => format!("Parou {} do perfil", count(containers, "contêiner", "contêineres")),
        (0, _) => format!("Parou {} do perfil", count(services, "serviço da conta", "serviços da conta")),
        _ => format!(
            "Parou {} e {} do perfil",
            count(containers, "contêiner", "contêineres"),
            count(services, "serviço da conta", "serviços da conta")
        ),
    };
    Some(format!("{what}. O computador, os terminais, os editores, os agentes e o Docker continuam ligados."))
}

pub fn memory(memory: &Memory) -> Vec<String> {
    let mut lines = vec![format!("Memória disponível: {:+} MB", memory.gained_mb)];
    lines.extend(memory.vram_freed_mb.map(|mb| format!("Memória de vídeo que voltou: {mb} MB")));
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

/// O que o setup encontrou: primeiro o que falta, com o que seria feito; no fim, o que já está certo.
pub fn found(report: &Report) -> Vec<String> {
    let (mut lines, all) = (vec![], shown(&report.items));
    for (state, title) in [
        (Found::Absent, "Falta:"),
        (Found::Different, "Diferente do perfil (só muda se você escolher):"),
        (Found::Failed, "Com problema:"),
    ] {
        let items: Vec<_> = all.iter().filter(|item| item.state == state).collect();
        if !items.is_empty() {
            lines.push(title.into());
            for item in items {
                lines.push(format!("  - {}", setup_item(item)));
                lines.extend(item.changes.iter().map(|change| format!("      {change}")));
            }
        }
    }
    let ready: Vec<_> = all.iter().filter(|item| item.state == Found::Ok).map(|item| &*item.name).collect();
    if !ready.is_empty() {
        lines.push(format!("Já está certo, e fica como está: {}", ready.join(", ")));
    }
    lines
}

pub fn setup_item(item: &Item) -> String {
    let name = if item.title.is_empty() { item.name.clone() } else { format!("{} ({})", item.title, item.name) };
    if item.detail.is_empty() { name } else { format!("{name}: {}", item.detail) }
}

/// Como a preparação terminou.
pub fn setup_end(end: &End) -> Vec<String> {
    let list = |title: &str, left: &[Item]| {
        let items = shown(left).into_iter().map(|item| format!("  - {}", setup_item(&item)));
        if left.is_empty() { vec![] } else { std::iter::once(title.to_string()).chain(items).collect() }
    };
    match end {
        End::Cancelled => vec!["Cancelado. Nada ficou agendado; o que já tinha sido instalado continua.".into()],
        End::Ready { left } => {
            let mut lines = vec!["O computador está pronto.".to_string()];
            lines.extend(list("Ficou como estava ou ainda falta:", left));
            lines
        }
        End::Restart { not_scheduled: None } => vec![
            "Falta reiniciar o Windows. Salve o que estiver aberto e reinicie pelo Menu Iniciar.".into(),
            "Quando você entrar de novo nesta conta, a preparação continua daqui.".into(),
        ],
        End::Restart { not_scheduled: Some(reason) } => vec![
            "Falta reiniciar o Windows. Salve o que estiver aberto e reinicie pelo Menu Iniciar.".into(),
            format!(
                "Não foi possível agendar a continuação ({reason}): depois de reiniciar, abra a preparação de novo."
            ),
        ],
        End::Stuck { why, left } => {
            let mut lines = vec![why.clone()];
            lines.extend(list("Ainda falta:", left));
            lines.push("Nada ficou agendado. Repetir é seguro: o que já foi feito não é refeito.".into());
            lines
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Container, Plan, plan as make_plan};

    fn prepared(containers: usize) -> Prepared {
        let now = Snapshot {
            distro: Distro::Running,
            held: true,
            inside_distro: false,
            other_distros: vec![],
            containers: (1..=containers).map(|i| Container { name: format!("c{i}"), compose_file: None }).collect(),
            sessions: vec![],
            services: vec![],
            models: vec![],
            server: None,
        };
        let plan = make_plan(Command::Off, &now, &Profile::example()).unwrap();
        Prepared { command: Command::Off, now, plan }
    }

    #[test]
    fn no_linux_o_texto_nao_fala_em_vm_nem_distro_e_diz_o_que_ficou() {
        let mut profile = Profile::example();
        (profile.wsl, profile.lifecycle.compose_files) = (None, vec!["/a.yaml".into()]);
        let mut now = prepared(1).now;
        now.distro = Distro::Native;
        now.containers.push(Container { name: "db".into(), compose_file: Some("/a.yaml".into()) });
        let usage = Usage { available_mb: 9000, containers_mb: Some(300), ..Usage::default() };
        let text = status(&now, &profile, &usage, Limit::NONE).join("\n");
        assert!(
            text.starts_with("Ligado | Linux\nMemória: contêineres 300 MB, disponível no sistema 9000 MB\n"),
            "{text}"
        );
        assert!(!text.contains("VM") && !text.contains("distro"), "{text}");

        let of = |command| Prepared { command, plan: make_plan(command, &now, &profile).unwrap(), now: now.clone() };
        assert!(left_open(&of(Command::Off)).unwrap().starts_with("Parou 1 contêiner do perfil."));
        let nothing = Prepared { plan: Plan { actions: vec![], ..of(Command::Off).plan }, ..of(Command::Off) };
        assert!(left_open(&nothing).unwrap().starts_with("Nenhum contêiner nem serviço do perfil estava rodando."));
        assert_eq!((left_open(&of(Command::Pause)), left_open(&prepared(1))), (None, None));
        now.services = vec!["x.service".into(), "y.service".into()];
        let of = Prepared { command: Command::Off, plan: make_plan(Command::Off, &now, &profile).unwrap(), now };
        assert!(left_open(&of).unwrap().starts_with("Parou 1 contêiner e 2 serviços da conta do perfil."));
        assert!(plan(&of, Limit::NONE).contains(&"Serviços da conta: x.service, y.service".to_string()));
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
