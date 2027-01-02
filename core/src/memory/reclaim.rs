//! "Liberar memória": devolve o que dá sem fechar nada. Terminais, editores, agentes e contêineres continuam como estão.

use crate::{Distro, Platform, Snapshot, Usage, memory::gpu};
use serde::Serialize;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Step {
    /// O Ollama só o tira depois de terminar a resposta em andamento, se houver.
    UnloadModel { name: String },
    /// Cache de arquivos do Linux: ele o refaz sozinho quando precisar.
    DropCaches,
    /// Tira da memória as páginas paradas dos aplicativos da conta. Só no Windows.
    TrimApps,
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::UnloadModel { name } => write!(f, "descarregar o modelo {name} do Ollama"),
            Self::DropCaches => write!(f, "liberar o cache do Linux"),
            Self::TrimApps => write!(f, "enxugar os aplicativos abertos na sua conta do Windows"),
        }
    }
}

/// O que a plataforma responde quando não houve falha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// Em quantos itens mexeu.
    Done(usize),
    /// Não cabia fazer, e por quê.
    Skipped(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Done,
    Skipped,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    #[serde(flatten)]
    pub step: Step,
    pub status: Status,
    /// Quantos aplicativos foram enxugados.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub apps: Option<usize>,
    /// Por que não foi feito.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reclaimed {
    pub steps: Vec<Outcome>,
    /// Sem medida quando não foi possível medir: isso não impede liberar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<Usage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<Usage>,
    /// Memória de vídeo em uso. Só quando havia modelo para descarregar e há placa NVIDIA.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vram_before_mb: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vram_after_mb: Option<u64>,
}

impl Reclaimed {
    /// Tudo ficou de fora: dizer que liberou seria falso.
    pub fn nothing(&self) -> bool {
        self.steps.iter().all(|outcome| outcome.status == Status::Skipped)
    }

    pub fn failed(&self) -> bool {
        self.steps.iter().any(|outcome| outcome.status == Status::Failed)
    }
}

/// O que será feito. A simulação mostra esta lista e a execução percorre a mesma.
pub fn plan(now: &Snapshot) -> Vec<Step> {
    let mut steps: Vec<_> = now.models.iter().map(|name| Step::UnloadModel { name: name.clone() }).collect();
    // Com a distro parada não há cache, e entrar nela a ligaria
    if matches!(now.distro, Distro::Running | Distro::Native) {
        steps.push(Step::DropCaches);
    }
    if now.distro != Distro::Native {
        steps.push(Step::TrimApps);
    }
    steps
}

/// Uma etapa não depende da outra: se uma falhar, as demais ainda valem, e o resultado diz qual foi.
pub fn run(platform: &mut dyn Platform, progress: &mut dyn FnMut(&str)) -> Result<Reclaimed, String> {
    // Antes de consultar: no meio de um ligar ou desligar, a lista não valeria
    let _lock = platform.lock()?;
    let steps = plan(&platform.query()?);
    let before = platform.measure().ok();
    let unloads = steps.iter().any(|step| matches!(step, Step::UnloadModel { .. }));
    let vram_before_mb = if unloads { gpu::used(platform) } else { None };
    let mut outcomes = vec![];
    for step in steps {
        progress(&step.to_string());
        let (status, count, reason) = match platform.reclaim(&step) {
            Ok(Answer::Done(count)) => (Status::Done, count, None),
            Ok(Answer::Skipped(reason)) => (Status::Skipped, 0, Some(reason)),
            Err(reason) => (Status::Failed, 0, Some(reason)),
        };
        let apps = (step == Step::TrimApps && status == Status::Done).then_some(count);
        outcomes.push(Outcome { step, status, apps, reason });
    }
    progress("medindo o resultado");
    let after = platform.measure_after_reclaim().ok();
    let vram_after_mb = vram_before_mb.and_then(|_| gpu::used(platform));
    Ok(Reclaimed { steps: outcomes, before, after, vram_before_mb, vram_after_mb })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_entra_o_que_cabe_em_cada_caso_e_nada_e_fechado() {
        let now = |distro, models: &[&str]| Snapshot {
            distro,
            held: false,
            inside_distro: false,
            other_distros: vec![],
            containers: vec![],
            sessions: vec![],
            services: vec![],
            models: models.iter().map(|name| name.to_string()).collect(),
            server: None,
        };
        let model = Step::UnloadModel { name: "m".into() };
        assert_eq!(plan(&now(Distro::Running, &["m"])), [model.clone(), Step::DropCaches, Step::TrimApps]);
        assert_eq!(plan(&now(Distro::Stopped, &[])), [Step::TrimApps]);
        assert_eq!(plan(&now(Distro::Native, &["m"])), [model, Step::DropCaches]);
    }
}
