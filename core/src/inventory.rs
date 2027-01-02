//! O que está ativo na distro, a partir da saída do `wsl.exe`, do `ps` e do `docker`.
//!
//! Aqui só se lê texto. Dos processos sai apenas um nome fixo ("claude", "nvim", "terminal"): usuário, caminho e
//! argumento não passam adiante. Saída que não dá para entender é erro, porque o `off` depende desta lista.

use crate::{Container, Session, SessionKind};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Lista os processos da distro. O "ww" evita linha cortada.
pub const PS_ARGS: [&str; 3] = ["ps", "-ewwo", "pid=,ppid=,tty=,args="];

/// Lista os contêineres ligados. Sem aspas, para atravessar o `wsl.exe` sem depender de escape.
pub const DOCKER_PS_ARGS: [&str; 4] =
    ["docker", "ps", "--format", "{{.Names}}|{{.Label `com.docker.compose.project.config_files`}}"];

/// Sessão que mantém a distro ligada. O último item só serve para reconhecê-la depois. O ":" final impede o `sh` de se
/// trocar pelo `sleep`, o que apagaria o nome.
pub const HOLD_ARGS: [&str; 4] = ["sh", "-c", "sleep infinity; :", "workmode-hold"];

const AGENTS: [&str; 7] = ["agy", "aider", "antigravity", "claude", "codex", "gemini", "opencode"];
const EDITORS: [&str; 8] = ["emacs", "helix", "hx", "micro", "nano", "nvim", "vi", "vim"];
const SHELLS: [&str; 5] = ["bash", "dash", "fish", "sh", "zsh"];
/// Continuam vivos sem terminal aberto.
const MULTIPLEXERS: [&str; 3] = ["screen", "tmux", "zellij"];
/// Ocupam o terminal inteiro. Abertos direto, sem um shell, são o único sinal de que há alguém ali.
const TERMINAL_APPS: [&str; 2] = ["lazydocker", "lazygit"];
const INTERPRETERS: [&str; 5] = ["bun", "deno", "node", "python", "python3"];
const REMOTE_EDITORS: [(&str, &str); 5] = [
    ("/.vscode-server/", "vscode"),
    ("/.cursor-server/", "cursor"),
    ("/.windsurf-server/", "windsurf"),
    ("/.antigravity-server/", "antigravity-ide"),
    ("/.cache/JetBrains/RemoteDev/", "jetbrains"),
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Processes {
    /// A sessão de [`HOLD_ARGS`] está de pé.
    pub held: bool,
    /// O Workmode do Windows foi chamado de dentro desta distro.
    pub called_from_here: bool,
    /// Há Docker ou contêiner ligado. Sem isto, não chame o `docker`: o systemd o ligaria para responder.
    pub docker: bool,
    pub sessions: Vec<Session>,
}

/// Lê `wsl.exe --list --quiet`, em UTF-16 ou UTF-8. Descarta aviso traduzido, que não tem forma de nome de distro.
pub fn parse_distros(raw: &[u8]) -> Vec<String> {
    let text = if raw.contains(&0) {
        let units: Vec<u16> = raw.as_chunks().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(raw).into_owned()
    };
    let valid = |name: &&str| {
        !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    };
    text.trim_start_matches('\u{feff}').lines().map(str::trim).filter(valid).map(String::from).collect()
}

/// Só para mostrar: muda a cada minuto, e por isso não entra no retrato do ambiente.
pub const DOCKER_ABOUT_ARGS: [&str; 4] = ["docker", "ps", "--format", "{{.Names}}|{{.Image}}|{{.Status}}"];

/// Nome e "postgres:16 · há 2 h" de cada contêiner.
pub fn parse_about(output: &str) -> Vec<(String, String)> {
    let line = |line: &str| {
        let mut parts = line.trim().splitn(3, '|');
        let (names, image, status) = (parts.next()?, parts.next()?, parts.next()?);
        let name = names.split(',').find(|name| !name.is_empty() && !name.contains('/'))?;
        // Sem o endereço do repositório nem o digest
        let image = image.rsplit('/').next()?.split('@').next()?;
        Some((name.to_string(), uptime(status).map_or(image.to_string(), |time| format!("{image} · há {time}"))))
    };
    output.lines().filter_map(line).collect()
}

/// "Up 2 hours (healthy)" vira "2 h".
fn uptime(status: &str) -> Option<String> {
    let words: Vec<_> = status.strip_prefix("Up ")?.split('(').next()?.split_whitespace().collect();
    let (number, unit) = match words[..] {
        ["Less", ..] => ("1", "second"),
        ["About", _, unit] => ("1", unit),
        [number, unit, ..] => (number, unit),
        _ => return None,
    };
    let one = number == "1";
    let unit = match unit.trim_end_matches('s') {
        "second" => "s",
        "minute" => "min",
        "hour" => "h",
        "day" if one => "dia",
        "day" => "dias",
        "week" if one => "semana",
        "week" => "semanas",
        "month" if one => "mês",
        "month" => "meses",
        "year" if one => "ano",
        "year" => "anos",
        _ => return None,
    };
    Some(format!("{number} {unit}"))
}

/// Lê a saída de [`DOCKER_PS_ARGS`].
pub fn parse_containers(output: &str) -> Result<Vec<Container>, String> {
    let mut containers = Vec::new();
    for line in output.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let (names, files) = line.split_once('|').ok_or("resposta inesperada do docker ps")?;
        // Com "links" antigos, o Docker devolve também apelidos no formato "outro/nome"
        let name = names.split(',').find(|name| !name.is_empty() && !name.contains('/'));
        let name = name.ok_or("resposta inesperada do docker ps")?.to_string();
        let compose_file = files.split(',').next().filter(|file| !file.is_empty()).map(String::from);
        containers.push(Container { name, compose_file });
    }
    containers.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(containers)
}

pub(crate) struct Process<'a> {
    pub(crate) parent: u32,
    pub(crate) tty: Option<&'a str>,
    pub(crate) args: &'a str,
}

impl<'a> Process<'a> {
    /// Nome do programa, sem pasta nem o "-" dos shells de login.
    fn program(&self) -> &'a str {
        base_name(self.args.split_whitespace().next().unwrap_or("")).trim_start_matches('-').trim_end_matches(':')
    }
}

/// Lê a saída de [`PS_ARGS`].
pub fn parse_processes(output: &str) -> Result<Processes, String> {
    let mut processes = BTreeMap::new();
    for line in output.lines().filter(|line| !line.trim().is_empty()) {
        let (pid, process) = parse_line(line).ok_or("resposta inesperada do ps")?;
        processes.insert(pid, process);
    }
    if processes.is_empty() {
        return Err("o ps não devolveu nenhum processo".into());
    }

    let hold = HOLD_ARGS.join(" ");
    let agents: HashMap<u32, &str> =
        processes.iter().filter_map(|(pid, process)| Some((*pid, agent(process)?))).collect();
    let mut found = Processes::default();
    let mut counts: BTreeMap<(&str, SessionKind), usize> = BTreeMap::new();
    let (mut single, mut terminals) = (BTreeSet::new(), BTreeSet::new());
    for (pid, process) in &processes {
        let program = process.program();
        if process.args == hold {
            found.held = true;
        } else if calls_workmode(process.args) {
            found.called_from_here = true;
        } else if program == "dockerd" || program.starts_with("containerd-shim") {
            found.docker = true;
        } else if let Some(name) = agents.get(pid) {
            // Um agente em Node abre outro processo com o mesmo nome: é um só
            if agents.get(&process.parent) != Some(name) {
                *counts.entry((name, SessionKind::Agent)).or_default() += 1;
            }
        } else if let Some(name) = remote_editor(process.args) {
            single.insert((name, SessionKind::Editor));
        } else if let Some(name) = known(program, &EDITORS) {
            *counts.entry((name, SessionKind::Editor)).or_default() += 1;
        } else if let Some(name) = known(program, &TERMINAL_APPS) {
            *counts.entry((name, SessionKind::Terminal)).or_default() += 1;
        } else if let Some(name) = known(program, &MULTIPLEXERS) {
            single.insert((name, SessionKind::Terminal));
        } else if let Some(tty) = process.tty
            && SHELLS.contains(&program)
            // Com systemd, o próprio WSL mantém um "login" com shell que ninguém abriu
            && processes.get(&process.parent).is_none_or(|parent| parent.program() != "login")
        {
            terminals.insert(tty);
        }
    }
    if !terminals.is_empty() {
        counts.insert(("terminal", SessionKind::Terminal), terminals.len());
    }
    counts.extend(single.into_iter().map(|key| (key, 1)));
    found.sessions = counts
        .into_iter()
        .map(|((name, kind), count)| {
            let name = if count > 1 { format!("{name} ({count})") } else { name.to_string() };
            Session { kind, name }
        })
        .collect();
    Ok(found)
}

/// Tira a próxima palavra do começo do texto.
pub(crate) fn word<'a>(rest: &mut &'a str) -> Option<&'a str> {
    let text = rest.trim_start();
    let (word, tail) = text.split_at(text.find(char::is_whitespace).unwrap_or(text.len()));
    *rest = tail;
    (!word.is_empty()).then_some(word)
}

fn parse_line(line: &str) -> Option<(u32, Process<'_>)> {
    let mut rest = line;
    let pid = word(&mut rest)?.parse().ok()?;
    let parent = word(&mut rest)?.parse().ok()?;
    let tty = Some(word(&mut rest)?).filter(|tty| *tty != "?");
    Some((pid, Process { parent, tty, args: rest.trim() }))
}

fn base_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn known(name: &str, list: &[&'static str]) -> Option<&'static str> {
    list.iter().copied().find(|item| *item == name)
}

/// O agente pode ser o programa ou o script que um interpretador está rodando.
pub(crate) fn agent(process: &Process) -> Option<&'static str> {
    let program = process.program();
    known(program, &AGENTS).or_else(|| {
        known(program, &INTERPRETERS)?;
        let script = base_name(process.args.split_whitespace().skip(1).find(|arg| !arg.starts_with('-'))?);
        known(script.split_once('.').map_or(script, |(name, _)| name), &AGENTS)
    })
}

/// Um interpretador dá outro nome à própria thread, como "MainThread".
pub(crate) fn interpreter(process: &Process) -> Option<&'static str> {
    known(process.program(), &INTERPRETERS)
}

/// Só o programa e o script contam: um arquivo dessa pasta aberto em outro programa não é o editor.
pub(crate) fn remote_editor(args: &str) -> Option<&'static str> {
    let mut start = args.split_whitespace().take(2);
    let program = start.next()?;
    let script = start.next().filter(|_| {
        let name = base_name(program);
        SHELLS.contains(&name) || INTERPRETERS.contains(&name)
    });
    let find = |path: &str| REMOTE_EDITORS.iter().find(|(folder, _)| path.contains(folder)).map(|(_, name)| *name);
    find(program).or_else(|| find(script?))
}

/// Programa do Windows aberto dentro da distro aparece como "/init <programa> ...".
fn calls_workmode(args: &str) -> bool {
    let Some(command) = args.strip_prefix("/init ") else { return false };
    let words: Vec<String> = command.split_whitespace().map(|word| base_name(word).to_ascii_lowercase()).collect();
    words.iter().any(|word| word == "workmode.exe" || word == "workmode-bandeja.exe")
        || words
            .windows(2)
            .any(|pair| pair[0] == "workmode" && ["status", "on", "pause", "off"].contains(&pair[1].as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sessions(ps: &str) -> Vec<(SessionKind, String)> {
        parse_processes(ps).unwrap().sessions.into_iter().map(|s| (s.kind, s.name)).collect()
    }
    fn session(kind: SessionKind, name: &str) -> (SessionKind, String) {
        (kind, name.into())
    }

    #[test]
    fn distros_em_utf16_ou_utf8_sem_os_avisos_do_wsl() {
        let utf16 = |text: &str| text.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
        assert_eq!(parse_distros(&utf16("\u{feff}Ubuntu\r\nDebian\r\n\r\n")), ["Ubuntu", "Debian"]);
        assert_eq!(parse_distros("\u{feff}Ubuntu-24.04\r\n".as_bytes()), ["Ubuntu-24.04"]);
        for warning in ["Não há distribuições em execução.", "There are no running distributions.", ""] {
            assert!(parse_distros(&utf16(warning)).is_empty(), "{warning}");
            assert!(parse_distros(warning.as_bytes()).is_empty(), "{warning}");
        }
    }
    #[test]
    fn conteineres_em_ordem_com_o_arquivo_do_compose() {
        let list = parse_containers("web,db/apelido|/a.yaml,/b.yaml\navulso|\n").unwrap();
        assert_eq!(
            list,
            [
                Container { name: "avulso".into(), compose_file: None },
                Container { name: "web".into(), compose_file: Some("/a.yaml".into()) },
            ]
        );
        assert!(parse_containers("").unwrap().is_empty());
        assert!(parse_containers("Cannot connect to the Docker daemon").is_err());
        assert!(parse_containers("|/a.yaml").is_err());
    }
    #[test]
    fn lista_agentes_editores_e_terminais_sem_dado_pessoal() {
        let ps = "
    1     0 ?        /sbin/init
   10     9 pts/0    -bash
   11    10 pts/0    nvim /home/pessoa-ficticia/segredo.env
   12    10 pts/0    bash /home/pessoa-ficticia/roteiro.sh
   20    19 pts/1    /bin/zsh
   21    20 pts/1    node /home/pessoa-ficticia/.nvm/bin/codex --prompt segredo@example.com
   22    21 pts/1    /opt/codex/codex --prompt segredo@example.com
   30    29 pts/2    claude
   31    30 ?        /bin/bash -c segredo
   32    29 pts/3    claude --resume segredo
   40     1 ?        sh /home/pessoa-ficticia/.vscode-server/bin/abc/bin/code-server
   41    40 ?        /home/pessoa-ficticia/.vscode-server/bin/abc/node server-main.js
   50     1 ?        tmux new -s segredo
";
        assert_eq!(
            sessions(ps),
            [
                session(SessionKind::Agent, "claude (2)"),
                session(SessionKind::Agent, "codex"),
                session(SessionKind::Editor, "nvim"),
                session(SessionKind::Terminal, "terminal (2)"),
                session(SessionKind::Terminal, "tmux"),
                session(SessionKind::Editor, "vscode"),
            ]
        );
    }
    #[test]
    fn nome_citado_em_argumento_nao_conta_como_sessao() {
        let ps = "
    1     0 ?        /sbin/init
    2     1 ?        node /srv/api.js claude
    3     1 ?        grep codex /home/x/.vscode-server/log
    4     1 ?        cat workmode-hold
    5     1 ?        /init /mnt/c/x/notepad.exe C:\\workmode\\notas.txt
";
        assert_eq!(parse_processes(ps).unwrap(), Processes::default());
    }
    #[test]
    fn lazygit_e_lazydocker_sao_sessao_mesmo_sem_um_shell() {
        let direct =
            "1 0 ? /sbin/init\n20 19 pts/0 /home/x/.local/bin/lazygit --path /home/x/segredo\n30 29 pts/1 lazydocker\n";
        let expected = [session(SessionKind::Terminal, "lazydocker"), session(SessionKind::Terminal, "lazygit")];
        assert_eq!(sessions(direct), expected);
        // De dentro de um shell, os dois aparecem, como um editor
        let inside = "20 19 pts/0 -bash\n21 20 pts/0 lazygit\n";
        let expected = [session(SessionKind::Terminal, "lazygit"), session(SessionKind::Terminal, "terminal")];
        assert_eq!(sessions(inside), expected);
        assert!(sessions("20 19 ? cat /srv/lazygit\n").is_empty());
    }
    #[test]
    fn shell_que_o_proprio_wsl_mantem_nao_e_terminal_aberto() {
        assert!(sessions("625 2 ? login -- ana\n700 625 pts/1 -bash\n").is_empty());
    }
    #[test]
    fn imagem_e_tempo_ativo_em_portugues() {
        let text = "db|ghcr.io/x/postgres:16@sha256:abc|Up 2 hours (healthy)\nweb|nginx|Up About a minute\nx|y|Up 3 weeks\nz|w|Restarting\n";
        let about: Vec<_> = parse_about(text).into_iter().map(|(name, about)| format!("{name}: {about}")).collect();
        assert_eq!(about, ["db: postgres:16 · há 2 h", "web: nginx · há 1 min", "x: y · há 3 semanas", "z: w"]);
    }
    #[test]
    fn reconhece_a_sessao_que_mantem_ligada() {
        let ps = format!("8 7 pts/0 {}\n9 8 pts/0 sleep infinity\n", HOLD_ARGS.join(" "));
        let found = parse_processes(&ps).unwrap();
        assert!(found.held && found.sessions.is_empty());
        assert!(!parse_processes("8 7 pts/0 vim workmode-hold\n").unwrap().held);
    }
    #[test]
    fn reconhece_docker_ligado_e_conteiner_que_ficou_sem_ele() {
        for line in ["5 1 ? /usr/bin/dockerd -H fd://", "5 1 ? /usr/bin/containerd-shim-runc-v2 -id abc"] {
            assert!(parse_processes(line).unwrap().docker, "{line}");
        }
        assert!(!parse_processes("5 1 ? /usr/bin/containerd").unwrap().docker);
    }
    #[test]
    fn reconhece_o_workmode_chamado_de_dentro_da_distro() {
        for line in [
            "5 4 pts/0 /init /mnt/c/Users/Ana Paula/bin/workmode.exe /mnt/c/Users/Ana Paula/bin/workmode.exe off",
            "5 4 pts/0 /init /mnt/c/bin/workmode-bandeja.exe /mnt/c/bin/workmode-bandeja.exe",
            "5 4 pts/0 /init /mnt/c/Windows/cmd.exe cmd.exe /c C:\\bin\\Workmode.exe off",
            "5 4 pts/0 /init /mnt/c/Windows/cmd.exe cmd.exe /c workmode off",
        ] {
            assert!(parse_processes(line).unwrap().called_from_here, "{line}");
        }
    }
    #[test]
    fn lista_de_processos_ilegivel_e_erro() {
        for output in ["", "\n", "error: unsupported option", "1 0"] {
            assert!(parse_processes(output).is_err(), "{output:?}");
        }
    }
}
