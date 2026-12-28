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

    /// O que o estado sozinho não diz: ambiente pela metade, por falha ou uso manual, e o que fazer.
    pub fn notes(&self, profile: &Profile, usage: &Usage) -> Vec<String> {
        let mut notes = Vec::new();
        let distro = &profile.wsl.distro;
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
                        "nada mantém a distro {distro} ligada: ela pode parar ao fechar o último terminal; o \"on\" resolve"
                    ));
                }
                // Sem nenhum contêiner, o estado já é "pausado"
                let is_up = |file: &&String| self.containers.iter().any(|c| c.compose_file.as_ref() == Some(*file));
                for file in profile.lifecycle.compose_files.iter().filter(|file| !is_up(file)) {
                    if !self.containers.is_empty() {
                        notes.push(format!("os serviços de {file} não estão rodando; o \"on\" os sobe"));
                    }
                }
            }
        }
        if self.distro != Distro::Running {
            if !self.other_distros.is_empty() {
                notes.push(format!("a VM do WSL segue ligada por outra distro ({})", self.other_distros.join(", ")));
            }
            if !self.models.is_empty() {
                notes.push("há modelo do Ollama na memória; o \"off\" o descarrega".into());
            }
        }
        notes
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
            models: vec![],
        };
        change(&mut now);
        now.notes(&profile, &Usage { available_mb: 8000, vm_resident_mb, vm_private_mb: 0 }).join("\n")
    }
    fn up(file: &str) -> Container {
        Container { name: "x".into(), compose_file: Some(file.into()) }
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
