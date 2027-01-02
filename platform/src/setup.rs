//! Preparar o computador: roda o `setup.ps1` no Windows e confere os pré-requisitos no Linux. Quem decide a ordem é o `core/`.

use crate::common::{self, DOCKER_VERSION, QUERY_LIMIT, reason};
use crate::linux;
use crate::system::System;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;
use workmode_core::preparation::setup::{Elevated, Found, Host, Item, Report};
use workmode_core::{Lock, Profile, environment::inventory};

/// A simulação entra no Ubuntu e pergunta a versão de cada programa.
const SIMULATE_LIMIT: Duration = Duration::from_secs(15 * 60);
/// O `powershell.exe` que pede a permissão espera o setup inteiro, com downloads e senha.
const APPLY_LIMIT: Duration = Duration::from_secs(4 * 60 * 60);
const OLLAMA_LIMIT: Duration = Duration::from_secs(60);

pub const RUN_ONCE: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\RunOnce";
/// O Windows ignora uma entrada maior do que isto.
const RUN_ONCE_MAX: usize = 260;
/// Saída do nosso comando quando o Windows não abre o setup como administrador.
const DENIED: i32 = 5;

pub struct WindowsSetup<S> {
    pub system: S,
    /// O `setup.ps1`.
    pub script: PathBuf,
    pub profile: PathBuf,
    pub distro: String,
    pub ollama_port: u16,
    /// `%LOCALAPPDATA%`.
    pub local: PathBuf,
    /// Nome da entrada do `RunOnce`. O mesmo na CLI e na janela: desistir em uma cancela a da outra.
    pub entry: String,
    /// Comando que o Windows roda na próxima entrada na conta.
    pub resume: String,
    /// A parte da conta abre um terminal próprio, porque a janela não tem um.
    pub own_terminal: bool,
}

impl<S: System> WindowsSetup<S> {
    fn arguments(&self, mode: &str, only: &[String], overwrite: &[String]) -> Result<Vec<String>, String> {
        let valid = |name: &String| name.chars().all(|c| c.is_ascii_lowercase() || c == '-');
        if let Some(name) = only.iter().chain(overwrite).find(|name| !valid(name)) {
            return Err(format!("nome de componente inesperado: {name}"));
        }
        let path =
            |path: &Path| path.to_str().map(String::from).ok_or("o caminho tem caracteres que não podem ser usados");
        let mut list: Vec<String> = ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"].map(String::from).into();
        list.extend([path(&self.script)?, "-ProfilePath".into(), path(&self.profile)?, mode.into()]);
        for (option, names) in [("-Only", only), ("-Overwrite", overwrite)] {
            if !names.is_empty() {
                list.extend([option.into(), names.join(",")]);
            }
        }
        Ok(list)
    }

    fn logs(&self) -> BTreeSet<PathBuf> {
        let files = std::fs::read_dir(self.local.join("setup-dev-ia").join("logs"));
        files.into_iter().flatten().flatten().map(|file| file.path()).collect()
    }
}

impl<S: System> Host for WindowsSetup<S> {
    fn simulate(&self) -> Result<Report, String> {
        let arguments = self.arguments("-DryRun", &[], &[])?;
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        let output = self.system.run("powershell.exe", &arguments, SIMULATE_LIMIT)?;
        let text = String::from_utf8_lossy(&output.stdout);
        Report::parse(text.trim_start_matches('\u{feff}')).map_err(|error| {
            let detail = if output.stderr.is_empty() { String::new() } else { format!(" ({})", reason(&output)) };
            format!("não foi possível simular o setup: {error}{detail}")
        })
    }

    /// Sem usuário criado, o Ubuntu abre como root.
    fn linux_user_exists(&self) -> Result<bool, String> {
        let output = self.system.run("wsl.exe", &["-d", &self.distro, "--exec", "id", "-u"], QUERY_LIMIT)?;
        if output.code != 0 {
            return Err(format!("o Ubuntu não respondeu: {}", reason(&output)));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim() != "0")
    }

    fn lock(&self) -> Result<Lock, String> {
        self.system.lock()
    }

    fn apply_machine(&mut self, only: &[String], overwrite: &[String]) -> Result<Elevated, String> {
        let arguments = self.arguments("-Apply", only, overwrite)?;
        // O Start-Process junta tudo em uma linha: caminho com espaço precisa das aspas
        let line: Vec<_> =
            arguments.iter().map(|a| if a.contains([' ', '\\']) { format!("\"{a}\"") } else { a.clone() }).collect();
        let command = format!(
            "try {{ $p = Start-Process powershell.exe -Verb RunAs -PassThru -ErrorAction Stop -ArgumentList {} }} \
             catch {{ exit {DENIED} }}; $p.WaitForExit()",
            quote(&line.join(" "))
        );
        let before = self.logs();
        let output = self.system.run("powershell.exe", &["-NoProfile", "-Command", &command], APPLY_LIMIT)?;
        if output.code == DENIED {
            return Ok(Elevated::Denied);
        }
        // Nenhum log novo nesta conta: o setup recusou antes de começar, ou rodou em outra
        let log = self.logs().difference(&before).max().cloned().ok_or_else(|| {
            "o setup não começou como administrador. Ele só roda nesta mesma conta: se o Windows pediu o usuário e a senha de \
             outra, torne esta conta administradora ou rode o setup pela conta principal"
                .to_string()
        });
        Ok(Elevated::Ran(log.and_then(|file| {
            std::fs::read_to_string(&file).map_err(|e| format!("não foi possível ler {}: {e}", file.display()))
        })))
    }

    fn apply_account(&mut self, only: &[String], overwrite: &[String]) -> Result<(), String> {
        let arguments = self.arguments("-Apply", only, overwrite)?;
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        // O que deu certo ou não é visto na conferência seguinte
        self.system.show("powershell.exe", &arguments, self.own_terminal).map(|_| ())
    }

    fn create_linux_user(&mut self) -> Result<(), String> {
        self.system.show("wsl.exe", &["-d", &self.distro, "--cd", "~"], true).map(|_| ())
    }

    fn open_ollama(&mut self) -> Result<(), String> {
        let program = self.local.join("Programs").join("Ollama").join("ollama app.exe");
        // Pelo Explorador, ele nasce com as variáveis da conta de agora, e não com as de quando o Workmode abriu
        self.system.run("explorer.exe", &[&program.to_string_lossy()], QUERY_LIMIT)?;
        // Se ele não abrir, a conferência seguinte mostra
        common::wait(&self.system, "", OLLAMA_LIMIT, || {
            Ok(self.system.ollama(self.ollama_port, "GET", "/api/version", "")?.is_some())
        })
        .ok();
        Ok(())
    }

    fn schedule(&mut self) -> Result<(), String> {
        if self.resume.encode_utf16().count() > RUN_ONCE_MAX {
            return Err("o caminho do Workmode ou do perfil é longo demais para o Windows".into());
        }
        let arguments = ["add", RUN_ONCE, "/v", &self.entry, "/t", "REG_SZ", "/d", &self.resume, "/f"];
        let output = self.system.run("reg.exe", &arguments, QUERY_LIMIT)?;
        if output.code == 0 { Ok(()) } else { Err(reason(&output)) }
    }

    fn unschedule(&mut self) -> Result<(), String> {
        unschedule(&self.system, &self.entry)
    }
}

/// Não precisa de perfil: quem desiste logo na primeira tela também cancela.
pub fn unschedule(system: &impl System, entry: &str) -> Result<(), String> {
    let exists = || Ok::<_, String>(system.run("reg.exe", &["query", RUN_ONCE, "/v", entry], QUERY_LIMIT)?.code == 0);
    if !exists()? {
        return Ok(());
    }
    let output = system.run("reg.exe", &["delete", RUN_ONCE, "/v", entry, "/f"], QUERY_LIMIT)?;
    if output.code != 0 && exists()? {
        return Err(format!("não foi possível cancelar a continuação agendada: {}", reason(&output)));
    }
    Ok(())
}

/// Texto literal do PowerShell. Ele também aceita as aspas curvas como fim de texto.
fn quote(text: &str) -> String {
    let mut quoted = String::from("'");
    for c in text.chars() {
        quoted.push(c);
        if matches!(c, '\'' | '\u{2018}'..='\u{201b}') {
            quoted.push(c);
        }
    }
    quoted + "'"
}

/// No Linux nativo nada é instalado: só se confere o que o ambiente usa.
pub struct LinuxSetup<S> {
    pub system: S,
    pub profile: Profile,
    pub gnome: bool,
}

const ONLY_CHECKS: &str = "o Workmode não instala nada no Linux";
/// Quem mostra ícones na barra se registra aqui. No GNOME, é a extensão.
const ICON_HOST: [&str; 9] = [
    "call",
    "--session",
    "--dest=org.kde.StatusNotifierWatcher",
    "--object-path=/StatusNotifierWatcher",
    "--method=org.freedesktop.DBus.Properties.Get",
    "--timeout=2",
    "--",
    "org.kde.StatusNotifierWatcher",
    "IsStatusNotifierHostRegistered",
];

impl<S: System> LinuxSetup<S> {
    fn docker(&self) -> Result<Item, String> {
        let item = |state, detail: &str| Ok(Item::new("docker", state, detail));
        // Só o que tem serviço no perfil depende dele
        let missing = if self.profile.lifecycle.compose_files.is_empty() { Found::Absent } else { Found::Failed };
        // "--version" não fala com o serviço: com o Docker parado, falar o ligaria
        let Ok(version) = self.system.run("docker", &["--version"], QUERY_LIMIT) else {
            return item(missing, linux::NO_DOCKER);
        };
        let version = String::from_utf8_lossy(&version.stdout).trim().to_string();
        let processes = self.system.run(inventory::PS_ARGS[0], &inventory::PS_ARGS[1..], QUERY_LIMIT)?;
        if !inventory::parse_processes(&String::from_utf8_lossy(&processes.stdout))?.docker {
            return item(Found::Ok, &format!("{version}; parado agora, e iniciado ao ligar"));
        }
        let answer = self.system.run(DOCKER_VERSION[0], &DOCKER_VERSION[1..], QUERY_LIMIT)?;
        if answer.code == 0 { item(Found::Ok, &version) } else { item(missing, &linux::explain(&answer)) }
    }

    fn compose(&self) -> Option<Item> {
        if self.profile.lifecycle.compose_files.is_empty() {
            return None;
        }
        let output = self.system.run("docker", &["compose", "version"], QUERY_LIMIT).ok()?;
        Some(if output.code == 0 {
            Item::new("compose", Found::Ok, String::from_utf8_lossy(&output.stdout).trim())
        } else {
            Item::new("compose", Found::Failed, "falta o pacote docker-compose-plugin, do repositório do Docker")
        })
    }

    fn ollama(&self) -> Item {
        let port = self.profile.ollama.port;
        match self.system.ollama(port, "GET", "/api/version", "") {
            Ok(Some(_)) => Item::new("ollama", Found::Ok, &format!("responde na porta {port}")),
            _ => Item::new(
                "ollama",
                Found::Absent,
                &format!(
                    "não responde na porta {port}. Veja https://ollama.com/download/linux; o resto funciona sem ele"
                ),
            ),
        }
    }

    fn icon(&self) -> Option<Item> {
        if !self.gnome {
            return None;
        }
        let output = self.system.run("gdbus", &ICON_HOST, QUERY_LIMIT).ok()?;
        Some(if String::from_utf8_lossy(&output.stdout).contains("true") {
            Item::new("icone", Found::Ok, "")
        } else {
            let text = "ative a extensão \"AppIndicator and KStatusNotifierItem Support\" (\"Ubuntu AppIndicators\", no Ubuntu). \
                        Sem ela, use o comando workmode";
            Item::new("icone", Found::Absent, text)
        })
    }
}

impl<S: System> Host for LinuxSetup<S> {
    fn simulate(&self) -> Result<Report, String> {
        let docker = self.docker()?;
        let compose = if docker.detail == linux::NO_DOCKER { None } else { self.compose() };
        let items = [Some(docker), compose, Some(self.ollama()), self.icon()].into_iter().flatten().collect();
        Ok(Report { items, elevated: false, manual: true })
    }
    fn linux_user_exists(&self) -> Result<bool, String> {
        Ok(true)
    }
    fn lock(&self) -> Result<Lock, String> {
        self.system.lock()
    }
    fn apply_machine(&mut self, _: &[String], _: &[String]) -> Result<Elevated, String> {
        Err(ONLY_CHECKS.into())
    }
    fn apply_account(&mut self, _: &[String], _: &[String]) -> Result<(), String> {
        Err(ONLY_CHECKS.into())
    }
    fn create_linux_user(&mut self) -> Result<(), String> {
        Err(ONLY_CHECKS.into())
    }
    fn open_ollama(&mut self) -> Result<(), String> {
        Err(ONLY_CHECKS.into())
    }
    fn schedule(&mut self) -> Result<(), String> {
        Err(ONLY_CHECKS.into())
    }
    fn unschedule(&mut self) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
#[path = "setup_tests.rs"]
mod tests;
