//! O que toca no sistema. A CLI e a bandeja usam a mesma implementação de [`Platform`].

mod apps;
mod common;
#[cfg(windows)]
mod disk;
mod linux;
mod releases;
pub mod settings;
mod setup;
mod system;
mod windows;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;
use system::System;
use workmode_core::automation::routine::Clock;
use workmode_core::preparation::draft::{self, Computer};
use workmode_core::preparation::setup::Host;
use workmode_core::{Platform, Profile, Releases};

/// Lê e valida o perfil do disco.
pub fn load_profile(path: &Path) -> Result<Profile, String> {
    let text =
        std::fs::read_to_string(path).map_err(|e| format!("não foi possível ler o perfil {}: {e}", path.display()))?;
    let invalid = |errors: Vec<String>| format!("perfil inválido:\n{}", errors.join("\n"));
    let profile = Profile::parse(&text).map_err(invalid)?;
    if cfg!(windows) { profile.require_wsl().map_err(|error| invalid(vec![error])) } else { Ok(profile) }
}

/// Os `.json` de uma pasta. Vazio se ela não existe.
pub fn json_files(folder: &Path) -> Vec<PathBuf> {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    files.map(|file| file.path()).filter(|path| path.extension().is_some_and(|name| name == "json")).collect()
}

/// Onde não há suporte recusa, em vez de fingir que fez.
pub fn open(profile: &Profile) -> Result<Box<dyn Platform>, String> {
    supported()?;
    let managed = settings::file().is_ok_and(|file| settings::read(&file).ollama);
    if cfg!(windows) {
        return Ok(Box::new(windows::Windows::new(system::Real::new(), profile).managing(managed)));
    }
    Ok(Box::new(linux::Linux::new(system::Real::new(), profile).managing(managed)))
}

/// As versões publicadas. Não precisa de perfil.
pub fn releases() -> Box<dyn Releases> {
    Box::new(releases::Web { system: system::Real::new() })
}

/// O motivo de o Workmode não funcionar neste sistema, com qualquer perfil.
pub fn supported() -> Result<(), String> {
    if cfg!(windows) {
        return Ok(());
    }
    if !cfg!(target_os = "linux") {
        return Err("o Workmode ainda não controla este sistema; nada foi alterado".into());
    }
    let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .map_err(|e| format!("não foi possível identificar o sistema: {e}; nada foi alterado"))?;
    if linux::is_wsl(&kernel) {
        return Err(
            "aqui dentro do WSL, quem controla o ambiente é o Windows: rode o workmode.exe em um terminal dele; \
                    nada foi alterado"
                .into(),
        );
    }
    Ok(())
}

/// Quem abriu a preparação. Muda como ela continua depois de reiniciar e onde o setup pede as senhas.
pub enum Door<'a> {
    /// O argumento que abre a janela de preparação.
    Window(&'a str),
    /// `own_terminal`: a saída atual não pode receber o texto do setup.
    Terminal { own_terminal: bool },
}

/// O que prepara este computador com o perfil dado, já gravado em `path`.
pub fn setup(path: &Path, profile: &Profile, door: Door) -> Result<Box<dyn Host>, String> {
    supported()?;
    if !cfg!(windows) {
        let gnome = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|name| name.to_ascii_uppercase().contains("GNOME"));
        return Ok(Box::new(setup::LinuxSetup { system: system::Real::new(), profile: profile.clone(), gnome }));
    }
    let user = std::env::var("USERNAME").unwrap_or_default();
    if user.to_lowercase() != profile.windows_user.to_lowercase() {
        return Err("este perfil é de outra conta do Windows. Use um perfil desta conta ou crie outro".into());
    }
    let program = std::env::current_exe().map_err(|e| format!("não foi possível localizar o Workmode: {e}"))?;
    let script = program.with_file_name("setup").join("setup.ps1");
    if !script.is_file() {
        return Err(
            "a pasta setup não está ao lado do programa. Instale o Workmode pelo instalador do Windows ou extraia \
                    o .zip inteiro"
                .into(),
        );
    }
    // Caminho completo: a continuação começa em outra pasta
    let path = std::path::absolute(path).map_err(|e| format!("não foi possível localizar o perfil: {e}"))?;
    let program = program.display();
    let (resume, own_terminal) = match door {
        Door::Window(argument) => (format!("\"{program}\" {argument}"), true),
        Door::Terminal { own_terminal } => {
            (format!("\"{program}\" setup --wait --profile \"{}\"", path.display()), own_terminal)
        }
    };
    let local =
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from).ok_or("o Windows não informou a pasta desta conta")?;
    Ok(Box::new(setup::WindowsSetup {
        system: system::Real::new(),
        script,
        profile: path,
        distro: profile.distro().into(),
        ollama_port: profile.ollama.port,
        local,
        entry: RESUME.into(),
        resume,
        own_terminal,
    }))
}

/// O relógio desta conta, no fuso dela.
pub fn clock() -> Option<Clock> {
    #[cfg(windows)]
    return Some(apps::clock());
    #[cfg(not(windows))]
    {
        let output = system::Real::new().run("date", &["+%Y%m%d %u %H %M"], Duration::from_secs(5)).ok()?;
        read_clock(&String::from_utf8_lossy(&output.stdout))
    }
}

#[cfg_attr(windows, allow(dead_code))]
fn read_clock(text: &str) -> Option<Clock> {
    let [day, weekday, hour, minute] = text.split_whitespace().collect::<Vec<_>>()[..] else { return None };
    let minute = hour.parse::<u16>().ok()? * 60 + minute.parse::<u16>().ok()?;
    Some(Clock { day: day.parse().ok()?, weekday: weekday.parse().ok()?, minute })
}

/// Nome da continuação agendada. O instalador usa o mesmo para apagá-la ao desinstalar.
const RESUME: &str = "WorkmodePreparar";

/// Cancela a continuação agendada, se houver.
pub fn cancel_resume() -> Result<(), String> {
    if cfg!(windows) { setup::unschedule(&system::Real::new(), RESUME) } else { Ok(()) }
}

/// A barra de tarefas do Windows está no tema claro. Sem resposta, vale o padrão, que é o escuro.
pub fn light_taskbar() -> bool {
    const THEME: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    let arguments = ["query", THEME, "/v", "SystemUsesLightTheme"];
    cfg!(windows) && is_light(system::Real::new().run("reg.exe", &arguments, Duration::from_secs(5)))
}

fn is_light<E>(answer: Result<system::Output, E>) -> bool {
    answer.is_ok_and(|output| output.code == 0 && String::from_utf8_lossy(&output.stdout).trim_end().ends_with("0x1"))
}

/// O que dá para saber deste computador sem perguntar.
pub fn computer() -> Result<Computer, String> {
    let limit = Duration::from_secs(30);
    let real = system::Real::new();
    let processors = std::thread::available_parallelism().map_or(1, usize::from);
    if cfg!(windows) {
        let user = std::env::var("USERNAME").map_err(|_| "o Windows não informou o nome desta conta")?;
        let command = "[math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB)";
        let memory = real.run("powershell.exe", &["-NoProfile", "-Command", command], limit);
        let memory_gb = memory.ok().and_then(|output| String::from_utf8_lossy(&output.stdout).trim().parse().ok());
        return Ok(Computer { system: draft::System::Windows, user, memory_gb, processors });
    }
    let user = real.run("id", &["-un"], limit)?;
    let user = String::from_utf8_lossy(&user.stdout).trim().to_string();
    Ok(Computer { system: draft::System::Linux, user, memory_gb: None, processors })
}

/// Onde o perfil criado aqui fica: fora da pasta do programa, para atualizar ou remover o Workmode não o apagar.
pub fn default_profile() -> Result<PathBuf, String> {
    let folder = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) {
        folder("USERPROFILE").map(|home| home.join(".workmode"))
    } else {
        folder("XDG_CONFIG_HOME")
            .filter(|base| base.is_absolute())
            .or_else(|| folder("HOME").map(|home| home.join(".config")))
            .map(|base| base.join("workmode"))
    };
    Ok(base.ok_or("não foi possível localizar a sua pasta pessoal")?.join("perfil.json"))
}

/// O primeiro nome livre a partir de `path`: `perfil.json`, `perfil-2.json`…
pub fn free_path(path: &Path) -> PathBuf {
    let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let others = (2..).map(|number| path.with_file_name(format!("{name}-{number}.json")));
    std::iter::once(path.to_path_buf()).chain(others).find(|path| !path.exists()).expect("os números não acabam")
}

/// Grava um perfil novo, que só a própria conta lê no Linux. Nunca troca um que já existe.
pub fn save_profile(path: &Path, text: &str) -> Result<(), String> {
    let failed = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::AlreadyExists => {
            format!("o perfil {} já existe e não foi trocado; use-o ou escolha outro nome", path.display())
        }
        _ => format!("não foi possível gravar o perfil {}: {e}", path.display()),
    };
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(failed)?;
    }
    let mut options = std::fs::File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path).and_then(|mut file| file.write_all(text.as_bytes())).map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desinstalar_apaga_a_mesma_continuacao_que_a_preparacao_agenda() {
        let hooks = include_str!("../../app/instalador/ganchos.nsh");
        assert!(
            hooks.contains(&format!("DeleteRegValue HKCU \"{}\" \"{RESUME}\"", &setup::RUN_ONCE["HKCU\\".len()..]))
        );
    }
    #[test]
    fn relogio_desta_conta() {
        assert_eq!(read_clock("20270101 5 19 05\n"), Some(Clock { day: 20_270_101, weekday: 5, minute: 1145 }));
        assert_eq!(read_clock("erro"), None);
        let now = clock().unwrap();
        assert!(now.day > 20_260_000 && (1..=7).contains(&now.weekday) && now.minute < 1440, "{now:?}");
    }
    #[test]
    fn so_a_resposta_clara_muda_o_icone() {
        let answer = |code, text: &str| Ok::<_, String>(system::Output { code, stdout: text.into(), stderr: vec![] });
        assert!(is_light(answer(0, "\r\n    SystemUsesLightTheme    REG_DWORD    0x1\r\n\r\n")));
        assert!(!is_light(answer(0, "    SystemUsesLightTheme    REG_DWORD    0x0\r\n")));
        assert!(!is_light(answer(1, "")) && !is_light(Err::<_, String>("sem resposta".into())));
    }
    #[test]
    fn perfil_novo_nao_troca_o_que_existe() {
        let folder = std::env::temp_dir().join(format!("workmode-perfil-{}", std::process::id()));
        let path = folder.join("nova pasta").join("perfil.json");
        assert_eq!(free_path(&path), path);
        save_profile(&path, "{}").unwrap();
        assert!(save_profile(&path, "outro").unwrap_err().contains("já existe"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{}");
        assert_eq!(free_path(&path), path.with_file_name("perfil-2.json"));
        #[cfg(unix)]
        {
            let mode = std::os::unix::fs::MetadataExt::mode(&std::fs::metadata(&path).unwrap());
            assert_eq!(mode & 0o777, 0o600);
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
