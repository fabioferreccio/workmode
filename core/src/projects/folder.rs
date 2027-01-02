//! Uma pasta dentro de `~/projetos` e o que dá para abrir nela.

use serde::{Serialize, Serializer};
use std::fmt;

/// Caminho a partir de `~/projetos`, que nunca sai dali. Aspas, espaços e acentos valem: quem abre o usa como argumento, nunca em um texto de
/// shell. Um link simbólico só o sistema pode conferir.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Folder(String);

impl Folder {
    /// A própria `~/projetos`.
    pub fn root() -> Self {
        Self::default()
    }

    pub fn parse(path: &str) -> Result<Self, String> {
        let strange = path.is_empty() || path.chars().any(char::is_control);
        if strange || path.split('/').any(|part| matches!(part, "" | "." | "..")) {
            return Err("a pasta pedida não fica em ~/projetos. Nada foi aberto".into());
        }
        Ok(Self(path.into()))
    }

    /// Vazio na raiz.
    pub fn path(&self) -> &str {
        &self.0
    }
}

impl Serialize for Folder {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

/// O que abrir em uma pasta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Terminal,
    Lazygit,
}

impl fmt::Display for Tool {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::Terminal => "terminal",
            Self::Lazygit => "lazygit",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_aceita_o_que_fica_dentro_da_pasta_dos_projetos() {
        for path in ["pessoal/site", "trabalho/Loja da \"Ana\"; rm -rf ~", "pessoal/ação", "-x/..a", r"a\b"] {
            assert_eq!(Folder::parse(path).unwrap().path(), path);
        }
        for path in ["", "/etc", "..", "pessoal/../..", "pessoal//site", "pessoal/", "./site", "a\nb", "a\0b"] {
            assert!(Folder::parse(path).is_err(), "{path:?}");
        }
        assert_eq!(Folder::root().path(), "");
    }
}
