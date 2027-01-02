//! Regras do Workmode. Nada aqui toca no sistema: quem consulta e altera é uma [`Platform`].

pub mod cycle;
pub mod draft;
pub mod gpu;
pub mod inventory;
pub mod plan;
pub mod profile;
pub mod ranking;
pub mod reclaim;
pub mod setup;
pub mod single;
pub mod state;
pub mod text;
pub mod watch;

pub use cycle::{Consent, Finish, Memory, Prepared, Step};
pub use gpu::{Gpu, Loaded, Vram};
pub use plan::{Action, Command, Plan, Refusal, plan};
pub use profile::{Mode, Profile};
pub use ranking::{Heavy, Ranking};
pub use reclaim::Reclaimed;
pub use single::{Ended, Place, Program, Target, Way};
pub use state::{Container, Distro, Session, SessionKind, Snapshot, State, Usage};
pub use watch::{Glance, Look, View, Watch};

/// Vale enquanto existir. O sistema a solta mesmo se o programa cair.
pub type Lock = Box<dyn std::any::Any>;

/// O que cada sistema precisa oferecer.
pub trait Platform {
    /// Lê o estado. Nunca liga o ambiente nem altera nada. Se algo não puder ser lido, é erro:
    /// um inventário incompleto levaria o `off` a encerrar sem avisar.
    fn query(&self) -> Result<Snapshot, String>;
    /// Consulta só pelo sistema hospedeiro, sem entrar no ambiente: não o liga nem o impede de parar.
    fn glance(&self) -> Result<Glance, String>;
    /// Mede o consumo, sem ligar o ambiente.
    fn measure(&self) -> Result<Usage, String>;
    /// Mede depois do `off`, dando tempo para a memória voltar: a VM só para depois de um tempo ociosa.
    fn measure_after_off(&self) -> Result<Usage, String>;
    /// Quanto cada modelo carregado ocupa. Só informa: sem resposta, a lista vem vazia.
    fn loaded(&self) -> Vec<Loaded> {
        vec![]
    }
    /// As placas de vídeo NVIDIA. Vazio se não houver; é erro se há e ela não respondeu.
    fn gpus(&self) -> Result<Vec<Gpu>, String> {
        Ok(vec![])
    }
    /// Quem mais ocupa memória, sem ligar o ambiente. Só informa: o que não der para medir vira aviso.
    fn ranking(&self) -> Ranking {
        Ranking::default()
    }
    /// Reserva o ambiente para uma operação. É erro se outro programa, ou outra janela, já estiver em uma.
    fn lock(&self) -> Result<Lock, String>;
    /// Executa uma ação do plano. O sistema só é alterado aqui, em [`Self::reclaim`] e em [`Self::end`].
    fn execute(&mut self, action: &Action) -> Result<(), String>;
    /// Executa uma etapa de "Liberar memória". Nunca fecha um programa nem liga o ambiente.
    fn reclaim(&mut self, step: &reclaim::Step) -> Result<reclaim::Answer, String>;
    /// Os programas da própria conta que podem ser encerrados. Nunca traz parte do sistema nem liga o ambiente.
    fn programs(&self) -> Result<Vec<Program>, String> {
        Ok(vec![])
    }
    /// Pede para todos os processos deste nome fecharem, sem forçar os que têm janela, e espera.
    fn end(&mut self, _: Place, name: &str) -> Result<Ended, String> {
        Err(format!("não há como encerrar {name} aqui"))
    }
    /// Mede depois de liberar, dando tempo para a VM devolver a memória.
    fn measure_after_reclaim(&self) -> Result<Usage, String> {
        self.measure()
    }
}
