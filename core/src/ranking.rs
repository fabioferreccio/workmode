//! Quem mais ocupa memória, no ambiente e no computador. Sai só o nome do programa ou do contêiner: argumento, pasta, usuário e
//! título de janela não passam adiante.

use crate::inventory::{self, Process};
use serde::Serialize;
use std::collections::BTreeMap;

/// Quantos entram em cada lista.
pub const TOP: usize = 5;

/// Lista os processos com a memória, em KB. As larguras evitam corte no "cgroup" e dizem onde o nome, que pode ter espaço, termina.
pub const PS_ARGS: [&str; 3] = ["ps", "-ewwo", "pid=,ppid=,rss=,cgroup:200=,comm:20=,args="];
const COMM_WIDTH: usize = 20;

/// "nome|125.4MiB / 7.6GiB" por contêiner.
pub const DOCKER_STATS_ARGS: [&str; 5] = ["docker", "stats", "--no-stream", "--format", "{{.Name}}|{{.MemUsage}}"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Heavy {
    pub name: String,
    pub mb: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ranking {
    pub environment: Vec<Heavy>,
    /// Cache do Linux que ele devolve quando alguém precisa. Sem valor com o ambiente desligado.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_mb: Option<u64>,
    /// O que está fora do ambiente.
    pub computer: Vec<Heavy>,
    /// O que não deu para medir, e por quê. O ranking só informa: falhar aqui não impede o resto.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<String>,
}

/// Soma por nome, sem diferenciar maiúsculas, e fica com os maiores. Recebe em KB.
pub fn top(items: impl IntoIterator<Item = (String, u64)>) -> Vec<Heavy> {
    let mut groups: BTreeMap<String, (String, u64)> = BTreeMap::new();
    for (name, kilobytes) in items {
        groups.entry(name.to_lowercase()).or_insert((name, 0)).1 += kilobytes;
    }
    let mut all: Vec<_> = groups.into_values().map(|(name, total)| Heavy { name, mb: total / 1024 }).collect();
    all.retain(|heavy| heavy.mb > 0);
    // Empate fica em ordem de nome
    all.sort_by_key(|heavy| std::cmp::Reverse(heavy.mb));
    all.truncate(TOP);
    all
}

/// Um processo do Linux que não é de contêiner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resident {
    pub name: String,
    /// Serviço do systemd que o abriu, se houver.
    pub service: Option<String>,
    pub agent: bool,
    pub kilobytes: u64,
}

/// Lê a saída de [`PS_ARGS`]. Os de contêiner ficam de fora: quem os mede é o Docker.
pub fn parse_residents(output: &str) -> Result<Vec<Resident>, String> {
    let mut all = vec![];
    for line in output.lines().filter(|line| !line.trim().is_empty()) {
        let (kilobytes, group, comm, process) = parse_line(line).ok_or("resposta inesperada do ps")?;
        // Os do próprio kernel não têm memória
        if kilobytes == 0 || group.contains("/docker-") || group.contains("/docker/") {
            continue;
        }
        let agent = inventory::agent(&process);
        let name =
            agent.or_else(|| inventory::remote_editor(process.args)).or_else(|| inventory::interpreter(&process));
        // O nome que o kernel guarda não traz pasta nem argumento. Há programa que escreve um texto ali: só a primeira palavra serve
        let plain = || {
            let word = comm.split_whitespace().next().unwrap_or("").trim_start_matches(['-', '(']);
            word.split(['/', ':', '=', '@', ')']).next().unwrap_or("").to_string()
        };
        let name = name.map_or_else(plain, String::from);
        if name.is_empty() {
            continue;
        }
        let service = group.rsplit('/').next().filter(|unit| unit.ends_with(".service")).map(String::from);
        all.push(Resident { name, service, agent: agent.is_some(), kilobytes });
    }
    if all.is_empty() { Err("o ps não devolveu nenhum processo".into()) } else { Ok(all) }
}

fn parse_line(line: &str) -> Option<(u64, &str, &str, Process<'_>)> {
    let mut rest = line;
    inventory::word(&mut rest)?.parse::<u32>().ok()?;
    let parent = inventory::word(&mut rest)?.parse().ok()?;
    let kilobytes = inventory::word(&mut rest)?.parse().ok()?;
    let group = inventory::word(&mut rest)?;
    let rest = rest.trim_start();
    let end = rest.char_indices().nth(COMM_WIDTH).map_or(rest.len(), |(position, _)| position);
    let (comm, args) = rest.split_at(end);
    Some((kilobytes, group, comm.trim(), Process { parent, tty: None, args: args.trim() }))
}

/// Lê a saída de [`DOCKER_STATS_ARGS`]: nome e KB de cada contêiner.
pub fn parse_stats(output: &str) -> Option<Vec<(String, u64)>> {
    let mut all = vec![];
    for line in output.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let (name, usage) = line.split_once('|')?;
        let used = usage.split('/').next()?.trim();
        // Contêiner que parou durante a medida
        if used == "--" {
            continue;
        }
        let (number, unit) = used.split_at(used.find(|c: char| c.is_ascii_alphabetic())?);
        let factor = match unit {
            "B" => 1.0 / 1024.0,
            "KiB" => 1.0,
            "MiB" => 1024.0,
            "GiB" => 1024.0 * 1024.0,
            "TiB" => 1024.0 * 1024.0 * 1024.0,
            _ => return None,
        };
        all.push((name.into(), (number.trim().parse::<f64>().ok()? * factor).round() as u64));
    }
    Some(all)
}

/// Um campo de `/proc/meminfo`, em KB.
pub fn meminfo(text: &str, field: &str) -> Option<u64> {
    let line = text.lines().find_map(|line| line.strip_prefix(field)?.strip_prefix(':'))?;
    line.trim().strip_suffix("kB")?.trim().parse().ok()
}

/// O cache que o Linux devolve se alguém precisar, em MB. O "Shmem" está dentro do "Cached", mas é memória em uso.
pub fn cache_mb(text: &str) -> Option<u64> {
    let [buffers, cached, slab, shared] =
        ["Buffers", "Cached", "SReclaimable", "Shmem"].map(|field| meminfo(text, field));
    Some((buffers? + cached? + slab?).saturating_sub(shared?) / 1024)
}

/// O que não é aplicativo, ou já aparece de outra forma: a VM do WSL tem a própria medida, e estes são partes do Windows.
const NOT_APPS: [&str; 9] = [
    "_total",
    "idle",
    "system",
    "secure system",
    "registry",
    "memory compression",
    "vmmem",
    "vmmemwsl",
    "workmode-bandeja",
];

/// Lê "bytes nome" por processo do Windows. O "#2" é como o contador separa os de mesmo nome.
pub fn parse_apps(output: &str) -> Result<Vec<(String, u64)>, String> {
    let mut all = vec![];
    for line in output.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let (bytes, name) = line.split_once(' ').ok_or("resposta inesperada do Windows")?;
        let bytes: u64 = bytes.parse().map_err(|_| "resposta inesperada do Windows")?;
        let name = match name.rsplit_once('#') {
            Some((name, number)) if number.parse::<u32>().is_ok() => name,
            _ => name,
        };
        let lower = name.to_lowercase();
        if lower != "workmode" && !NOT_APPS.contains(&lower.as_str()) {
            all.push((name.into(), bytes / 1024));
        }
    }
    if all.is_empty() { Err("o Windows não devolveu nenhum processo".into()) } else { Ok(all) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(pid: u32, kilobytes: u64, group: &str, comm: &str, args: &str) -> String {
        format!("{pid:>7} {:>7} {kilobytes:>6} {group:<200} {comm:<20} {args}\n", 1)
    }
    fn heavy(name: &str, mb: u64) -> Heavy {
        Heavy { name: name.into(), mb }
    }

    #[test]
    fn soma_por_nome_e_mostra_so_os_maiores() {
        let items = [("Code", 300), ("code", 200), ("a", 90), ("b", 80), ("c", 70), ("d", 60), ("e", 50), ("f", 0)];
        let all = top(items.map(|(name, mb)| (name.to_string(), mb * 1024)));
        assert_eq!(all, [heavy("Code", 500), heavy("a", 90), heavy("b", 80), heavy("c", 70), heavy("d", 60)]);
        assert!(top([("pequeno".to_string(), 900)]).is_empty());
    }
    #[test]
    fn processo_sai_so_com_o_nome_sem_pasta_argumento_nem_usuario() {
        let id = "a".repeat(64);
        let ps = [
            line(2, 0, "0::/", "kthreadd", "[kthreadd]"),
            line(
                10,
                900,
                "0::/non-systemd",
                "MainThread",
                "node /home/pessoa-ficticia/.nvm/bin/codex --prompt segredo",
            ),
            line(11, 800, "0::/non-systemd", "claude", "claude --resume segredo"),
            line(12, 700, "0::/user.slice/x", "MainThread", "/usr/bin/node /home/pessoa-ficticia/segredo.js"),
            line(13, 600, "0::/user.slice/x", "npm run segredo", "npm run segredo --token abc"),
            line(14, 500, "0::/system.slice/ssh.service", "sshd-session", "sshd-session: pessoa-ficticia@pts/0"),
            line(15, 400, &format!("0::/system.slice/docker-{id}.scope"), "postgres", "postgres: pessoa-ficticia db"),
            line(16, 400, &format!("0::/docker/{id}"), "redis-server", "redis-server *:6379"),
            line(17, 300, "0::/system.slice/docker.service", "dockerd", "/usr/bin/dockerd -H fd://"),
            line(18, 200, "0::/user.slice/x", "x", "/home/Pessoa Ficticia/bin/x --senha abc"),
            line(19, 100, "0::/user.slice/x", "sh", "sh /home/pessoa-ficticia/.vscode-server/bin/code-server"),
            line(20, 90, "0::/system.slice/u.service", "(udev-worker)", "(udev-worker)"),
        ];
        let all = parse_residents(&ps.concat()).unwrap();
        let names: Vec<_> = all.iter().map(|item| item.name.as_str()).collect();
        assert_eq!(names, ["codex", "claude", "node", "npm", "sshd-session", "dockerd", "x", "vscode", "udev-worker"]);
        assert_eq!(all.iter().filter(|item| item.agent).count(), 2);
        assert_eq!(all[5].service.as_deref(), Some("docker.service"));
        assert!(all[0].service.is_none());
        let text = format!("{all:?}").to_lowercase();
        for secret in ["ficticia", "segredo", "abc", "token"] {
            assert!(!text.contains(secret), "{secret}: {text}");
        }
    }
    #[test]
    fn resposta_ilegivel_e_erro() {
        for output in ["", "error: unsupported option", "1 0 x"] {
            assert!(parse_residents(output).is_err(), "{output:?}");
        }
        assert!(parse_stats("sem barra").is_none() && parse_stats("a|3 parsecs / 1GiB").is_none());
        assert!(parse_apps("").is_err() && parse_apps("abc Code").is_err());
    }
    #[test]
    fn conteiner_com_nome_e_memoria() {
        let all = parse_stats("db|1.5GiB / 15GiB\ncache|512KiB / 15GiB\nsumiu|-- / --\n").unwrap();
        assert_eq!(all, [("db".to_string(), 1_572_864), ("cache".to_string(), 512)]);
    }
    #[test]
    fn cache_nao_conta_a_memoria_compartilhada_em_uso() {
        let text = "MemTotal: 900000 kB\nBuffers: 10240 kB\nCached: 2048000 kB\nSwapCached: 5 kB\nShmem: 409600 kB\nSReclaimable: 102400 kB\n";
        assert_eq!(cache_mb(text), Some(1710));
        assert_eq!(cache_mb("Cached: 1 kB\n"), None);
    }
    #[test]
    fn aplicativos_sem_a_vm_sem_o_workmode_e_sem_partes_do_windows() {
        let list = "9000000 _Total\r\n700 vmmemWSL\r\n500 Memory Compression\r\n300 workmode\r\n300 workmode-bandeja#1\r\n\
                    2097152 msedge\r\n1048576 msedge#1\r\n1048576 c#\r\n1048576 mc-fw-host\r\n";
        let all = top(parse_apps(list).unwrap());
        assert_eq!(all, [heavy("msedge", 3), heavy("c#", 1), heavy("mc-fw-host", 1)]);
    }
}
