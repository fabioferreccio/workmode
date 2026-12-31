//! Acompanhar o ambiente sem atrapalhar. Ver contêineres e sessões exige entrar na distro, e entrar reinicia a contagem de
//! ociosidade: feito em laço, manteria ligada para sempre uma distro que ia parar sozinha.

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
    /// Na consulta leve, "ligado" não afirma se está pausado.
    pub state: State,
    pub usage: Usage,
    pub notes: Vec<String>,
    /// Só na consulta completa.
    pub snapshot: Option<Snapshot>,
}

#[derive(Debug, Default)]
pub struct Watch {
    /// A última consulta foi completa e mostrou que o Workmode mantém a distro ligada.
    held: bool,
}

impl Watch {
    /// A consulta automática só entra na distro que já não ia parar sozinha.
    pub fn next(&self) -> Look {
        if self.held { Look::Full } else { Look::Light }
    }

    /// Com outra operação em andamento, a consulta é sempre leve, e a próxima volta a ser como seria.
    pub fn look(&mut self, look: Look, platform: &dyn Platform, profile: &Profile) -> Result<View, String> {
        let held = std::mem::take(&mut self.held);
        // Entrar na distro enquanto outro programa a desliga poderia ligá-la de novo
        let busy = platform.lock().is_err();
        let usage = platform.measure()?;
        let glance = if look == Look::Full && !busy { None } else { Some(platform.glance()?) };
        // No Linux nativo não há distro para acordar: a consulta completa é sempre segura
        let Some(Glance { distro, other_distros }) = glance.filter(|glance| glance.distro != Distro::Native) else {
            let now = platform.query()?;
            self.held = now.distro == Distro::Running && now.held;
            let notes = now.notes(profile, &usage);
            return Ok(View { state: now.state(profile), usage, notes, snapshot: Some(now) });
        };
        if distro == Distro::Running {
            self.held = held && busy;
            return Ok(View { state: State::On, usage, notes: vec![], snapshot: None });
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
        };
        Ok(View { state: State::Off, usage, notes: stopped.notes(profile, &usage), snapshot: None })
    }
}
