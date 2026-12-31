#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(any(windows, target_os = "linux"))]
mod shell;

fn main() {
    #[cfg(any(windows, target_os = "linux"))]
    shell::run();
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        eprintln!("ERRO: a bandeja do Workmode só roda no Windows e no Linux");
        std::process::exit(1);
    }
}
