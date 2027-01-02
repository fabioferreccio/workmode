//! Saber se há versão mais nova. Só quando a pessoa pede, e nunca baixa nem instala (decisão 0030).
//!
//! A resposta vem de fora: dela só se aproveitam o número da versão, conferido, e as mudanças, como texto limpo e cortado.

use crate::ports::Releases;
use serde::{Serialize, Serializer};
use serde_json::Value;
use std::fmt;

/// A lista pública de versões, com pré-lançamentos. O "latest" do GitHub os deixa de fora.
pub const FEED: &str = "https://api.github.com/repos/fabioferreccio/workmode/releases?per_page=100";
/// Onde a pessoa vê todas as versões.
pub const PAGE: &str = "https://github.com/fabioferreccio/workmode/releases";

const INSTALLED: &str = include_str!("../../../VERSION");
const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");
const MAX_ITEMS: usize = 30;
const MAX_LENGTH: usize = 500;

/// Comparada número por número: a 0.10.0 é maior que a 0.9.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u32, u32, u32);

impl Version {
    /// `MAJOR.MINOR.PATCH`, e nada além disso.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.').map(|part| {
            let plain = part.bytes().all(|byte| byte.is_ascii_digit()) && (part == "0" || !part.starts_with('0'));
            part.parse().ok().filter(|_| plain)
        });
        let version = Self(parts.next()??, parts.next()??, parts.next()??);
        parts.next().is_none().then_some(version)
    }

    /// A página dela, montada aqui: o endereço que vem na resposta nunca é usado.
    pub fn page(self) -> String {
        format!("{PAGE}/tag/v{self}")
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

impl Serialize for Version {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// O que mudou em uma versão, sem formatação.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Notes {
    pub groups: Vec<Group>,
    /// Quantas mudanças ficaram de fora.
    #[serde(skip_serializing_if = "is_zero")]
    pub more: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Group {
    /// "Adicionado", "Corrigido"…
    pub title: String,
    pub items: Vec<String>,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(number: &usize) -> bool {
    *number == 0
}

impl Notes {
    /// Uma seção do CHANGELOG, que é também o texto do Release: os grupos e uma linha por mudança. A abertura não entra.
    fn read(text: &str) -> Self {
        let (mut notes, mut count) = (Self::default(), 0);
        for line in text.lines() {
            if let Some(title) = line.strip_prefix("### ") {
                notes.groups.push(Group { title: plain(title), items: vec![] });
            } else if let (Some(item), Some(group)) = (line.strip_prefix("- "), notes.groups.last_mut()) {
                count += 1;
                if count <= MAX_ITEMS {
                    group.items.push(plain(item));
                }
            }
        }
        notes.groups.retain(|group| !group.items.is_empty());
        notes.more = count.saturating_sub(MAX_ITEMS);
        notes
    }

    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![];
        for group in &self.groups {
            lines.push(format!("{}:", group.title));
            lines.extend(group.items.iter().map(|item| format!("  - {item}")));
        }
        if self.more > 0 {
            lines.push(format!("E mais {}, na página da versão.", self.more));
        }
        lines
    }
}

/// Tira a formatação e o que poderia enganar em um terminal ou na tela, e corta.
fn plain(text: &str) -> String {
    let links = regex::Regex::new(r" ?\(\[[^\]]*\]\([^)]*\)\)|\[([^\]]*)\]\([^)]*\)").expect("expressão fixa");
    let text = links.replace_all(text, "$1").replace("**", "").replace('`', "");
    // As marcas que invertem a direção da escrita trocam o que se lê
    let safe =
        |letter: &char| !letter.is_control() && !matches!(letter, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
    let clean: String = text.trim().chars().filter(safe).collect();
    if clean.chars().count() <= MAX_LENGTH {
        return clean;
    }
    clean.chars().take(MAX_LENGTH).chain(['…']).collect()
}

/// A versão deste programa. As mudanças vêm dentro dele: não precisam de internet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Installed {
    pub version: Version,
    pub notes: Notes,
}

pub fn installed() -> Installed {
    let version = Version::parse(INSTALLED.trim()).expect("o VERSION é conferido por tests/versao.py");
    let section = CHANGELOG.split("\n## ").find(|section| section.starts_with(&format!("[{version}]")));
    Installed { version, notes: section.map(Notes::read).unwrap_or_default() }
}

/// O que o GitHub respondeu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub body: String,
}

/// Por que não houve resposta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// Falta o programa que faz a consulta.
    NoTool,
    Offline,
    Timeout,
    TooLarge,
    Other(String),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::NoTool => write!(f, "falta o curl, que faz a consulta. Instale-o ou veja as versões em {PAGE}"),
            Self::Offline => write!(f, "não foi possível chegar ao GitHub. Confira a internet e tente de novo"),
            Self::Timeout => write!(f, "o GitHub demorou demais para responder. Tente de novo daqui a pouco"),
            Self::TooLarge => {
                write!(f, "a resposta do GitHub veio grande demais e foi descartada. Veja as versões em {PAGE}")
            }
            Self::Other(reason) => write!(f, "a consulta ao GitHub falhou: {reason}. Veja as versões em {PAGE}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Release {
    pub version: Version,
    pub prerelease: bool,
    pub page: String,
    pub notes: Notes,
}

/// O resultado de uma consulta.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    #[serde(skip)]
    installed: Version,
    pub includes_prereleases: bool,
    /// Sempre maior que a instalada.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub available: Option<Release>,
    /// Um pré-lançamento ainda mais novo, quando a pessoa não os incluiu.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub newer_prerelease: Option<Version>,
}

impl Update {
    pub fn summary(&self) -> String {
        let installed = self.installed;
        match (&self.available, self.newer_prerelease) {
            (Some(release), newer) => {
                let kind = if release.prerelease { ", um pré-lançamento" } else { "" };
                let also = newer.map(|newer| format!(" Há também um pré-lançamento mais novo: {newer}."));
                format!(
                    "Há uma versão mais nova: {}{kind}. A sua é a {installed}.{}",
                    release.version,
                    also.unwrap_or_default()
                )
            }
            (None, Some(newer)) => format!(
                "Nenhuma versão estável é mais nova que a sua, a {installed}. Há um pré-lançamento mais novo: {newer}. Para vê-lo, inclua os \
                 pré-lançamentos."
            ),
            (None, None) => format!("Nenhuma versão é mais nova que a sua, a {installed}."),
        }
    }
}

/// Consulta a lista, uma vez.
pub fn check(port: &dyn Releases, prereleases: bool) -> Result<Update, String> {
    compare(installed().version, &port.releases().map_err(|failure| failure.to_string())?, prereleases)
}

fn compare(installed: Version, reply: &Reply, prereleases: bool) -> Result<Update, String> {
    let all = match reply.status {
        200 => read(&reply.body)
            .ok_or_else(|| Failure::Other("a resposta veio em um formato inesperado".into()).to_string())?,
        403 | 429 => {
            return Err(
                "o GitHub limita as consultas de cada rede, e o limite desta acabou. Tente de novo em uma hora".into(),
            );
        }
        status => return Err(Failure::Other(format!("ele respondeu com o código {status}")).to_string()),
    };
    let newest = |wanted: bool| {
        all.iter()
            .filter(|release| release.version > installed && (wanted || !release.prerelease))
            .max_by_key(|r| r.version)
    };
    let (available, any) = (newest(prereleases), newest(true));
    let newer = any.filter(|any| available.is_none_or(|available| any.version > available.version));
    Ok(Update {
        installed,
        includes_prereleases: prereleases,
        available: available.cloned(),
        newer_prerelease: newer.map(|release| release.version),
    })
}

/// `None` se não é a lista do GitHub ou se não há nela nenhuma versão. Rascunho e tag fora do formato ficam de fora.
fn read(body: &str) -> Option<Vec<Release>> {
    let list: Vec<Value> = serde_json::from_str(body).ok()?;
    let releases = list.iter().filter(|item| item["draft"] != true).filter_map(|item| {
        let version = Version::parse(item["tag_name"].as_str()?.strip_prefix('v')?)?;
        // Na dúvida, não é estável
        let prerelease = item["prerelease"] != false;
        Some(Release {
            version,
            prerelease,
            page: version.page(),
            notes: Notes::read(item["body"].as_str().unwrap_or_default()),
        })
    });
    Some(releases.collect::<Vec<_>>()).filter(|releases| !releases.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }
    fn item(tag: &str, prerelease: bool) -> Value {
        json!({ "tag_name": tag, "prerelease": prerelease, "draft": false, "body": "", "html_url": "https://exemplo.invalid/x" })
    }
    fn ask(installed: &str, prereleases: bool, items: &[Value]) -> Update {
        compare(version(installed), &Reply { status: 200, body: json!(items).to_string() }, prereleases).unwrap()
    }
    fn found(update: &Update) -> Option<String> {
        update.available.as_ref().map(|release| release.version.to_string())
    }

    #[test]
    fn versao_se_compara_por_numero_e_so_no_formato_certo() {
        assert!(version("0.10.0") > version("0.9.0") && version("1.0.0") > version("0.99.99"));
        for bad in
            ["", "1", "1.2", "1.2.3.4", "v1.2.3", "01.2.3", "1.2.3-rc1", "1.+2.3", "1..3", "1.2.3 ", "1.2.99999999999"]
        {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
    }
    #[test]
    fn sem_pre_lancamentos_nunca_oferece_versao_menor_e_avisa_que_ha_um_mais_novo() {
        // Como está hoje no GitHub: só a 0.1.0 é estável
        let today = [item("v0.7.0", true), item("v0.6.0", true), item("v0.1.0", false)];
        let update = ask("0.6.0", false, &today);
        assert_eq!((found(&update), update.newer_prerelease), (None, Some(version("0.7.0"))));
        assert!(update.summary().contains("Há um pré-lançamento mais novo: 0.7.0"));
        let update = ask("0.6.0", true, &today);
        assert_eq!((found(&update).as_deref(), update.newer_prerelease), (Some("0.7.0"), None));
        assert!(update.summary().starts_with("Há uma versão mais nova: 0.7.0, um pré-lançamento."));
        for prereleases in [false, true] {
            let update = ask("0.7.0", prereleases, &today);
            assert_eq!((found(&update), update.newer_prerelease), (None, None));
            assert_eq!(update.summary(), "Nenhuma versão é mais nova que a sua, a 0.7.0.");
        }
    }
    #[test]
    fn escolhe_a_maior_em_qualquer_ordem_e_diz_se_ha_pre_lancamento_ainda_mais_novo() {
        let items = [item("v0.9.0", false), item("v0.10.0", false), item("v0.11.0", true), item("v0.2.0", false)];
        let update = ask("0.8.0", false, &items);
        assert_eq!((found(&update).as_deref(), update.newer_prerelease), (Some("0.10.0"), Some(version("0.11.0"))));
        assert!(update.summary().ends_with("Há também um pré-lançamento mais novo: 0.11.0."));
    }
    #[test]
    fn ignora_rascunho_e_tag_fora_do_formato_e_na_duvida_nao_e_estavel() {
        let mut draft = item("v9.0.0", false);
        draft["draft"] = json!(true);
        let doubt = json!({ "tag_name": "v3.0.0" });
        let items = [
            draft,
            item("nightly", false),
            item("v2.0.0-rc1", false),
            item("8.0.0", false),
            json!(1),
            doubt,
            item("v1.1.0", false),
        ];
        let update = ask("1.0.0", false, &items);
        assert_eq!((found(&update).as_deref(), update.newer_prerelease), (Some("1.1.0"), Some(version("3.0.0"))));
    }
    #[test]
    fn a_pagina_e_montada_aqui_e_nunca_copiada_da_resposta() {
        let update = ask("1.0.0", false, &[item("v1.1.0", false)]);
        let page = update.available.unwrap().page;
        assert_eq!(page, "https://github.com/fabioferreccio/workmode/releases/tag/v1.1.0");
        assert!(FEED.contains("/repos/fabioferreccio/workmode/"));
    }
    #[test]
    fn o_texto_de_fora_perde_a_formatacao_os_comandos_de_terminal_e_o_excesso() {
        let mut new = item("v1.1.0", false);
        let long = "a".repeat(900);
        new["body"] = json!(format!(
            "Abertura com <b>HTML</b>.\n\n- solto\n### Adicionado\n- **Nova:** `x` e [guia](https://exemplo.invalid) ([referência](b)).\n\
             - \u{1b}[31mvermelho\u{202e}<img src=x>\n### Vazio\n### Corrigido\n- {long}\n{}",
            "- item\n".repeat(40)
        ));
        let notes = ask("1.0.0", false, &[new]).available.unwrap().notes;
        assert_eq!(notes.groups[0].items, ["Nova: x e guia.", "[31mvermelho<img src=x>"]);
        assert_eq!(
            notes.groups.iter().map(|group| group.title.as_str()).collect::<Vec<_>>(),
            ["Adicionado", "Corrigido"]
        );
        assert_eq!(notes.groups[1].items[0].chars().count(), MAX_LENGTH + 1);
        assert_eq!((notes.groups[1].items.len(), notes.more), (MAX_ITEMS - 2, 13));
        assert!(notes.lines().last().unwrap().starts_with("E mais 13"));
    }
    #[test]
    fn resposta_ruim_vira_uma_explicacao() {
        let ask =
            |status, body: &str| compare(version("1.0.0"), &Reply { status, body: body.into() }, true).unwrap_err();
        for status in [403, 429] {
            assert!(ask(status, "{}").contains("limita as consultas"), "{status}");
        }
        assert!(ask(404, "").contains("código 404"));
        for body in ["", "<html>", "{\"message\":\"x\"}", "[]", "[1]", "[{\"tag_name\":\"x\"}]"] {
            assert!(ask(200, body).contains("formato inesperado"), "{body}");
        }
    }
    #[test]
    fn a_versao_instalada_traz_as_proprias_mudancas() {
        let installed = installed();
        assert_eq!(installed.version.to_string(), INSTALLED.trim());
        assert!(!installed.notes.groups.is_empty());
        assert!(installed.notes.lines().iter().all(|line| !line.contains("](") && !line.contains("**")));
    }
}
