//! Monta um perfil a partir de respostas. As perguntas são as mesmas no terminal, nas opções da CLI e na janela.

use crate::profile::{Mode, Profile};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const PRIMARY: &str = include_str!("../../config/primary.example.json");
const SECONDARY: &str = include_str!("../../config/secondary.example.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    Windows,
    Linux,
}

/// O que dá para descobrir sem perguntar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Computer {
    pub system: System,
    /// Conta aberta agora.
    pub user: String,
    /// `None` quando não foi possível medir.
    pub memory_gb: Option<u64>,
    pub processors: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Text,
    Number,
    YesNo,
    /// Itens separados por vírgula.
    List,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Question {
    /// Nome da resposta e da opção da CLI: `--git-email`.
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: Kind,
    pub default: String,
}

pub type Answers = BTreeMap<String, String>;

/// Chave, pergunta, ajuda e campo do perfil em que ela mexe.
type Entry = (&'static str, &'static str, &'static str, Kind, &'static str);

const WINDOWS: [Entry; 10] = [
    (
        "contas-secundarias",
        "Outras contas do Windows para isolar do seu ambiente",
        "Separe por vírgula. A que não existir é criada, e a senha é pedida na hora. Vazio: nenhuma",
        Kind::List,
        "/machine/secondaryUsers",
    ),
    (
        "empresa",
        "Nome da empresa ou do espaço de trabalho",
        "Aparece no AGENTS.md criado no Ubuntu",
        Kind::Text,
        "/workspace/company",
    ),
    (
        "areas",
        "Pastas de projetos a criar em ~/projetos",
        "Separe por vírgula. Use letras, números, ponto, traço e sublinhado",
        Kind::List,
        "/workspace/areas",
    ),
    ("git-nome", "Seu nome nos commits do Git", "Vazio: o Git fica como está", Kind::Text, "/git/name"),
    ("git-email", "Seu e-mail nos commits do Git", "Vazio: o Git fica como está", Kind::Text, "/git/email"),
    (
        "memoria",
        "Memória máxima para o Ubuntu, em GB",
        "O que ele não usar continua livre",
        Kind::Number,
        "/wsl/memory",
    ),
    (
        "modelos",
        "Baixar os modelos de IA?",
        "Três modelos do Ollama, alguns GB de download",
        Kind::YesNo,
        "/ollama/models",
    ),
    ("gpu", "Usar a placa de vídeo NVIDIA no Docker?", "Só se este computador tiver uma", Kind::YesNo, "/linux/gpu"),
    (
        "chave-ssh",
        "Criar uma chave SSH, se não houver?",
        "A senha da chave é pedida na hora",
        Kind::YesNo,
        "/linux/generateSshKey",
    ),
    (
        "edge",
        "Limitar a memória do Edge?",
        "Vale para todas as contas, e o Edge passa a mostrar \"gerenciado pela sua organização\"",
        Kind::YesNo,
        "/machine/edgePolicies/enabled",
    ),
];

const LINUX: [Entry; 2] = [
    (
        "servicos",
        "Serviços da sua conta para ligar e desligar junto",
        "Serviços do systemd, como api.service, separados por vírgula. Não inclua os da sessão gráfica. Vazio: nenhum",
        Kind::List,
        "/lifecycle/userServices",
    ),
    ("porta-ollama", "Porta do Ollama", "A 11434 é a padrão", Kind::Number, "/ollama/port"),
];

const BOTH: [Entry; 1] = [(
    "compose",
    "Arquivos do Docker Compose para subir ao ligar",
    "Caminho completo no Linux, como /home/ana/projetos/api/compose.yml, separados por vírgula. Vazio: nenhum",
    Kind::List,
    "/lifecycle/composeFiles",
)];

fn entries(system: System, mode: Mode) -> Vec<Entry> {
    let own = match system {
        System::Windows => WINDOWS.to_vec(),
        System::Linux => LINUX.to_vec(),
    };
    // A conta secundária nunca altera a máquina
    let machine = |entry: &Entry| entry.4.starts_with("/machine/");
    own.into_iter().chain(BOTH).filter(|entry| mode == Mode::Primary || !machine(entry)).collect()
}

/// Todas as chaves, para a CLI reconhecer as opções antes de saber o tipo da conta.
pub fn keys() -> impl Iterator<Item = &'static str> {
    WINDOWS.iter().chain(&LINUX).chain(&BOTH).map(|entry| entry.0)
}

pub fn questions(computer: &Computer, mode: Mode) -> Vec<Question> {
    let base = base(computer, mode);
    entries(computer.system, mode)
        .into_iter()
        .map(|(key, label, help, kind, field)| {
            let value = base.pointer(field).unwrap_or(&Value::Null);
            let default = match (key, value) {
                ("areas", Value::Array(areas)) => {
                    areas.iter().filter_map(|area| area["name"].as_str()).collect::<Vec<_>>().join(", ")
                }
                ("memoria", Value::String(size)) => size.trim_end_matches("GB").into(),
                ("modelos", Value::Array(models)) => yes_no(!models.is_empty()),
                (_, Value::Array(items)) => items.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "),
                (_, Value::Bool(on)) => yes_no(*on),
                (_, Value::String(text)) => text.clone(),
                (_, other) => other.to_string(),
            };
            Question { key, label, help, kind, default }
        })
        .collect()
}

/// O exemplo do projeto, já com o que se sabe do computador.
fn base(computer: &Computer, mode: Mode) -> Value {
    let text = if mode == Mode::Primary { PRIMARY } else { SECONDARY };
    let mut value: Value = serde_json::from_str(text).expect("o exemplo é conferido nos testes");
    let root = value.as_object_mut().expect("o exemplo é um objeto");
    // O caminho do esquema só vale dentro da pasta do projeto
    root.remove("$schema");
    root.insert("windowsUser".into(), computer.user.clone().into());
    match computer.system {
        System::Windows => {
            let example = |text: &str| text.trim_end_matches("GB").parse().unwrap_or(8);
            let limit: u64 = example(value["wsl"]["memory"].as_str().unwrap_or_default());
            let memory = computer.memory_gb.map_or(limit, |total| (total / 2).clamp(2, limit));
            value["wsl"]["memory"] = format!("{memory}GB").into();
            let processors = value["wsl"]["processors"].as_u64().unwrap_or(8);
            value["wsl"]["processors"] = processors.min(computer.processors.max(1) as u64).into();
        }
        System::Linux => {
            root.remove("wsl");
            value["machine"]["edgePolicies"]["enabled"] = false.into();
            // O campo é obrigatório no formato, mas só o Windows o confere
            value["windowsUser"] = linux_name(&computer.user).into();
            value["lifecycle"]["userServices"] = json!([]);
        }
    }
    value
}

fn linux_name(user: &str) -> String {
    let name: String = user.chars().filter(|c| c.is_ascii_alphanumeric() || "._-".contains(*c)).take(20).collect();
    if name.is_empty() { "linux".into() } else { name }
}

/// O perfil pronto para gravar, já conferido. Resposta que falta usa o padrão. O erro traz um problema por item, com o nome da
/// pergunta.
pub fn draft(computer: &Computer, mode: Mode, answers: &Answers) -> Result<String, Vec<String>> {
    let entries = entries(computer.system, mode);
    let mut errors: Vec<String> = answers
        .keys()
        .filter(|key| !entries.iter().any(|entry| entry.0 == key.as_str()))
        .map(|key| format!("{key}: não se aplica a este perfil"))
        .collect();
    let mut value = base(computer, mode);
    for (key, label, _, kind, field) in &entries {
        let Some(answer) = answers.get(*key).map(|answer| answer.trim()) else { continue };
        let target = value.pointer_mut(field).expect("o campo existe no exemplo");
        match read(key, *kind, answer, target) {
            Ok(new) => *target = new,
            Err(problem) => errors.push(format!("{label}: {problem}")),
        }
    }
    if errors.is_empty()
        && let Err(problems) = Profile::parse(&value.to_string())
    {
        errors.extend(problems.iter().map(|problem| friendly(problem, &entries)));
    }
    if errors.is_empty() { Ok(format!("{value:#}\n")) } else { Err(errors) }
}

fn read(key: &str, kind: Kind, answer: &str, now: &Value) -> Result<Value, &'static str> {
    Ok(match kind {
        Kind::Text => answer.into(),
        Kind::Number => {
            let number: u64 = answer.parse().map_err(|_| "digite um número inteiro")?;
            if key == "memoria" {
                if number == 0 {
                    return Err("use pelo menos 1 GB");
                }
                format!("{number}GB").into()
            } else {
                number.into()
            }
        }
        Kind::YesNo => {
            let on = match answer.to_lowercase().as_str() {
                "s" | "sim" => true,
                "n" | "não" | "nao" => false,
                _ => return Err("responda sim ou não"),
            };
            match now {
                Value::Array(models) => if on { models.clone() } else { vec![] }.into(),
                _ => on.into(),
            }
        }
        Kind::List => {
            let items = answer.split(',').map(str::trim).filter(|item| !item.is_empty());
            if key != "areas" {
                return Ok(items.collect::<Vec<_>>().into());
            }
            // Área que já está no exemplo mantém a descrição dela
            let known = |name: &str| now.as_array().and_then(|areas| areas.iter().find(|area| area["name"] == name));
            let new = |name: &str| json!({ "name": name, "description": format!("projetos de {name}") });
            items.map(|name| known(name).cloned().unwrap_or_else(|| new(name))).collect::<Vec<_>>().into()
        }
    })
}

fn yes_no(on: bool) -> String {
    if on { "sim" } else { "não" }.into()
}

/// "perfil.git.email: formato inválido" vira "Seu e-mail nos commits do Git: formato inválido".
fn friendly(problem: &str, entries: &[Entry]) -> String {
    let (path, reason) = problem.split_once(": ").unwrap_or(("", problem));
    let path = path.trim_start_matches("perfil").replace('.', "/");
    if path == "/windowsUser" {
        return "O nome da sua conta do Windows tem um caractere que o setup não aceita, ou mais de 20 letras".into();
    }
    let found = entries
        .iter()
        .find(|entry| path.strip_prefix(entry.4).is_some_and(|rest| rest.is_empty() || rest.starts_with(['[', '/'])));
    found.map_or_else(|| problem.to_string(), |entry| format!("{}: {reason}", entry.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn computer(system: System) -> Computer {
        Computer { system, user: "ana".into(), memory_gb: Some(16), processors: 4 }
    }
    fn answers(list: &[(&str, &str)]) -> Answers {
        list.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect()
    }
    fn value(computer: &Computer, mode: Mode, list: &[(&str, &str)]) -> Value {
        let text = draft(computer, mode, &answers(list)).unwrap();
        Profile::parse(&text).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    #[test]
    fn so_com_os_padroes_o_perfil_ja_e_valido_e_cabe_no_computador() {
        let windows = computer(System::Windows);
        let primary = value(&windows, Mode::Primary, &[]);
        assert_eq!((primary["windowsUser"].as_str(), primary["mode"].as_str()), (Some("ana"), Some("primary")));
        assert_eq!((primary["wsl"]["memory"].as_str(), primary["wsl"]["processors"].as_u64()), (Some("8GB"), Some(4)));
        assert!(primary.get("$schema").is_none());
        let secondary = value(&windows, Mode::Secondary, &[]);
        assert_eq!(
            (secondary["mode"].as_str(), secondary["ollama"]["port"].as_u64()),
            (Some("secondary"), Some(11435))
        );
        for (total, expected) in [(None, "12GB"), (Some(64), "12GB"), (Some(3), "2GB")] {
            let profile = value(&Computer { memory_gb: total, ..windows.clone() }, Mode::Primary, &[]);
            assert_eq!(profile["wsl"]["memory"], expected);
        }
    }
    #[test]
    fn responder_com_os_padroes_mostrados_da_o_mesmo_perfil() {
        for (system, mode) in
            [(System::Windows, Mode::Primary), (System::Windows, Mode::Secondary), (System::Linux, Mode::Primary)]
        {
            let computer = computer(system);
            let shown = questions(&computer, mode).into_iter().map(|q| (q.key.to_string(), q.default)).collect();
            assert_eq!(draft(&computer, mode, &shown), draft(&computer, mode, &Answers::new()), "{system:?} {mode:?}");
        }
    }
    #[test]
    fn respostas_vao_para_os_campos_certos() {
        let list = [
            ("contas-secundarias", "Zig, Beto"),
            ("empresa", "Acme"),
            ("areas", "pessoal, loja"),
            ("git-nome", "Ana"),
            ("memoria", "6"),
            ("modelos", "não"),
            ("gpu", "n"),
            ("edge", "nao"),
            ("compose", "/home/ana/a.yml,/home/ana/b.yaml,"),
        ];
        let profile = value(&computer(System::Windows), Mode::Primary, &list);
        assert_eq!(profile["machine"]["secondaryUsers"], json!(["Zig", "Beto"]));
        assert_eq!(profile["workspace"]["company"], "Acme");
        assert_eq!(profile["workspace"]["areas"][0]["description"], "projetos pessoais, P&D");
        assert_eq!(profile["workspace"]["areas"][1], json!({"name": "loja", "description": "projetos de loja"}));
        assert_eq!((&profile["git"]["name"], &profile["wsl"]["memory"]), (&json!("Ana"), &json!("6GB")));
        assert_eq!((&profile["ollama"]["models"], &profile["linux"]["gpu"]), (&json!([]), &json!(false)));
        assert_eq!(profile["machine"]["edgePolicies"]["enabled"], false);
        assert_eq!(profile["lifecycle"]["composeFiles"], json!(["/home/ana/a.yml", "/home/ana/b.yaml"]));
    }
    #[test]
    fn linux_nativo_nao_tem_wsl_e_aceita_servicos_da_conta() {
        let odd = Computer { user: "nome.muito-grande-para-o-windows@x".into(), ..computer(System::Linux) };
        let profile = value(&odd, Mode::Primary, &[("servicos", "api.service"), ("porta-ollama", "11500")]);
        assert!(profile.get("wsl").is_none());
        assert_eq!(profile["lifecycle"]["userServices"], json!(["api.service"]));
        assert_eq!(
            (&profile["ollama"]["port"], &profile["windowsUser"]),
            (&json!(11500), &json!("nome.muito-grande-pa"))
        );
    }
    #[test]
    fn problema_aparece_com_o_nome_da_pergunta() {
        let windows = computer(System::Windows);
        let cases = [
            ("git-email", "sem-arroba", "Seu e-mail nos commits do Git: formato inválido"),
            ("areas", "", "Pastas de projetos a criar em ~/projetos: lista vazia"),
            ("areas", "com espaço", "Pastas de projetos a criar em ~/projetos: formato inválido"),
            ("memoria", "muita", "Memória máxima para o Ubuntu, em GB: digite um número inteiro"),
            ("memoria", "0", "Memória máxima para o Ubuntu, em GB: use pelo menos 1 GB"),
            ("gpu", "talvez", "Usar a placa de vídeo NVIDIA no Docker?: responda sim ou não"),
            ("compose", "compose.yml", "Arquivos do Docker Compose para subir ao ligar: formato inválido"),
            ("servicos", "x.service", "servicos: não se aplica a este perfil"),
        ];
        for (key, answer, expected) in cases {
            assert_eq!(draft(&windows, Mode::Primary, &answers(&[(key, answer)])), Err(vec![expected.into()]), "{key}");
        }
        let long = Computer { user: "x".repeat(21), ..windows.clone() };
        assert!(draft(&long, Mode::Primary, &Answers::new()).unwrap_err()[0].contains("conta do Windows"));
        // A conta secundária nunca altera a máquina, então nem pergunta
        assert!(questions(&windows, Mode::Secondary).iter().all(|q| q.key != "edge" && q.key != "contas-secundarias"));
    }
}
