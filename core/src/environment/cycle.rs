//! O ciclo de uma ação: consultar, planejar, confirmar, conferir de novo, executar e medir. A CLI e a bandeja só diferem em
//! como perguntam e mostram; a ordem e as proteções estão aqui.

use crate::{Action, Command, Plan, Platform, Profile, Snapshot, Usage, memory::gpu, plan};
use std::fmt;

/// Uma ação pronta para ser mostrada e confirmada. Nada foi alterado ainda.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared {
    pub command: Command,
    pub now: Snapshot,
    pub plan: Plan,
}

/// Quem confirmou viu a lista? Se viu, ela precisa continuar valendo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Consent {
    /// A pessoa leu a lista e confirmou: consulta de novo e não faz nada se algo mudou.
    Seen,
    /// Não houve pergunta, porque a ação não pede ou porque ela foi dispensada com antecedência.
    NotAsked,
}

/// O que está acontecendo, para mostrar o andamento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step<'a> {
    Action(&'a Action),
    WaitingMemory,
}

impl fmt::Display for Step<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Action(action) => action.fmt(f),
            Self::WaitingMemory => {
                write!(f, "Distro encerrada. Esperando a memória voltar; pode levar 2 minutos.")
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finish {
    /// O ambiente mudou enquanto a pessoa decidia. Nada foi alterado.
    Changed,
    /// `completed` ações terminaram e as seguintes não foram executadas.
    Failed { completed: usize, error: String },
    /// Sem medida quando não foi possível medir: isso não impede ligar nem desligar.
    Done { memory: Option<Memory> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Memory {
    pub usage: Usage,
    /// Variação da memória disponível. Pode ser negativa.
    pub gained_mb: i64,
    /// Memória de vídeo que voltou. Só quando havia modelo para descarregar e há placa NVIDIA.
    pub vram_freed_mb: Option<u64>,
    /// O ambiente foi encerrado, mas a VM ainda ocupa memória.
    pub vm_still_on: bool,
}

impl Prepared {
    pub fn new(command: Command, platform: &dyn Platform, profile: &Profile) -> Result<Self, String> {
        let now = platform.query()?;
        let plan = plan(command, &now, profile).map_err(|refusal| refusal.to_string())?;
        Ok(Self { command, now, plan })
    }

    pub fn is_nothing(&self) -> bool {
        self.plan.actions.is_empty()
    }

    pub fn run(
        &self,
        platform: &mut dyn Platform,
        consent: Consent,
        progress: &mut dyn FnMut(Step),
    ) -> Result<Finish, String> {
        // A trava vem antes da conferência: o que ela garante precisa valer até o fim
        let _lock = platform.lock()?;
        if consent == Consent::Seen && platform.query()? != self.now {
            return Ok(Finish::Changed);
        }
        let before = platform.measure().ok();
        let unloads = self.plan.actions.iter().any(|action| matches!(action, Action::UnloadModel { .. }));
        let video = if unloads { gpu::used(platform) } else { None };
        for (completed, action) in self.plan.actions.iter().enumerate() {
            progress(Step::Action(action));
            if let Err(reason) = platform.execute(action) {
                let error = format!(
                    "falha ao {action}: {reason}. As etapas seguintes não foram executadas; veja como ficou com o status. \
                     Repetir o comando é seguro"
                );
                return Ok(Finish::Failed { completed, error });
            }
        }
        let terminated = self.plan.actions.iter().any(|action| matches!(action, Action::TerminateDistro { .. }));
        let after = if terminated {
            progress(Step::WaitingMemory);
            platform.measure_after_off()
        } else {
            platform.measure()
        };
        let vram_freed_mb = video.and_then(|before| gpu::used(platform).map(|after| before.saturating_sub(after)));
        let memory = before.zip(after.ok()).map(|(before, usage)| Memory {
            usage,
            gained_mb: before.gained_mb(&usage),
            vram_freed_mb,
            vm_still_on: terminated && usage.vm_resident_mb > 0,
        });
        Ok(Finish::Done { memory })
    }
}
