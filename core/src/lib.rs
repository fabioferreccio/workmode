//! Regras do Workmode. Nada aqui toca no sistema: quem consulta e altera é uma [`Platform`].
//!
//! Uma pasta por contexto (decisão 0026). `profile` e `text` servem a todos.

pub mod automation;
pub mod environment;
pub mod maintenance;
pub mod memory;
pub mod preparation;
pub mod profile;
pub mod text;

pub use environment::cycle::{Consent, Finish, Memory, Prepared, Step};
pub use environment::ollama::Server;
pub use environment::plan::{Action, Command, Plan, Refusal, plan};
pub use environment::single::Target;
pub use environment::state::{Container, Distro, Session, SessionKind, Snapshot, State, Usage};
pub use environment::watch::{Glance, Look, View, Watch};
pub use maintenance::disk::{Compacted, Disk};
pub use memory::gpu::{Gpu, Loaded, Vram};
pub use memory::programs::{Ended, Place, Program, Way};
pub use memory::ranking::{Heavy, Ranking};
pub use memory::reclaim::Reclaimed;
pub use profile::{Mode, Profile};

use maintenance::disk;
use memory::reclaim;
use std::time::Duration;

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
    /// Imagem e tempo ativo de cada contêiner. Só informa: sem resposta, a lista vem vazia.
    fn about_containers(&self) -> Vec<(String, String)> {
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
    /// Executa uma ação do plano. O sistema só é alterado aqui, em [`Self::reclaim`], em [`Self::end`] e em [`Self::compact`].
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
    /// Há quanto tempo ninguém usa o teclado nem o mouse.
    fn keyboard_idle(&self) -> Result<Duration, String> {
        Err("não dá para saber há quanto tempo ninguém usa o computador".into())
    }
    /// Tempo de processador que o ambiente já usou, somando os núcleos. Não entra na distro.
    fn processor_used(&self) -> Result<Duration, String> {
        Err("não dá para saber se o ambiente está trabalhando".into())
    }
    /// O servidor do Ollama, sem ligá-lo. `None` se ele não existe neste computador.
    fn server(&self) -> Result<Option<Server>, String> {
        Ok(None)
    }
    /// Abre o terminal da pessoa na pasta dos projetos, sem esperar. Recusa com a distro desligada: abrir a ligaria.
    fn open_terminal(&self) -> Result<(), String> {
        Err("não há como abrir um terminal aqui".into())
    }
    /// O disco virtual da distro, sem ligá-la. `None` no Linux nativo.
    fn disk(&self) -> Result<Option<Disk>, String> {
        Ok(None)
    }
    /// Compacta o disco virtual. Recusa com a distro ligada.
    fn compact(&mut self) -> Result<(), String> {
        Err(disk::NATIVE.into())
    }
    /// Mede depois de liberar, dando tempo para a VM devolver a memória.
    fn measure_after_reclaim(&self) -> Result<Usage, String> {
        self.measure()
    }
}
