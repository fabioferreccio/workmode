//! O que toca no sistema. A CLI e a bandeja usam a mesma implementação de [`Platform`].

mod common;
mod linux;
mod system;
mod windows;

use std::path::Path;
use workmode_core::{Platform, Profile};

/// Lê e valida o perfil do disco.
pub fn load_profile(path: &Path) -> Result<Profile, String> {
    let text =
        std::fs::read_to_string(path).map_err(|e| format!("não foi possível ler o perfil {}: {e}", path.display()))?;
    let invalid = |errors: Vec<String>| format!("perfil inválido:\n{}", errors.join("\n"));
    let profile = Profile::parse(&text).map_err(invalid)?;
    if cfg!(windows) { profile.require_wsl().map_err(|error| invalid(vec![error])) } else { Ok(profile) }
}

/// Onde não há suporte recusa, em vez de fingir que fez.
pub fn open(profile: &Profile) -> Result<Box<dyn Platform>, String> {
    supported()?;
    if cfg!(windows) {
        return Ok(Box::new(windows::Windows::new(system::Real::new(), profile)));
    }
    Ok(Box::new(linux::Linux::new(system::Real::new(), profile)))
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
