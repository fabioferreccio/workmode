use crate::{Command, Profile};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Distro {
    Missing,
    Stopped,
    Running,
    /// Não há distro: o ambiente está direto no Linux, que não é ligado nem encerrado pelo Workmode.
    Native,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Off,
    On,
    Paused,
}

impl State {
    /// As ações que fazem sentido agora. O menu e as janelas mostram só estas (decisão 0019).
    pub fn offers(self) -> &'static [Command] {
        match self {
            Self::On => &[Command::Pause, Command::Off],
            Self::Paused => &[Command::On, Command::Off],
            Self::Off => &[Command::On],
        }
    }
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
    /// Só os que estão rodando. No Linux nativo, inclui os que não são do perfil.
    pub containers: Vec<Container>,
    pub sessions: Vec<Session>,
    /// Serviços da conta que o perfil declara e que estão ativos. Só no Linux nativo.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub services: Vec<String>,
    /// Modelos do Ollama carregados na memória.
    pub models: Vec<String>,
    /// O servidor do Ollama está ligado. Só quando o Workmode cuida dele: sem isso, o ligar e o desligar não mexem nele.
    #[serde(rename = "ollamaServer", skip_serializing_if = "Option::is_none")]
    pub server: Option<bool>,
}

impl Snapshot {
    /// "Pausado" só existe quando o perfil tem serviços: sem eles, não há o que pausar.
    /// No Linux nativo, só os serviços da conta distinguem pausado de desligado: o `pause` não os para.
    pub fn state(&self, profile: &Profile) -> State {
        if self.distro == Distro::Native {
            let on = self.containers.iter().any(|container| profile.owns(container));
            return match (on, self.services.is_empty()) {
                (true, _) => State::On,
                (false, true) => State::Off,
                (false, false) if profile.lifecycle.compose_files.is_empty() => State::On,
                (false, false) => State::Paused,
            };
        }
        if self.distro != Distro::Running {
            State::Off
        } else if self.containers.is_empty() && !profile.lifecycle.compose_files.is_empty() {
            State::Paused
        } else {
            State::On
        }
    }

    /// O que o estado sozinho não diz: ambiente pela metade, por falha ou uso manual, e o que fazer.
    pub fn notes(&self, profile: &Profile, usage: &Usage) -> Vec<String> {
        let mut notes = Vec::new();
        let distro = profile.distro();
        match self.distro {
            Distro::Missing => notes.push(format!("a distro {distro} não está instalada; rode antes o setup")),
            Distro::Stopped if usage.vm_resident_mb > 0 && self.other_distros.is_empty() => notes.push(format!(
                "a distro parou, mas a VM do WSL ainda ocupa {} MB; ela costuma parar sozinha em 1 minuto",
                usage.vm_resident_mb
            )),
            Distro::Stopped => {}
            Distro::Running => {
                if !self.held {
                    notes.push(format!(
                        "nada mantém a distro {distro} ligada: ela pode parar ao fechar o último terminal; ligar o ambiente resolve"
                    ));
                }
                // Sem nenhum contêiner, o estado já é "pausado"
                if !self.containers.is_empty() {
                    notes.extend(self.missing_services(profile));
                }
            }
            Distro::Native => {
                // Pausado ou desligado, a falta de contêiner é esperada; desligado, a de serviço da conta também
                let state = self.state(profile);
                if state == State::On {
                    notes.extend(self.missing_services(profile));
                }
                if state != State::Off {
                    let missing = profile.lifecycle.user_services.iter().filter(|name| !self.services.contains(name));
                    notes.extend(
                        missing.map(|name| format!("o serviço {name} não está rodando; ligar o ambiente resolve")),
                    );
                }
            }
        }
        if self.state(profile) == State::Off {
            if !self.other_distros.is_empty() {
                notes.push(format!("a VM do WSL segue ligada por outra distro ({})", self.other_distros.join(", ")));
            }
            if !self.models.is_empty() {
                notes.push("há modelo do Ollama na memória; ele sai sozinho depois de um tempo sem uso, ou na hora com \"workmode off\"".into());
            }
        }
        notes
    }

    fn missing_services(&self, profile: &Profile) -> Vec<String> {
        let is_up = |file: &&String| self.containers.iter().any(|c| c.compose_file.as_ref() == Some(*file));
        let missing = profile.lifecycle.compose_files.iter().filter(|file| !is_up(file));
        missing.map(|file| format!("os serviços de {file} não estão rodando; ligar o ambiente resolve")).collect()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    /// Memória disponível no sistema hospedeiro. É a medida que decide a meta (decisão 0006).
    pub available_mb: u64,
    /// Memória total do computador.
    pub total_mb: u64,
    pub vm_resident_mb: u64,
    pub vm_private_mb: u64,
    /// Soma dos contêineres. Só no Linux nativo, onde não há VM.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub containers_mb: Option<u64>,
}

impl Usage {
    /// Quanto a memória disponível variou de `self` até `later`. Pode ser negativo.
    pub fn gained_mb(&self, later: &Usage) -> i64 {
        later.available_mb as i64 - self.available_mb as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes(change: impl Fn(&mut Snapshot), vm_resident_mb: u64) -> String {
        let mut profile = Profile::example();
        profile.lifecycle.compose_files = vec!["/a.yaml".into(), "/b.yaml".into()];
        let mut now = Snapshot {
            distro: Distro::Stopped,
            held: false,
            inside_distro: false,
            other_distros: vec![],
            containers: vec![],
            sessions: vec![],
            services: vec![],
            models: vec![],
            server: None,
        };
        change(&mut now);
        now.notes(&profile, &Usage { available_mb: 8000, vm_resident_mb, ..Usage::default() }).join("\n")
    }
    fn up(file: &str) -> Container {
        Container { name: "x".into(), compose_file: Some(file.into()) }
    }

    #[test]
    fn cada_estado_so_oferece_o_que_cabe_nele() {
        assert_eq!(State::On.offers(), [Command::Pause, Command::Off]);
        assert_eq!(State::Paused.offers(), [Command::On, Command::Off]);
        assert_eq!(State::Off.offers(), [Command::On]);
    }
    #[test]
    fn ambiente_inteiro_desligado_ligado_ou_pausado_nao_tem_observacao() {
        assert_eq!(notes(|_| {}, 0), "");
        let running = |now: &mut Snapshot| (now.distro, now.held) = (Distro::Running, true);
        assert_eq!(notes(running, 2000), "");
        let all = |now: &mut Snapshot| {
            running(now);
            now.containers = vec![up("/a.yaml"), up("/b.yaml")];
        };
        assert_eq!(notes(all, 2000), "");
    }
    #[test]
    fn no_linux_so_conta_o_que_e_do_perfil() {
        let native = |containers: Vec<Container>, models: Vec<String>| {
            notes(
                |now| (now.distro, now.containers, now.models) = (Distro::Native, containers.clone(), models.clone()),
                0,
            )
        };
        assert_eq!(native(vec![], vec![]), "");
        assert_eq!(native(vec![up("/outro.yaml")], vec![]), "", "o que não é do perfil não é ambiente pela metade");
        assert_eq!(native(vec![up("/a.yaml"), up("/b.yaml")], vec!["m".into()]), "");
        let partial = native(vec![up("/a.yaml")], vec![]);
        assert!(
            partial.contains("/b.yaml") && !partial.contains("/a.yaml") && !partial.contains("distro"),
            "{partial}"
        );
        assert!(native(vec![], vec!["m".into()]).contains("Ollama"));
    }
    #[test]
    fn servicos_da_conta_distinguem_pausado_de_desligado() {
        let mut profile = Profile::example();
        profile.lifecycle.compose_files = vec!["/a.yaml".into()];
        profile.lifecycle.user_services = vec!["x.service".into(), "y.service".into()];
        let now = |containers: &[&str], services: &[&str]| Snapshot {
            distro: Distro::Native,
            held: false,
            inside_distro: false,
            other_distros: vec![],
            containers: containers.iter().map(|file| up(file)).collect(),
            sessions: vec![],
            services: services.iter().map(|name| name.to_string()).collect(),
            models: vec![],
            server: None,
        };
        let both = ["x.service", "y.service"];
        let look = |now: Snapshot, profile: &Profile| (now.state(profile), now.notes(profile, &Usage::default()).len());
        assert_eq!(look(now(&["/a.yaml"], &both), &profile), (State::On, 0));
        assert_eq!(look(now(&["/a.yaml"], &[]), &profile), (State::On, 2));
        assert_eq!(look(now(&[], &both), &profile), (State::Paused, 0));
        assert_eq!(look(now(&[], &["x.service"]), &profile), (State::Paused, 1));
        assert_eq!(look(now(&[], &[]), &profile), (State::Off, 0));
        profile.lifecycle.compose_files.clear();
        assert_eq!(look(now(&[], &both), &profile), (State::On, 0), "sem contêiner no perfil, não há o que pausar");
    }
    #[test]
    fn ambiente_pela_metade_e_explicado() {
        assert!(notes(|now| now.distro = Distro::Missing, 0).contains("não está instalada"));
        assert!(notes(|_| {}, 1800).contains("ainda ocupa 1800 MB"));
        assert!(notes(|now| now.models = vec!["m".into()], 0).contains("Ollama"));
        let other = notes(|now| now.other_distros = vec!["Debian".into()], 1800);
        assert!(other.contains("outra distro (Debian)") && !other.contains("1 minuto"), "{other}");
        let partial = notes(
            |now| {
                now.distro = Distro::Running;
                now.containers = vec![up("/a.yaml")];
            },
            2000,
        );
        assert!(partial.contains("nada mantém") && partial.contains("/b.yaml") && !partial.contains("/a.yaml"));
    }
}
