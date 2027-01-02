//! Entende o que o Git respondeu. O formato é o `status --porcelain=v2`, feito para programas e igual em toda versão.

use super::folder::Folder;
use super::{Changes, GitState, Head, Project, Projects};

/// Para ler um projeto. Um disco de rede fora do ar não pode segurar os outros.
pub const LIMIT_SECONDS: u32 = 5;

const LAZYGIT: &str = "lazygit";
/// O Git recusou: a pasta é de outra conta.
const OWNER: &str = "!owner";

/// A resposta de todos os projetos: para cada um, `= código caminho`, seguido das linhas do Git sem os nomes dos arquivos. Antes do primeiro,
/// `lazygit` se ele existe.
pub fn parse(text: &str) -> Projects {
    let mut all = Projects::default();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        all.lazygit |= line == LAZYGIT;
        let Some((code, path)) = line.strip_prefix("= ").and_then(|rest| rest.split_once(' ')) else { continue };
        let answer: Vec<_> = std::iter::from_fn(|| lines.next_if(|line| !line.starts_with("= "))).collect();
        if let Ok(folder) = Folder::parse(path) {
            all.projects.push(Project::new(folder, state(code, &answer)));
        }
    }
    all
}

fn state(code: &str, lines: &[&str]) -> GitState {
    let unreadable = |reason: &str| GitState::Unreadable { reason: reason.into() };
    match code {
        "0" => {}
        // O `timeout`, e depois dele o sinal que não dá para recusar
        "124" | "137" => return unreadable(&format!("o Git não respondeu em {LIMIT_SECONDS} s")),
        _ if lines.contains(&OWNER) => return unreadable("a pasta é de outra conta, e o Git se recusa a lê-la"),
        _ => return unreadable("o Git não conseguiu ler este repositório"),
    }
    let (mut branch, mut commit, mut changes) = (None, None, Changes::default());
    for line in lines {
        match line.split_once(' ') {
            Some(("#", header)) => match header.split_once(' ') {
                Some(("branch.head", "(detached)")) => {}
                Some(("branch.head", name)) => branch = Some(name.to_string()),
                Some(("branch.oid", id)) => commit = id.get(..7).map(String::from),
                _ => {}
            },
            // Alterado, ou com outro nome: uma letra para o que foi preparado e uma para o que mudou depois
            Some(("1" | "2", marks)) => {
                changes.staged += usize::from(!marks.starts_with('.'));
                changes.modified += usize::from(!marks.ends_with('.'));
            }
            Some(("u", _)) => changes.conflicts += 1,
            None if *line == "?" => changes.untracked += 1,
            _ => {}
        }
    }
    match branch.map(Head::Branch).or(commit.map(Head::Commit)) {
        Some(head) => GitState::Read { head, changes },
        None => unreadable("o Git respondeu de um jeito inesperado"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entende_branch_commit_solto_e_contagens() {
        let text = "lazygit\n\
                    = 0 pessoal/site\n# branch.oid 1234567890abcdef\n# branch.head feat/x\n1 .M\n1 M.\n1 MM\n2 R.\nu UU\n?\n?\n\
                    = 0 pessoal/Loja da \"Ana\"; x\n# branch.oid 1234567890abcdef\n# branch.head (detached)\n\
                    = 0 novo\n# branch.oid (initial)\n# branch.head main\n";
        let all = parse(text);
        assert!(all.lazygit);
        let read = |head, changes| GitState::Read { head, changes };
        let states: Vec<_> =
            all.projects.iter().map(|project| (project.folder.path(), project.state.clone())).collect();
        let counts = Changes { conflicts: 1, staged: 3, modified: 2, untracked: 2 };
        assert_eq!(
            states,
            [
                ("pessoal/site", read(Head::Branch("feat/x".into()), counts)),
                ("pessoal/Loja da \"Ana\"; x", read(Head::Commit("1234567".into()), Changes::default())),
                ("novo", read(Head::Branch("main".into()), Changes::default())),
            ]
        );
    }
    #[test]
    fn o_ilegivel_diz_o_motivo_e_nao_derruba_os_outros() {
        let all = parse(
            "= 124 a/lento\n# branch.oid 1\n= 128 a/alheio\n!owner\n= 128 a/quebrado\n\n= 0 a/mudo\n= 0 a/bom\n# branch.head main\n",
        );
        assert!(!all.lazygit);
        let reasons = all.projects.iter().map(|project| match &project.state {
            GitState::Unreadable { reason } => reason.as_str(),
            GitState::Read { .. } => "lido",
        });
        let reasons: Vec<_> = reasons.collect();
        for (reason, expected) in reasons.iter().zip(["5 s", "outra conta", "não conseguiu", "inesperado", "lido"]) {
            assert!(reason.contains(expected), "{reason}");
        }
        assert_eq!(reasons.len(), 5);
    }
    #[test]
    fn caminho_que_sai_da_pasta_e_ignorado() {
        assert!(parse("= 0 ../fora\n# branch.head main\n= 0 /etc\n# branch.head main\n").projects.is_empty());
    }
}
