mod app;
mod args;

use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;
use workmode_core::{Platform, Profile};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let code = app::run(&args, &mut open_platform, &mut confirm, &mut io::stdout(), &mut io::stderr());
    ExitCode::from(code)
}

/// A plataforma do Windows chega nas tarefas 4 a 7 da Fase 2. Até lá, a CLI recusa em vez de fingir que fez.
fn open_platform(_: &Profile) -> Result<Box<dyn Platform>, String> {
    Err("consultar, ligar e desligar o ambiente ainda não funcionam nesta versão; nada foi alterado".into())
}

/// `None` quando não há terminal para perguntar.
fn confirm(question: &str) -> Option<bool> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return None;
    }
    print!("{question} [s/N] ");
    io::stdout().flush().ok()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer).ok()?;
    Some(answer.trim().eq_ignore_ascii_case("s"))
}
