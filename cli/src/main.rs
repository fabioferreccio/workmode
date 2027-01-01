use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let (open, desk) = (&mut workmode_platform::open, &mut workmode::prepare::Real);
    let code = workmode::app::run(&args, open, &mut confirm, desk, &mut io::stdout(), &mut io::stderr());
    ExitCode::from(code)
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
