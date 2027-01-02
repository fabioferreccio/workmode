//! `init` cria o perfil; `setup` prepara o computador com ele. As perguntas e a ordem das etapas vêm do `core/`.

use crate::app::{Open, Outcome, Report, on};
use crate::args::Prepare;
use std::io::Write;
use std::path::{Path, PathBuf};
use workmode_core::preparation::draft::{self, Answers, Computer, Kind, Question, System};
use workmode_core::preparation::setup::{self, ELEVATED, End, Found, Host, Talk};
use workmode_core::{Mode, Profile, Releases, text};

/// O computador e a pessoa na frente dele.
pub trait Desk {
    /// O motivo de não dar para preparar este sistema.
    fn supported(&self) -> Result<(), String>;
    fn computer(&self) -> Result<Computer, String>;
    fn default_profile(&self) -> Result<PathBuf, String>;
    /// Onde a bandeja guarda as preferências.
    fn settings(&self) -> Result<PathBuf, String>;
    /// As versões publicadas.
    fn releases(&self) -> Box<dyn Releases>;
    /// `own_terminal`: o texto do setup não pode sair na saída atual.
    fn host(&self, path: &Path, profile: &Profile, own_terminal: bool) -> Result<Box<dyn Host>, String>;
    /// Uma linha digitada. `None` quando não há terminal para perguntar.
    fn ask(&mut self, question: &str) -> Option<String>;
}

pub struct Real;

impl Desk for Real {
    fn supported(&self) -> Result<(), String> {
        workmode_platform::supported()
    }
    fn computer(&self) -> Result<Computer, String> {
        workmode_platform::computer()
    }
    fn default_profile(&self) -> Result<PathBuf, String> {
        workmode_platform::default_profile()
    }
    fn settings(&self) -> Result<PathBuf, String> {
        workmode_platform::settings::file()
    }
    fn releases(&self) -> Box<dyn Releases> {
        workmode_platform::releases()
    }
    fn host(&self, path: &Path, profile: &Profile, own_terminal: bool) -> Result<Box<dyn Host>, String> {
        workmode_platform::setup(path, profile, workmode_platform::Door::Terminal { own_terminal })
    }
    fn ask(&mut self, question: &str) -> Option<String> {
        use std::io::{IsTerminal, stdin, stdout};
        if !stdin().is_terminal() || !stdout().is_terminal() {
            return None;
        }
        print!("{question} ");
        stdout().flush().ok()?;
        let mut answer = String::new();
        // Fim da entrada (Ctrl+D ou Ctrl+Z) é desistir, não aceitar o padrão
        (stdin().read_line(&mut answer).ok()? > 0).then(|| answer.trim().to_string())
    }
}

const WITHOUT_TERMINAL: &str = "Falta confirmar: repita com --yes. Nada foi alterado.";
const GAVE_UP: &str = "Cancelado. Nada foi alterado.";

pub(crate) fn run(options: &Prepare, desk: &mut dyn Desk, open: Open, out: &mut dyn Write) -> Result<Report, String> {
    desk.supported()?;
    if options.init {
        return init(options, desk, out).map(|(report, _)| report);
    }
    let path = match &options.profile {
        Some(path) => path.into(),
        None => desk.default_profile()?,
    };
    // Sem perfil, o `setup` começa pelas perguntas. Um caminho digitado errado, não: é erro
    if !path.exists() && options.profile.is_none() {
        if options.dry_run || options.json || options.yes {
            return Err("ainda não há perfil; crie um com \"workmode init\" ou aponte o seu com --profile".into());
        }
        writeln!(out, "Ainda não há perfil. Responda para criar um; Enter aceita o que está entre colchetes.\n").ok();
        let (report, saved) = init(options, desk, out)?;
        if saved.is_none() {
            return Ok(report);
        }
    }
    setup(options, &path, desk, open, out)
}

fn init(options: &Prepare, desk: &mut dyn Desk, out: &mut dyn Write) -> Result<(Report, Option<PathBuf>), String> {
    let path = match &options.profile {
        Some(path) => path.into(),
        None => desk.default_profile()?,
    };
    if path.exists() && !options.dry_run {
        return Err(format!(
            "o perfil {} já existe e não foi trocado. Use-o com \"workmode setup\" ou escolha outro nome com --profile",
            path.display()
        ));
    }
    let computer = desk.computer()?;
    let ask = !(options.yes || options.json || options.dry_run);
    let cancelled = |out: &mut dyn Write| {
        writeln!(out, "{GAVE_UP}").ok();
        Ok((Report::new(Outcome::Cancelled), None))
    };
    let mode = match (options.mode, computer.system) {
        (Some(Mode::Secondary), System::Linux) => return Err("--mode secondary só existe no Windows".into()),
        (Some(mode), _) => mode,
        (None, System::Windows) if ask => {
            let question = "Esta é a conta principal, a que administra o computador? [S/n]";
            match yes_or_no(desk, question, true, out) {
                Reply::NoTerminal => return Ok(needs_terminal(out)),
                Reply::GaveUp => return cancelled(out),
                Reply::Answer(primary) => {
                    if primary {
                        Mode::Primary
                    } else {
                        Mode::Secondary
                    }
                }
            }
        }
        (None, _) => Mode::Primary,
    };
    let mut answers = options.answers.clone();
    // Erro em uma opção digitada aparece antes das perguntas
    draft::draft(&computer, mode, &answers).map_err(|errors| errors.join("\n"))?;
    if ask {
        for question in draft::questions(&computer, mode) {
            if answers.contains_key(question.key) {
                continue;
            }
            match interview(&question, desk, out, |answer| {
                draft::draft(&computer, mode, &Answers::from([(question.key.into(), answer.into())]))
            }) {
                Reply::NoTerminal => return Ok(needs_terminal(out)),
                Reply::GaveUp => return cancelled(out),
                Reply::Answer(answer) => _ = answers.insert(question.key.into(), answer),
            }
        }
    }
    let text = draft::draft(&computer, mode, &answers).map_err(|errors| errors.join("\n"))?;
    if options.dry_run {
        write!(out, "{text}").ok();
        writeln!(out, "Simulação: nada foi gravado. Iria para {}", path.display()).ok();
        let mut report = Report::new(Outcome::Planned);
        report.draft = serde_json::from_str(&text).ok();
        report.profile = Some(path.display().to_string());
        return Ok((report, None));
    }
    if !options.yes {
        if options.json {
            return Ok((Report::new(Outcome::NeedsConfirmation), None));
        }
        match yes_or_no(desk, &format!("Gravar o perfil em {}? [S/n]", path.display()), true, out) {
            Reply::NoTerminal => return Ok(needs_terminal(out)),
            Reply::Answer(true) => {}
            _ => return cancelled(out),
        }
    }
    workmode_platform::save_profile(&path, &text)?;
    writeln!(out, "Perfil gravado em {}", path.display()).ok();
    if options.init {
        let option =
            if options.profile.is_some() { format!(" --profile \"{}\"", path.display()) } else { String::new() };
        writeln!(out, "Para preparar o computador: workmode setup{option}").ok();
    }
    let mut report = Report::new(Outcome::Done);
    report.profile = Some(path.display().to_string());
    Ok((report, Some(path)))
}

enum Reply<T> {
    NoTerminal,
    GaveUp,
    Answer(T),
}

fn needs_terminal(out: &mut dyn Write) -> (Report, Option<PathBuf>) {
    writeln!(out, "{WITHOUT_TERMINAL}").ok();
    (Report::new(Outcome::NeedsConfirmation), None)
}

/// Repete até a resposta servir. O terminal pode fechar no meio: aí é desistir.
fn interview(
    question: &Question,
    desk: &mut dyn Desk,
    out: &mut dyn Write,
    check: impl Fn(&str) -> Result<String, Vec<String>>,
) -> Reply<String> {
    writeln!(out, "\n{}", question.label).ok();
    writeln!(out, "  {}", question.help).ok();
    let options = if question.kind == Kind::YesNo { "sim/não, " } else { "" };
    let default = if question.default.is_empty() { "vazio" } else { &question.default };
    loop {
        let Some(answer) = desk.ask(&format!("  [{options}padrão: {default}]:")) else { return Reply::NoTerminal };
        let answer = if answer.is_empty() { question.default.clone() } else { answer };
        match check(&answer) {
            Ok(_) => return Reply::Answer(answer),
            Err(errors) => errors.iter().for_each(|error| _ = writeln!(out, "  {error}")),
        }
    }
}

fn yes_or_no(desk: &mut dyn Desk, question: &str, default: bool, out: &mut dyn Write) -> Reply<bool> {
    loop {
        let Some(answer) = desk.ask(question) else { return Reply::NoTerminal };
        match answer.to_lowercase().as_str() {
            "" => return Reply::Answer(default),
            "s" | "sim" => return Reply::Answer(true),
            "n" | "não" | "nao" => return Reply::Answer(false),
            "cancelar" => return Reply::GaveUp,
            _ => writeln!(out, "Responda s ou n; \"cancelar\" desiste.").ok(),
        };
    }
}

fn setup(
    options: &Prepare,
    path: &Path,
    desk: &mut dyn Desk,
    open: Open,
    out: &mut dyn Write,
) -> Result<Report, String> {
    if let Some(name) = options.overwrite.iter().find(|name| !setup::exists(name)) {
        return Err(format!("componente desconhecido em --overwrite: {name}"));
    }
    let profile = workmode_platform::load_profile(path)?;
    let mut host = desk.host(path, &profile, options.json)?;
    if options.dry_run {
        writeln!(out, "Conferindo o que já existe. Nada é alterado.").ok();
        let found = host.simulate()?;
        if found.elevated {
            return Err(ELEVATED.into());
        }
        text::found(&found).iter().for_each(|line| _ = writeln!(out, "{line}"));
        writeln!(out, "Simulação: nada foi alterado.").ok();
        let mut report = Report::new(if found.left().is_empty() { Outcome::Nothing } else { Outcome::Planned });
        report.items = found.items;
        return Ok(report);
    }
    if options.json && !options.yes {
        return Ok(Report::new(Outcome::NeedsConfirmation));
    }
    let mut person = Person { options, desk, out: &mut *out, unanswered: false };
    let end = setup::prepare(host.as_mut(), &mut person, &profile)?;
    if person.unanswered {
        writeln!(out, "{WITHOUT_TERMINAL}").ok();
        return Ok(Report::new(Outcome::NeedsConfirmation));
    }
    text::setup_end(&end).iter().for_each(|line| _ = writeln!(out, "{line}"));
    Ok(match end {
        End::Cancelled => Report::new(Outcome::Cancelled),
        End::Restart { not_scheduled } => {
            let mut report = Report::new(Outcome::Restart);
            report.notes = not_scheduled.into_iter().collect();
            report
        }
        End::Stuck { why, left } => {
            let mut report = Report::new(Outcome::Failed);
            report.error = Some(why);
            report.items = left;
            report
        }
        End::Ready { left } => {
            writeln!(out, "Ligando o ambiente.").ok();
            let mut report = on(path, open, options.json, out)?;
            report.items = left;
            report
        }
    })
}

/// A pessoa no terminal, ou as opções que respondem por ela.
struct Person<'a> {
    options: &'a Prepare,
    desk: &'a mut dyn Desk,
    out: &'a mut dyn Write,
    /// Faltou terminal para perguntar.
    unanswered: bool,
}

impl Talk for Person<'_> {
    fn step(&mut self, text: &str) {
        writeln!(self.out, "-> {text}").ok();
    }

    fn review(&mut self, report: &setup::Report) -> Option<Vec<String>> {
        text::found(report).iter().for_each(|line| _ = writeln!(self.out, "{line}"));
        let mut agreed = self.options.overwrite.clone();
        // Onde nada é instalado, não há o que confirmar
        if self.options.yes || report.manual {
            return Some(agreed);
        }
        let different = |item: &&setup::Item| item.state == Found::Different && !agreed.contains(&item.name);
        let mut questions: Vec<(Option<String>, String)> = setup::shown(&report.items)
            .iter()
            .filter(different)
            .map(|item| (Some(item.name.clone()), format!("Trocar {}? Há backup. [s/N]", text::setup_item(item))))
            .collect();
        questions.push((None, "Aplicar o que falta? [s/N]".into()));
        for (name, question) in questions {
            match (yes_or_no(self.desk, &question, false, self.out), name) {
                (Reply::NoTerminal, _) => {
                    self.unanswered = true;
                    return None;
                }
                (Reply::GaveUp, _) | (Reply::Answer(false), None) => return None,
                (Reply::Answer(true), Some(name)) => agreed.push(name),
                _ => {}
            }
        }
        Some(agreed)
    }

    /// No terminal, quem desiste no meio usa Ctrl+C: nada está agendado até o reinício ser necessário.
    fn cancelled(&self) -> bool {
        false
    }
}

#[cfg(test)]
#[path = "prepare_tests.rs"]
mod tests;
