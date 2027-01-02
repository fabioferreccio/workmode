//! O disco virtual da distro: o arquivo `.vhdx` cresce com o uso e não diminui sozinho. Compactar devolve ao Windows o que já foi apagado lá
//! dentro, e só com a distro parada (decisão 0022).

use crate::{Distro, Platform};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Disk {
    /// Com a pasta da pessoa trocada por `%USERPROFILE%`.
    pub path: String,
    pub mb: u64,
    /// "C:", por exemplo.
    pub drive: String,
    pub free_mb: u64,
    /// O Windows já devolve sozinho o espaço deste disco, e a compactação não vale para ele.
    pub sparse: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Compacted {
    pub before: Disk,
    pub after: Disk,
}

impl Compacted {
    pub fn freed_mb(&self) -> u64 {
        self.before.mb.saturating_sub(self.after.mb)
    }
}

pub const NATIVE: &str =
    "no Linux nativo não há disco virtual (.vhdx): os arquivos já ficam direto no disco do computador";
pub const MUST_BE_OFF: &str = "para compactar o disco virtual com segurança, o ambiente precisa estar desligado";
pub const SPARSE: &str =
    "este disco é do tipo esparso: o Windows já devolve o espaço sozinho, e não há o que compactar";

/// Por que não dá para compactar agora.
pub fn refusal(distro: Distro, disk: &Disk) -> Option<&'static str> {
    match distro {
        Distro::Native => Some(NATIVE),
        Distro::Running => Some(MUST_BE_OFF),
        Distro::Missing => Some("a distro do perfil não está instalada"),
        Distro::Stopped if disk.sparse => Some(SPARSE),
        Distro::Stopped => None,
    }
}

/// O disco, se ele pode ser compactado agora.
pub fn ready(platform: &dyn Platform) -> Result<Disk, String> {
    let refuse = |reason: &str| format!("{reason}. Nada foi alterado");
    let distro = platform.glance()?.distro;
    let disk = platform.disk()?.ok_or_else(|| refuse(NATIVE))?;
    refusal(distro, &disk).map_or(Ok(disk), |reason| Err(refuse(reason)))
}

/// Com a trava na mão do começo ao fim: ligar o ambiente pelo Workmode no meio é recusado.
pub fn compact(platform: &mut dyn Platform, progress: &mut dyn FnMut(&str)) -> Result<Compacted, String> {
    let _lock = platform.lock()?;
    let before = ready(platform)?;
    progress("compactando o disco virtual; pode levar alguns minutos");
    platform.compact().map_err(|error| format!("não foi possível compactar: {error}"))?;
    progress("medindo o resultado");
    let after = platform.disk()?.ok_or("o disco virtual sumiu depois de compactar")?;
    Ok(Compacted { before, after })
}
