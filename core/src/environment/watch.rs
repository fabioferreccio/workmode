//! Acompanhar o ambiente sem atrapalhar. Ver contêineres e sessões exige entrar na distro, e entrar reinicia a contagem de
//! ociosidade: feito em laço, manteria ligada para sempre uma distro que ia parar sozinha.
//! Ela para em menos de um minuto sem uso, e por isso só vale entrar de novo muito depois.

use crate::{Distro, Platform, Profile, Snapshot, State, Usage};

/// O que dá para saber só pelo sistema hospedeiro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Glance {
    pub distro: Distro,
    pub other_distros: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Light,
    Full,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub state: State,
    pub usage: Usage,
    pub notes: Vec<String>,
    /// Só na consulta completa.
    pub snapshot: Option<Snapshot>,
}

/// Consultas leves entre duas completas, em uma distro que o Workmode não mantém ligada. A bandeja faz uma por minuto.
const RECHECK: u32 = 10;

#[derive(Debug, Default)]
pub struct Watch {
    /// A última consulta foi completa e mostrou que o Workmode mantém a distro ligada.
    held: bool,
    /// O que a última completa mostrou, e quantas leves vieram depois. Vale enquanto a distro continuar ligada.
    seen: Option<(State, Vec<String>, u32)>,
}

impl Watch {
    /// A consulta automática só entra na distro que já não ia parar sozinha.
    pub fn next(&self) -> Look {
        if self.held { Look::Full } else { Look::Light }
    }

    /// A leve também entra na distro ao vê-la ligada pela primeira vez e, depois, só de vez em quando: é o que separa "ligado" de
    /// "pausado" e percebe o que mudou por fora.
    ///
    /// Com outra operação em andamento, a consulta é sempre leve, e a próxima volta a ser como seria.
    pub fn look(&mut self, look: Look, platform: &dyn Platform, profile: &Profile) -> Result<View, String> {
        let held = std::mem::take(&mut self.held);
        let seen = self.seen.take();
        // Entrar na distro enquanto outro programa a desliga poderia ligá-la de novo
        let busy = platform.lock().is_err();
        let usage = platform.measure()?;
        let glance = if look == Look::Full && !busy { None } else { Some(platform.glance()?) };
        // No Linux nativo não há distro para acordar: a consulta completa é sempre segura
        let glance = glance.filter(|glance| glance.distro != Distro::Native);
        let running = glance.as_ref().is_some_and(|glance| glance.distro == Distro::Running);
        let due = running && !busy && seen.as_ref().is_none_or(|(_, _, age)| *age + 1 >= RECHECK);
        let Some(Glance { distro, other_distros }) = glance.filter(|_| !due) else {
            // Se ela falhar, a próxima tentativa também espera: repetir a cada minuto seria o laço
            self.seen = Some((State::On, vec![], 0));
            let now = platform.query()?;
            let (state, notes) = (now.state(profile), now.notes(profile, &usage));
            self.held = now.distro == Distro::Running && now.held;
            self.seen = (now.distro == Distro::Running).then(|| (state, notes.clone(), 0));
            return Ok(View { state, usage, notes, snapshot: Some(now) });
        };
        if distro == Distro::Running {
            self.held = held && busy;
            let (state, notes) = match seen {
                Some((state, notes, age)) => {
                    self.seen = Some((state, notes.clone(), age + 1));
                    (state, notes)
                }
                // Só com outra operação em andamento: o nome dela não diz como o ambiente vai ficar
                None => (State::On, vec![]),
            };
            return Ok(View { state, usage, notes, snapshot: None });
        }
        let stopped = Snapshot {
            distro,
            held: false,
            inside_distro: false,
            other_distros,
            containers: vec![],
            sessions: vec![],
            services: vec![],
            models: vec![],
            server: None,
        };
        Ok(View { state: State::Off, usage, notes: stopped.notes(profile, &usage), snapshot: None })
    }
}
