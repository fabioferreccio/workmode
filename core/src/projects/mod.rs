//! Os projetos da pessoa: os repositórios Git que ficam em `~/projetos`, o estado de cada um e o que abrir neles.

pub mod folder;
pub mod git;

use crate::ports::{Launcher, Repositories};
use folder::{Folder, Tool};
use serde::Serialize;
use std::cmp::Ordering;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Project {
    /// A primeira pasta do caminho. Vazia para um projeto solto em `~/projetos`.
    pub area: String,
    /// O resto do caminho: dentro de uma área pode haver uma pasta por cliente.
    pub name: String,
    #[serde(rename = "path")]
    pub folder: Folder,
    #[serde(flatten)]
    pub state: GitState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum GitState {
    Read {
        #[serde(flatten)]
        head: Head,
        #[serde(flatten)]
        changes: Changes,
    },
    /// Não impede os outros de aparecer.
    Unreadable { reason: String },
}

/// Onde o projeto está.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Head {
    Branch(String),
    /// Fora de uma branch: o começo do código do commit.
    Commit(String),
}

/// Quantos arquivos. Um mesmo arquivo pode estar preparado e ter mudado de novo depois.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Changes {
    pub conflicts: usize,
    pub staged: usize,
    pub modified: usize,
    pub untracked: usize,
}

impl Changes {
    pub fn any(&self) -> bool {
        *self != Self::default()
    }
}

/// O que uma leitura trouxe, já em ordem.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Projects {
    pub projects: Vec<Project>,
    /// O lazygit existe no ambiente. Sem ele, ainda dá para abrir o terminal.
    pub lazygit: bool,
}

impl Project {
    pub fn new(folder: Folder, state: GitState) -> Self {
        let (area, name) = folder.path().split_once('/').unwrap_or(("", folder.path()));
        Self { area: area.into(), name: name.into(), folder, state }
    }

    pub fn in_conflict(&self) -> bool {
        matches!(&self.state, GitState::Read { changes, .. } if changes.conflicts > 0)
    }

    /// Há algo por guardar, inclusive um conflito.
    pub fn changed(&self) -> bool {
        matches!(&self.state, GitState::Read { changes, .. } if changes.any())
    }

    /// Dentro da área, o que pede atenção vem antes.
    fn urgency(&self) -> u8 {
        match &self.state {
            _ if self.in_conflict() => 0,
            _ if self.changed() => 1,
            GitState::Unreadable { .. } => 2,
            GitState::Read { .. } => 3,
        }
    }

    fn order(&self, other: &Self) -> Ordering {
        // Os soltos ficam no fim
        let area = |project: &Self| (project.area.is_empty(), project.area.to_lowercase());
        (area(self), self.urgency(), self.name.to_lowercase(), &self.folder).cmp(&(
            area(other),
            other.urgency(),
            other.name.to_lowercase(),
            &other.folder,
        ))
    }
}

/// Lê todos. Só leitura, e nada usa a rede.
pub fn list(repositories: &(impl Repositories + ?Sized)) -> Result<Projects, String> {
    let mut all = repositories.repositories()?;
    all.projects.sort_by(Project::order);
    Ok(all)
}

/// Abre a ferramenta no projeto, pelo caminho ou, se só um tiver aquele nome, pelo nome.
pub fn open(platform: &(impl Repositories + Launcher + ?Sized), wanted: &str, tool: Tool) -> Result<Project, String> {
    let project = find(&list(platform)?.projects, wanted)?.clone();
    platform.open(&project.folder, tool)?;
    Ok(project)
}

pub fn find<'a>(projects: &'a [Project], wanted: &str) -> Result<&'a Project, String> {
    if let Some(project) = projects.iter().find(|project| project.folder.path() == wanted) {
        return Ok(project);
    }
    let named = |project: &&Project| project.folder.path().rsplit('/').next() == Some(wanted);
    let found: Vec<_> = projects.iter().filter(named).collect();
    match &found[..] {
        [project] => Ok(project),
        [] => Err(format!("não há um projeto {wanted} em ~/projetos. Nada foi aberto")),
        many => {
            let paths: Vec<_> = many.iter().map(|project| project.folder.path()).collect();
            Err(format!("há mais de um projeto {wanted}: {}. Use o caminho. Nada foi aberto", paths.join(", ")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Fake(RefCell<Vec<String>>);
    impl Repositories for Fake {
        fn repositories(&self) -> Result<Projects, String> {
            let clean = Changes::default();
            let list = [
                ("solto", clean),
                ("trabalho/cliente-a/loja", clean),
                ("pessoal/Zebra", clean),
                ("pessoal/abelha", clean),
                ("pessoal/notas", Changes { untracked: 1, ..clean }),
                ("pessoal/site", Changes { conflicts: 1, ..clean }),
                ("trabalho/site", clean),
            ];
            let mut projects: Vec<_> = list
                .map(|(path, changes)| (path, GitState::Read { head: Head::Branch("main".into()), changes }))
                .map(|(path, state)| Project::new(Folder::parse(path).unwrap(), state))
                .to_vec();
            let state = GitState::Unreadable { reason: "x".into() };
            projects.push(Project::new(Folder::parse("pessoal/quebrado").unwrap(), state));
            Ok(Projects { projects, lazygit: true })
        }
    }
    impl Launcher for Fake {
        fn open(&self, folder: &Folder, tool: Tool) -> Result<(), String> {
            self.0.borrow_mut().push(format!("{tool} {}", folder.path()));
            Ok(())
        }
    }

    #[test]
    fn areas_separadas_e_o_que_pede_atencao_primeiro() {
        let all = list(&Fake(RefCell::default())).unwrap().projects;
        let paths: Vec<_> = all.iter().map(|project| project.folder.path()).collect();
        assert_eq!(
            paths,
            [
                "pessoal/site",
                "pessoal/notas",
                "pessoal/quebrado",
                "pessoal/abelha",
                "pessoal/Zebra",
                "trabalho/cliente-a/loja",
                "trabalho/site",
                "solto"
            ]
        );
        assert_eq!((all[5].area.as_str(), all[5].name.as_str()), ("trabalho", "cliente-a/loja"));
        assert_eq!((all[7].area.as_str(), all[7].name.as_str()), ("", "solto"));
    }
    #[test]
    fn abre_pelo_caminho_ou_pelo_nome_que_so_um_tem() {
        let fake = Fake(RefCell::default());
        open(&fake, "trabalho/site", Tool::Lazygit).unwrap();
        open(&fake, "loja", Tool::Terminal).unwrap();
        assert_eq!(*fake.0.borrow(), ["lazygit trabalho/site", "terminal trabalho/cliente-a/loja"]);
        let many = open(&fake, "site", Tool::Lazygit).unwrap_err();
        assert!(many.contains("pessoal/site, trabalho/site"), "{many}");
        for wrong in ["nada", "", "..", "/etc", "../projetos/solto", "trabalho"] {
            assert!(open(&fake, wrong, Tool::Lazygit).unwrap_err().contains("não há um projeto"), "{wrong}");
        }
        assert_eq!(fake.0.borrow().len(), 2);
    }
}
