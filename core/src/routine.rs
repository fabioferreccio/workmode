//! Quando pausar ou desligar sozinho: depois de um tempo sem uso ou em um horário. Só decide; quem age é a bandeja, pelo mesmo ciclo dos
//! botões (decisão 0023).

use serde::{Deserialize, Serialize};
use std::time::Duration;

/// O que fazer na hora. Desligar com sessão aberta vira pausa, a menos que a pessoa tenha permitido.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Act {
    #[default]
    Pause,
    Off,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Days {
    /// De segunda a sexta.
    #[default]
    Weekdays,
    All,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Idle {
    pub on: bool,
    pub minutes: u32,
    pub act: Act,
}

impl Default for Idle {
    fn default() -> Self {
        Self { on: false, minutes: 30, act: Act::Pause }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Daily {
    pub on: bool,
    /// "19:00".
    pub time: String,
    pub days: Days,
    pub act: Act,
}

impl Default for Daily {
    fn default() -> Self {
        Self { on: false, time: "19:00".into(), days: Days::Weekdays, act: Act::Pause }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Automation {
    pub idle: Idle,
    pub daily: Daily,
    /// A pessoa aceitou que o desligamento automático feche terminais, editores e agentes.
    pub off_with_sessions: bool,
}

/// Menos que isto pausaria em um café; mais que isto é melhor usar o horário.
const MINUTES: std::ops::RangeInclusive<u32> = 5..=720;

impl Automation {
    pub fn check(&self) -> Result<(), String> {
        if !MINUTES.contains(&self.idle.minutes) {
            return Err(format!("o tempo sem uso vai de {} a {} minutos", MINUTES.start(), MINUTES.end()));
        }
        minute(&self.daily.time).map(|_| ()).ok_or("o horário precisa ser como 19:00".into())
    }

    /// Uma linha curta para o rodapé. `None` com tudo desligado.
    pub fn summary(&self) -> Option<String> {
        let name = |act| if act == Act::Pause { "Pausa" } else { "Desliga" };
        let idle = self.idle.on.then(|| format!("{} após {} min sem uso", name(self.idle.act), self.idle.minutes));
        let daily = self.daily.on.then(|| format!("{} às {}", name(self.daily.act), self.daily.time));
        let all: Vec<_> = idle.into_iter().chain(daily).collect();
        (!all.is_empty()).then(|| all.join(" · "))
    }

    /// O que vale hoje, para ler no terminal.
    pub fn lines(&self) -> Vec<String> {
        let name = |act| match act {
            Act::Pause => "pausa",
            Act::Off if self.off_with_sessions => "desliga, mesmo com sessões abertas",
            Act::Off => "desliga; com sessão aberta, só pausa",
        };
        let days = if self.daily.days == Days::All { "todos os dias" } else { "de segunda a sexta" };
        vec![
            match &self.idle {
                idle if idle.on => format!("Sem uso: depois de {} minutos, {}.", idle.minutes, name(idle.act)),
                _ => "Sem uso: não faz nada.".into(),
            },
            match &self.daily {
                daily if daily.on => format!("Horário: às {}, {days}, {}.", daily.time, name(daily.act)),
                _ => "Horário: não faz nada.".into(),
            },
        ]
    }
}

/// O minuto do dia de "19:00".
fn minute(time: &str) -> Option<u16> {
    let (hour, minute) = time.split_once(':').filter(|(hour, minute)| hour.len() == 2 && minute.len() == 2)?;
    let (hour, minute) = (hour.parse::<u16>().ok()?, minute.parse::<u16>().ok()?);
    (hour < 24 && minute < 60).then_some(hour * 60 + minute)
}

/// O relógio da parede, no fuso da pessoa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clock {
    /// Só para comparar: 20270131.
    pub day: u32,
    /// Segunda é 1, e domingo, 7.
    pub weekday: u8,
    /// Minuto do dia.
    pub minute: u16,
}

/// Teclado e mouse parados por menos que isto é estar usando.
const USING: Duration = Duration::from_secs(60);
/// Um intervalo maior que isto entre duas medidas é o computador que dormiu.
const ASLEEP: Duration = Duration::from_secs(5 * 60);
/// Atraso aceito no horário. Quem abre o computador às 22 h não quer o ambiente pausado pela rotina das 19 h.
const LATE: u16 = 15;
/// O ambiente está trabalhando, sem ninguém no teclado, se usar mais do que esta fração de um núcleo: um quarto.
const BUSY: u32 = 4;

/// O que a bandeja lembra entre uma medida e outra.
#[derive(Debug, Default)]
pub struct Routine {
    last: Option<Clock>,
    /// Quando mediu pela última vez, e o processador que o ambiente já tinha usado.
    measured: Option<(Duration, Duration)>,
    /// Desde quando ninguém usa o computador e o ambiente está parado.
    quiet: Option<Duration>,
    /// Já agiu nesta ausência: só a volta da pessoa libera outra.
    spent: bool,
}

impl Routine {
    /// Passou do horário desde a última pergunta. Cada passagem vale uma vez.
    pub fn daily(&mut self, rule: &Daily, now: Clock) -> bool {
        let last = self.last.replace(now);
        let (Some(last), Some(wanted)) = (last, minute(&rule.time)) else { return false };
        let day = rule.days == Days::All || now.weekday <= 5;
        let crossed =
            (last.day, last.minute) < (now.day, wanted) && now.minute >= wanted && now.minute - wanted <= LATE;
        rule.on && day && crossed
    }

    /// Ninguém no teclado **e** o ambiente parado pelo tempo todo. `used` só é chamado com a pessoa ausente: medir tem custo.
    pub fn idle(
        &mut self,
        rule: &Idle,
        now: Duration,
        keyboard: Duration,
        used: impl FnOnce() -> Result<Duration, String>,
    ) -> Result<bool, String> {
        if keyboard < USING {
            self.rest();
            self.spent = false;
            return Ok(false);
        }
        if self.spent {
            return Ok(false);
        }
        let used = used()?;
        if let Some((before, already)) = self.measured.replace((now, used)) {
            let passed = now.saturating_sub(before);
            if passed > ASLEEP || used.saturating_sub(already) * BUSY > passed {
                self.quiet = None;
            }
        }
        let quiet = now.saturating_sub(*self.quiet.get_or_insert(now));
        self.spent = quiet.min(keyboard) >= Duration::from_secs(60 * u64::from(rule.minutes));
        Ok(self.spent)
    }

    /// O ambiente não está em um estado que interesse: a contagem recomeça quando ele voltar.
    pub fn rest(&mut self) {
        (self.measured, self.quiet) = (None, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: u64 = 60;

    /// Mede a cada minuto. `keyboard` e `cores` dão, para cada minuto, há quanto tempo ninguém digita e os núcleos em uso.
    fn first(minutes: u64, keyboard: impl Fn(u64) -> u64, cores: impl Fn(u64) -> f64) -> Option<u64> {
        let (mut routine, mut used) = (Routine::default(), Duration::ZERO);
        let rule = Idle { on: true, ..Idle::default() };
        (0..minutes).find(|now| {
            used += Duration::from_secs_f64(60.0 * cores(*now));
            let at = Duration::from_secs(now * MINUTE);
            routine.idle(&rule, at, Duration::from_secs(keyboard(*now) * MINUTE), || Ok(used)).unwrap()
        })
    }

    #[test]
    fn so_age_sem_ninguem_e_com_o_ambiente_parado_o_tempo_todo() {
        assert_eq!(first(100, |now| now, |_| 0.05), Some(31));
        // Já fazia tempo sem ninguém quando a medida começou: o ambiente também precisa ficar parado
        assert_eq!(first(100, |now| now + 500, |_| 0.05), Some(30));
        // Digitando de vez em quando, nunca
        assert_eq!(first(300, |now| now % 29, |_| 0.05), None);
        // Uma compilação ou um agente trabalhando sem ninguém segura a pausa, e a contagem recomeça no fim
        assert_eq!(first(300, |now| now, |_| 0.5), None);
        assert_eq!(first(300, |now| now, |now| if now < 100 { 1.0 } else { 0.05 }), Some(129));
    }
    #[test]
    fn age_uma_vez_por_ausencia_e_dormir_nao_conta() {
        let (mut routine, rule) = (Routine::default(), Idle { on: true, minutes: 5, act: Act::Pause });
        let mut ask = |minute: u64, keyboard: u64| {
            let (at, keyboard) = (Duration::from_secs(minute * MINUTE), Duration::from_secs(keyboard * MINUTE));
            routine.idle(&rule, at, keyboard, || Ok(Duration::ZERO)).unwrap()
        };
        assert_eq!((1..60).filter(|now| ask(*now, *now)).count(), 1);
        assert!(!ask(60, 0));
        assert_eq!((61..90).filter(|now| ask(*now, now - 60)).count(), 1);
        assert!(!ask(90, 0) && !ask(92, 2));
        // Oito horas depois, ao acordar: recomeça
        assert!(!ask(570, 480) && !ask(574, 484) && ask(575, 485));
    }
    #[test]
    fn usando_o_computador_nem_mede_o_ambiente() {
        let used = || -> Result<Duration, String> { panic!("não precisa") };
        assert_eq!(Routine::default().idle(&Idle::default(), Duration::ZERO, Duration::from_secs(5), used), Ok(false));
    }
    #[test]
    fn horario_vale_uma_vez_por_dia_e_so_se_a_bandeja_viu_passar() {
        let at = |day, weekday, hour: u16, minute| Clock { day, weekday, minute: hour * 60 + minute };
        let fires = |rule: &Daily, clocks: &[Clock]| {
            let mut routine = Routine::default();
            clocks.iter().map(|clock| routine.daily(rule, *clock)).collect::<Vec<_>>()
        };
        let rule = Daily { on: true, ..Daily::default() };
        let friday = [at(1, 5, 18, 59), at(1, 5, 19, 0), at(1, 5, 19, 1)];
        assert_eq!(fires(&rule, &friday), [false, true, false]);
        assert_eq!(fires(&Daily { on: false, ..rule.clone() }, &friday), [false; 3]);
        // Aberta às 19:05, não é ela que pausa. Acordou às 22 h, também não
        assert_eq!(fires(&rule, &[at(1, 5, 19, 5), at(1, 5, 19, 6)]), [false; 2]);
        assert_eq!(fires(&rule, &[at(1, 5, 18, 0), at(1, 5, 22, 0)]), [false; 2]);
        let saturday = [at(2, 6, 18, 59), at(2, 6, 19, 0)];
        assert_eq!(fires(&rule, &saturday), [false; 2]);
        assert_eq!(fires(&Daily { days: Days::All, ..rule.clone() }, &saturday), [false, true]);
        let midnight = Daily { time: "00:00".into(), ..rule };
        assert_eq!(fires(&midnight, &[at(1, 4, 23, 59), at(2, 5, 0, 0)]), [false, true]);
    }
    #[test]
    fn padrao_e_desligado_so_pausa_e_valor_ruim_e_recusado() {
        let default: Automation = serde_json::from_str("{}").unwrap();
        assert_eq!(default, Automation::default());
        assert!(!default.idle.on && !default.daily.on && !default.off_with_sessions);
        assert_eq!((default.idle.act, default.daily.act, default.summary()), (Act::Pause, Act::Pause, None));
        for time in ["24:00", "9:00", "12:60", "", "ab:cd"] {
            assert!(
                Automation { daily: Daily { time: time.into(), ..Daily::default() }, ..default.clone() }
                    .check()
                    .is_err()
            );
        }
        assert!(Automation { idle: Idle { minutes: 1, ..Idle::default() }, ..default }.check().is_err());
    }
}
