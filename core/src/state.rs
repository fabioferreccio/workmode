use crate::Profile;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Distro {
    Missing,
    Stopped,
    Running,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Off,
    On,
    Paused,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Container {
    pub name: String,
    /// Arquivo do Compose que o criou, se houver.
    pub compose_file: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionKind {
    Terminal,
    Agent,
    Editor,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub kind: SessionKind,
    pub name: String,
}

/// Retrato do ambiente em um instante.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub distro: Distro,
    /// O Workmode está mantendo a distro ligada, mesmo sem terminal aberto.
    pub held: bool,
    /// O comando foi chamado de dentro da própria distro.
    pub inside_distro: bool,
    pub other_distros: Vec<String>,
    /// Só os que estão rodando.
    pub containers: Vec<Container>,
    pub sessions: Vec<Session>,
    /// Modelos do Ollama carregados na memória.
    pub models: Vec<String>,
}

impl Snapshot {
    /// "Pausado" só existe quando o perfil tem serviços: sem eles, não há o que pausar.
    pub fn state(&self, profile: &Profile) -> State {
        if self.distro != Distro::Running {
            State::Off
        } else if self.containers.is_empty() && !profile.lifecycle.compose_files.is_empty() {
            State::Paused
        } else {
            State::On
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    /// Memória disponível no sistema hospedeiro. É a medida que decide a meta (decisão 0006).
    pub available_mb: u64,
    pub vm_resident_mb: u64,
    pub vm_private_mb: u64,
}

impl Usage {
    /// Quanto a memória disponível variou de `self` até `later`. Pode ser negativo.
    pub fn gained_mb(&self, later: &Usage) -> i64 {
        later.available_mb as i64 - self.available_mb as i64
    }
}
