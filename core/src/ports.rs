//! O que o núcleo precisa do sistema, uma porta por assunto (decisão 0026). Quem usa um assunto só pede só a porta dele. As que têm
//! resposta padrão são as que um sistema pode não ter.

use crate::environment::ollama::Server;
use crate::maintenance::disk::{self, Disk};
use crate::memory::gpu::{Gpu, Loaded};
use crate::memory::programs::{Ended, Place, Program};
use crate::memory::ranking::Ranking;
use crate::memory::reclaim;
use crate::projects::Projects;
use crate::projects::folder::{Folder, Tool};
use crate::updates::{Failure, Reply, Version};
use crate::{Action, Glance, Snapshot, Usage};
use std::time::Duration;

/// Vale enquanto existir. O sistema a solta mesmo se o programa cair.
pub type Lock = Box<dyn std::any::Any>;

/// Ler e mudar o ambiente.
pub trait Environment {
    /// Lê o estado. Nunca liga o ambiente nem altera nada. Se algo não puder ser lido, é erro:
    /// um inventário incompleto levaria o `off` a encerrar sem avisar.
    fn query(&self) -> Result<Snapshot, String>;
    /// Consulta só pelo sistema hospedeiro, sem entrar no ambiente: não o liga nem o impede de parar.
    fn glance(&self) -> Result<Glance, String>;
    /// Imagem e tempo ativo de cada contêiner. Só informa: sem resposta, a lista vem vazia.
    fn about_containers(&self) -> Vec<(String, String)> {
        vec![]
    }
    /// O servidor do Ollama, sem ligá-lo. `None` se ele não existe neste computador.
    fn server(&self) -> Result<Option<Server>, String> {
        Ok(None)
    }
    /// Reserva o ambiente para uma operação. É erro se outro programa, ou outra janela, já estiver em uma.
    fn lock(&self) -> Result<Lock, String>;
    /// Executa uma ação do plano. O sistema só é alterado aqui, em [`MemoryReclaimer::reclaim`], em [`Programs::end`], em
    /// [`VirtualDisk::compact`] e em [`Host`](crate::preparation::setup::Host).
    fn execute(&mut self, action: &Action) -> Result<(), String>;
}

/// Medir memória, sem ligar o ambiente.
pub trait MemoryProbe {
    /// Mede o consumo, sem ligar o ambiente.
    fn measure(&self) -> Result<Usage, String>;
    /// Mede depois do `off`, dando tempo para a memória voltar: a VM só para depois de um tempo ociosa.
    fn measure_after_off(&self) -> Result<Usage, String>;
    /// Mede depois de liberar, dando tempo para a VM devolver a memória.
    fn measure_after_reclaim(&self) -> Result<Usage, String> {
        self.measure()
    }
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
}

/// Devolver memória sem fechar nada.
pub trait MemoryReclaimer {
    /// Executa uma etapa de "Liberar memória". Nunca fecha um programa nem liga o ambiente.
    fn reclaim(&mut self, step: &reclaim::Step) -> Result<reclaim::Answer, String>;
}

/// Os programas da própria conta.
pub trait Programs {
    /// Os programas da própria conta que podem ser encerrados. Nunca traz parte do sistema nem liga o ambiente.
    fn programs(&self) -> Result<Vec<Program>, String> {
        Ok(vec![])
    }
    /// Pede para todos os processos deste nome fecharem, sem forçar os que têm janela, e espera.
    fn end(&mut self, _: Place, name: &str) -> Result<Ended, String> {
        Err(format!("não há como encerrar {name} aqui"))
    }
}

/// Saber se alguém, ou algum trabalho, está usando o computador.
pub trait Activity {
    /// Há quanto tempo ninguém usa o teclado nem o mouse.
    fn keyboard_idle(&self) -> Result<Duration, String> {
        Err("não dá para saber há quanto tempo ninguém usa o computador".into())
    }
    /// Tempo de processador que o ambiente já usou, somando os núcleos. Não entra na distro.
    fn processor_used(&self) -> Result<Duration, String> {
        Err("não dá para saber se o ambiente está trabalhando".into())
    }
}

/// O disco virtual da distro.
pub trait VirtualDisk {
    /// O disco virtual da distro, sem ligá-la. `None` no Linux nativo.
    fn disk(&self) -> Result<Option<Disk>, String> {
        Ok(None)
    }
    /// Compacta o disco virtual. Recusa com a distro ligada.
    fn compact(&mut self) -> Result<(), String> {
        Err(disk::NATIVE.into())
    }
}

/// Abrir algo para a pessoa usar.
pub trait Launcher {
    /// Abre a ferramenta em uma pasta dos projetos, em um terminal da pessoa, sem esperar. Recusa com a distro desligada: abrir a ligaria.
    fn open(&self, _: &Folder, _: Tool) -> Result<(), String> {
        Err("não há como abrir um terminal aqui".into())
    }
}

/// Os repositórios Git da pessoa.
pub trait Repositories {
    /// Acha e lê todos os de `~/projetos`, sem alterar nenhum e sem usar a rede. O que não der para ler vem com o motivo. Recusa com a distro
    /// desligada: ler a ligaria.
    fn repositories(&self) -> Result<Projects, String> {
        Err("não há como ler os projetos aqui".into())
    }
}

/// As versões publicadas. É a única porta que usa a internet, e só quando a pessoa pede. Não depende de perfil nem do ambiente, e por isso fica
/// fora de [`Platform`].
pub trait Releases {
    /// A lista pública, do jeito que veio. Nada da pessoa nem do computador vai no pedido.
    fn releases(&self) -> Result<Reply, Failure>;
    /// Abre a página de uma versão no navegador.
    fn open_page(&self, version: Version) -> Result<(), String>;
}

/// Um sistema inteiro: todas as portas. Para quem usa várias ao mesmo tempo, como o ciclo e as janelas.
pub trait Platform:
    Environment + MemoryProbe + MemoryReclaimer + Programs + Activity + VirtualDisk + Launcher + Repositories
{
}

impl<T> Platform for T where
    T: Environment + MemoryProbe + MemoryReclaimer + Programs + Activity + VirtualDisk + Launcher + Repositories
{
}
