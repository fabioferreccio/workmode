//! Memória de vídeo das placas NVIDIA. Consultar acorda a placa de um notebook: só quando a pessoa pede, nunca em laço.

use crate::MemoryProbe;
use serde::Serialize;

/// Argumentos do `nvidia-smi`: uma linha por placa, em MB e sem unidade.
pub const ARGS: [&str; 2] = ["--query-gpu=name,memory.used,memory.total", "--format=csv,noheader,nounits"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gpu {
    pub name: String,
    pub used_mb: u64,
    pub total_mb: u64,
}

/// Um modelo do Ollama na memória. `vram_mb` é a parte dele que está na placa de vídeo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Loaded {
    pub name: String,
    pub mb: u64,
    pub vram_mb: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Vram {
    /// Vazia sem placa NVIDIA, e isso não é falha.
    pub gpus: Vec<Gpu>,
    /// O que os modelos do Ollama ocupam: volta ao descarregá-los ou ao pausar ou desligar o ambiente.
    pub recoverable_mb: u64,
    /// Há placa, mas não foi possível medir.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

impl Vram {
    pub fn look(platform: &dyn MemoryProbe, loaded: &[Loaded]) -> Self {
        let (gpus, problem) = match platform.gpus() {
            Ok(gpus) => (gpus, None),
            Err(error) => (vec![], Some(error)),
        };
        Self { gpus, recoverable_mb: loaded.iter().map(|model| model.vram_mb).sum(), problem }
    }

    /// Usada e total, somando as placas.
    pub fn total(&self) -> Option<(u64, u64)> {
        sum(&self.gpus)
    }
}

/// A memória de vídeo em uso, em MB. `None` sem placa ou sem resposta: só informa.
pub fn used(platform: &dyn MemoryProbe) -> Option<u64> {
    sum(&platform.gpus().ok()?).map(|(used, _)| used)
}

fn sum(gpus: &[Gpu]) -> Option<(u64, u64)> {
    let total = gpus.iter().map(|gpu| gpu.total_mb).sum();
    (total > 0).then(|| (gpus.iter().map(|gpu| gpu.used_mb).sum(), total))
}

/// Lê a saída de [`ARGS`]. Placa que não informa a memória ("[N/A]") fica de fora.
pub fn parse(output: &str) -> Vec<Gpu> {
    let line = |line: &str| {
        let mut parts = line.rsplitn(3, ',').map(str::trim);
        let (total, used, name) = (parts.next()?, parts.next()?, parts.next()?);
        Some(Gpu { name: name.into(), used_mb: used.parse().ok()?, total_mb: total.parse().ok()? })
    };
    output.lines().filter_map(line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soma_as_placas_e_ignora_a_que_nao_informa() {
        let gpus = parse(
            "NVIDIA GeForce RTX 4050 Laptop GPU, 366, 6141\r\nPlaca, com vírgula, 100, 1000\nOutra, [N/A], [N/A]\n",
        );
        assert_eq!(gpus.len(), 2);
        assert_eq!(gpus[1], Gpu { name: "Placa, com vírgula".into(), used_mb: 100, total_mb: 1000 });
        assert_eq!(Vram { gpus, ..Vram::default() }.total(), Some((466, 7141)));
        assert!(parse("No devices were found\n").is_empty() && Vram::default().total().is_none());
    }
}
