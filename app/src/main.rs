#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod shell;

fn main() {
    #[cfg(windows)]
    shell::run();
    #[cfg(not(windows))]
    {
        eprintln!("ERRO: a bandeja do Workmode só roda no Windows");
        std::process::exit(1);
    }
}
