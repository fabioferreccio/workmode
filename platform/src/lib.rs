//! O que toca no sistema. A CLI e a bandeja usam a mesma implementação de [`Platform`].

mod system;
mod windows;

use workmode_core::{Platform, Profile};

/// Fora do Windows recusa, em vez de fingir que fez.
pub fn open(profile: &Profile) -> Result<Box<dyn Platform>, String> {
    if !cfg!(windows) {
        return Err("o Workmode controla o WSL pelo Windows: rode o workmode.exe; nada foi alterado".into());
    }
    Ok(Box::new(windows::Windows::new(system::Real::new(), profile)))
}
