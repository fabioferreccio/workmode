//! Regras do Workmode. Nada aqui toca no sistema: quem consulta e altera são as portas de [`ports`].
//!
//! Uma pasta por contexto (decisão 0026). `profile`, `ports` e `text` servem a todos.

pub mod automation;
pub mod environment;
pub mod maintenance;
pub mod memory;
pub mod ports;
pub mod preparation;
pub mod profile;
pub mod projects;
pub mod text;
pub mod updates;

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
pub use ports::{
    Activity, Environment, Launcher, Lock, MemoryProbe, MemoryReclaimer, Platform, Programs, Releases, Repositories,
    VirtualDisk,
};
pub use profile::{Mode, Profile};
pub use projects::folder::{Folder, Tool};
pub use projects::{Project, Projects};
