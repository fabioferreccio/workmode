mod app;
mod args;
mod system;
mod windows;

use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;
use workmode_core::{Platform, Profile};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let code = app::run(&args, &mut open_platform, &mut confirm, &mut io::stdout(), &mut io::stderr());
    ExitCode::from(code)
}

fn open_platform(profile: &Profile) -> Result<Box<dyn Platform>, String> {
    if !cfg!(windows) {
        return Err("o Workmode controla o WSL pelo Windows: rode o workmode.exe; nada foi alterado".into());
    }
    Ok(Box::new(windows::Windows::new(system::Real::new(), profile)))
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
