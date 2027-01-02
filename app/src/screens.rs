//! O contrato com as páginas: tudo o que uma janela pode mostrar, já decidido e escrito. A página só desenha; cada `kind` é uma função em
//! `app/janela`. Os exemplos do teste das páginas saem daqui.

use crate::profiles::{Choice, Known};
use serde::Serialize;
use serde_json::Value;
use workmode_core::automation::routine::Automation;
use workmode_core::preparation::draft::{Answers, Question};
use workmode_core::preparation::setup::Item;
use workmode_core::updates::{Installed, Notes};
use workmode_core::{Command, Place, State, Way};

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Screen {
    // Preparar este computador
    Welcome {
        /// O caminho do perfil que já existe.
        existing: Option<String>,
        windows: bool,
        error: Option<String>,
    },
    Form {
        windows: bool,
        secondary: bool,
        questions: Vec<Question>,
        answers: Answers,
        errors: Vec<String>,
    },
    Review {
        items: Vec<Item>,
        /// No Linux nada é instalado: a pessoa resolve e repete.
        manual: bool,
    },
    Busy {
        text: String,
    },
    End {
        title: String,
        tone: Tone,
        lines: Vec<String>,
        items: Vec<Item>,
        /// Respostas possíveis: `retry`, `back` ou `forget`. Fechar sempre cabe.
        buttons: Vec<&'static str>,
    },
    // Detalhes
    Details(Box<Details>),
    /// No lugar de "Detalhes", quando não dá para consultar.
    #[serde(rename = "details")]
    Problem(Problem),
    /// A consulta automática: troca a tela sem tirar nada do lugar.
    Fresh {
        screen: Box<Self>,
    },
    /// A consulta automática não trouxe resposta: a tela fica como está.
    Same,
    /// Uma etapa em andamento, com a tela à vista e desabilitada.
    Progress {
        text: String,
    },
    /// A pergunta antes de desligar.
    Confirm {
        lines: Vec<String>,
    },
    // Configurações
    Settings(Box<Settings>),
    // Projetos
    Projects(Box<Projects>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Tone {
    Ok,
    Info,
    Warning,
    Error,
}

/// O que aconteceu com o último pedido da pessoa.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub tone: Tone,
    pub text: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<Change>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Aparece na aba do disco, em destaque.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compacted: Option<Compacted>,
}

impl Outcome {
    pub fn new(tone: Tone, text: impl Into<String>) -> Self {
        Self { tone, text: text.into(), changes: vec![], steps: vec![], note: None, compacted: None }
    }
    pub fn ok(text: impl Into<String>) -> Self {
        Self::new(Tone::Ok, text)
    }
    pub fn error(text: impl Into<String>) -> Self {
        Self::new(Tone::Error, text)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    pub title: String,
    pub before: String,
    pub after: String,
    pub change: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Compacted {
    pub before: String,
    pub after: String,
    pub freed: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub state: &'static str,
    pub label: &'static str,
    pub error: String,
    /// Não é defeito: falta criar ou escolher um perfil, e a tela oferece isso.
    pub no_profile: bool,
    pub result: Option<Outcome>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    pub state: State,
    pub label: String,
    /// O perfil em uso.
    pub profile: String,
    pub profiles: Vec<Choice>,
    /// A regra ligada, em uma linha.
    pub automation: Option<String>,
    pub notes: Vec<String>,
    /// Ligado, mas pela metade: as observações dizem o que o "on" resolve, e o rodapé só traz pausar e desligar.
    pub incomplete: bool,
    pub offers: Vec<Command>,
    /// Dá para abrir um terminal sem ligar o ambiente.
    pub terminal: bool,
    pub meters: Vec<Meter>,
    pub heavy: Heavy,
    /// Vazio no Linux nativo, onde o Workmode não as lê: dizer "nenhuma" seria falso.
    pub sessions: Option<Vec<Line>>,
    pub containers: Vec<Container>,
    pub models: Vec<Line>,
    pub ollama: Option<Server>,
    pub services: Vec<String>,
    pub other_distros: Vec<String>,
    pub disk: Disk,
    /// Nada aberto: no lugar das listas, só esta frase.
    pub calm: Option<&'static str>,
    pub result: Option<Outcome>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Meter {
    pub title: &'static str,
    pub value: String,
    pub caption: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<String>,
    /// Sem ele, não há barra.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percent: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tone: Option<Tone>,
    /// Não há o que medir.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    pub name: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Container {
    pub name: String,
    pub detail: Option<String>,
    /// Não é dos serviços do perfil: o "on" não o traz de volta.
    pub foreign: bool,
}

/// Quem mais ocupa memória.
#[derive(Debug, Clone, Serialize)]
pub struct Heavy {
    pub lists: Vec<HeavyList>,
    pub cache: Option<String>,
    pub problems: Vec<String>,
    pub hint: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeavyList {
    pub title: &'static str,
    pub place: Place,
    /// Onde, no meio de uma frase: "no Windows".
    pub origin: &'static str,
    /// O que dizer sem nenhum item.
    pub empty: &'static str,
    pub items: Vec<HeavyItem>,
    /// O que se perde ao encerrar um deles.
    pub end_note: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct HeavyItem {
    pub name: String,
    pub detail: String,
    /// O que dá para fazer com ele.
    pub action: Option<Way>,
    pub mb: u64,
}

/// O servidor do Ollama.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    pub running: bool,
    /// Não respondeu.
    pub unknown: bool,
    /// Por que não dá para ligá-lo ou pará-lo daqui.
    pub refusal: Option<String>,
    /// O que acontece com os modelos carregados, depois do nome deles.
    pub stop_note: &'static str,
}

/// O disco virtual da distro. Sem `size`, só há o motivo.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Disk {
    pub path: Option<String>,
    pub size: Option<String>,
    pub drive: Option<String>,
    pub free: Option<String>,
    /// Desligar o ambiente resolve.
    pub must_be_off: bool,
    /// Por que não compactar agora.
    pub refusal: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Settings {
    /// A aba em que a janela abre.
    pub tab: &'static str,
    pub windows: bool,
    pub saved: Saved,
    /// O que a pessoa mudou e ainda não salvou, do jeito que a página mandou.
    pub draft: Value,
    pub profiles: Vec<Known>,
    pub ollama: Option<OllamaChoice>,
    pub installed: Installed,
    /// A última consulta. Vazio até a pessoa pedir.
    pub update: Option<UpdateAnswer>,
    /// Esta tela é a resposta à consulta: a atenção vai para ela.
    pub checked: bool,
    pub result: Option<Outcome>,
}

/// O que a consulta de versões trouxe.
#[derive(Debug, Clone, Serialize)]
pub struct UpdateAnswer {
    pub tone: Tone,
    pub text: String,
    /// Só com versão mais nova.
    pub notes: Option<Notes>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    pub startup: bool,
    pub turn_on: bool,
    pub prereleases: bool,
    pub automation: Automation,
}

/// Quem cuida do servidor do Ollama.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OllamaChoice {
    /// `workmode` ou `system`. Vazio quando ele não inicia sozinho e ninguém cuida dele.
    pub choice: &'static str,
    /// Voltou a iniciar com o sistema depois de a pessoa escolher o Workmode.
    pub came_back: bool,
    pub system_wide: bool,
    pub refusal: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Projects {
    /// Vazio se não deu para saber: a lista vale assim mesmo.
    pub state: Option<State>,
    pub label: String,
    /// O perfil em uso.
    pub profile: String,
    /// A distro está desligada, e por isso nada foi lido.
    pub off: bool,
    /// No lugar da lista.
    pub problem: Option<String>,
    pub no_profile: bool,
    pub lazygit: bool,
    pub notes: Vec<String>,
    /// Para os filtros. `changed` inclui os que têm conflito.
    pub total: usize,
    pub changed: usize,
    pub conflicts: usize,
    /// Já em ordem.
    pub areas: Vec<Area>,
    /// Refaz a tela sem tirar nada do lugar: a pessoa voltou para a janela.
    pub quiet: bool,
    pub result: Option<Outcome>,
}

/// Os projetos de uma área. Nunca se misturam com os de outra.
#[derive(Debug, Clone, Serialize)]
pub struct Area {
    /// Vazio para os que ficam fora de qualquer área.
    pub name: String,
    pub title: String,
    pub projects: Vec<Row>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Row {
    pub name: String,
    /// O que a página devolve para abrir. O programa confere se está na lista.
    pub path: String,
    /// A branch ou o commit solto.
    pub head: String,
    pub loose: bool,
    pub tone: Tone,
    pub changed: bool,
    pub conflict: bool,
    pub counts: Vec<Count>,
    /// O estado por extenso ou, sem leitura, o motivo.
    pub summary: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Count {
    /// "~3".
    pub text: String,
    /// "3 alterados", para o leitor de tela.
    pub label: String,
    pub tone: Tone,
}

#[cfg(test)]
#[path = "screens_tests.rs"]
mod tests;
