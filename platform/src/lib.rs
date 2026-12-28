//! O que toca no sistema. A CLI e a bandeja usam a mesma implementação de [`Platform`].

mod system;
mod windows;

use std::path::Path;
use workmode_core::{Platform, Profile};

/// Lê e valida o perfil do disco.
pub fn load_profile(path: &Path) -> Result<Profile, String> {
    let text =
        std::fs::read_to_string(path).map_err(|e| format!("não foi possível ler o perfil {}: {e}", path.display()))?;
    Profile::parse(&text).map_err(|errors| format!("perfil inválido:\n{}", errors.join("\n")))
}

/// Fora do Windows recusa, em vez de fingir que fez.
pub fn open(profile: &Profile) -> Result<Box<dyn Platform>, String> {
    if !cfg!(windows) {
        return Err("o Workmode controla o WSL pelo Windows: rode o workmode.exe; nada foi alterado".into());
    }
    Ok(Box::new(windows::Windows::new(system::Real::new(), profile)))
}
