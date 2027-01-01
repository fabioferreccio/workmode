//! Preparar o computador: simular, mostrar, pedir confirmação e aplicar o que falta, na ordem certa. Quem instala é o setup do
//! projeto (`setup.ps1`); aqui está só o que decide o próximo passo. A CLI e a janela diferem apenas em como perguntam e mostram.

use crate::{Lock, Mode, Profile};
use serde::Serialize;

/// Componentes que o `setup.ps1` só altera como administrador.
pub const MACHINE: [&str; 6] = ["wsl", "vcredist", "maestri", "ollama-dir", "edge", "accounts"];
/// Componentes da conta do Windows. O que não está em nenhuma das duas listas é de dentro do Ubuntu.
pub const ACCOUNT: [&str; 7] = ["wslconfig", "ollama-env", "ollama", "ollama-models", "vscode", "distro", "linux"];

/// Sem eles, seguir estragaria a etapa seguinte: nada roda sem o WSL, e os modelos iriam para a pasta errada.
const REQUIRED: [&str; 2] = ["wsl", "ollama-dir"];

/// Vezes que a parte da conta é repetida. Cada uma resolve o que dependia da anterior.
const ROUNDS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Found {
    Ok,
    Absent,
    /// Existe, mas diferente do perfil: só muda se a pessoa escolher.
    Different,
    /// Não foi possível conferir ou aplicar.
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    pub name: String,
    pub title: String,
    pub state: Found,
    pub detail: String,
    /// O que o setup disse que faria.
    pub changes: Vec<String>,
}

impl Item {
    pub fn new(name: &str, state: Found, detail: &str) -> Self {
        Self { name: name.into(), title: title(name).into(), state, detail: detail.trim().into(), changes: vec![] }
    }
    pub fn is_machine(&self) -> bool {
        MACHINE.contains(&self.name.as_str())
    }
    fn is_linux(&self) -> bool {
        !self.is_machine() && !ACCOUNT.contains(&self.name.as_str())
    }
    fn is_inner_pending(&self) -> bool {
        self.is_linux() && self.state != Found::Ok
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Report {
    pub items: Vec<Item>,
    /// O Workmode foi aberto como administrador: a parte da conta não pode ser feita assim.
    #[serde(skip)]
    pub elevated: bool,
    /// Aqui nada é instalado: o que falta é com a pessoa. É o caso do Linux nativo.
    pub manual: bool,
}

impl Report {
    /// Lê a saída ou o log do `setup.ps1`. Sem a linha de resumo, ele parou antes do fim, e o motivo é o erro.
    pub fn parse(text: &str) -> Result<Self, String> {
        let (mut report, mut complete, mut stopped) = (Self::default(), false, None);
        for line in text.lines().map(|line| without_time(line.trim_end())) {
            if let Some(rest) = line.strip_prefix('[')
                && let Some((state, rest)) = rest.split_once(']')
                && let Some(state) = found(state)
            {
                let rest = rest.trim_start();
                let (name, detail) = rest.split_once(' ').unwrap_or((rest, ""));
                report.items.push(Item::new(name, state, detail));
            } else if let Some(change) = line.strip_prefix("    [simulação] ") {
                if let Some(item) = report.items.last_mut() {
                    item.changes.push(change.into());
                }
            } else if let Some((name, reason)) =
                line.strip_prefix("    ERRO em ").and_then(|rest| rest.split_once(": "))
            {
                report.items.retain(|item| item.name != name);
                report.items.push(Item::new(name, Found::Failed, reason));
            } else if let Some(detail) = line.strip_prefix("    Conferido: ") {
                if let Some(item) = report.items.last_mut() {
                    (item.state, item.detail) = (Found::Ok, detail.into());
                }
            } else if let Some(reason) = line.strip_prefix("ERRO: ") {
                stopped = Some(reason.to_string());
            } else if line.starts_with("Windows | ") {
                report.elevated = line.ends_with("| administrador");
            } else if line.starts_with("Resumo: ") {
                complete = true;
            }
        }
        match stopped {
            Some(reason) => Err(reason),
            None if !complete => Err("o setup parou antes do fim".into()),
            None => Ok(report),
        }
    }

    fn get(&self, name: &str) -> Option<&Item> {
        self.items.iter().find(|item| item.name == name)
    }
    fn is(&self, name: &str, state: Found) -> bool {
        self.get(name).is_some_and(|item| item.state == state)
    }
    /// O que falta, fora o que a pessoa preferiu manter.
    fn pending(&self, agreed: &[String]) -> Vec<&Item> {
        let wanted = |item: &&Item| match item.state {
            Found::Ok => false,
            Found::Different => agreed.contains(&item.name),
            Found::Absent | Found::Failed => true,
        };
        self.items.iter().filter(wanted).collect()
    }
    /// Tudo o que não está certo, para o resumo do fim.
    pub fn left(&self) -> Vec<Item> {
        self.items.iter().filter(|item| item.state != Found::Ok).cloned().collect()
    }
}

/// Os itens como a pessoa os vê. "Programas dentro do Ubuntu" resume os de lá: quando eles estão na lista com o motivo de cada
/// um, o resumo só repetiria.
pub fn shown(items: &[Item]) -> Vec<Item> {
    let summary = items.iter().any(|item| item.name == "linux" && item.state == Found::Absent);
    let detailed = summary && items.iter().any(Item::is_inner_pending);
    let mut items = items.to_vec();
    if detailed {
        items.retain(|item| item.name != "linux");
        for item in items.iter_mut().filter(|item| item.is_linux() && !item.title.is_empty()) {
            item.title = format!("Ubuntu: {}", item.title);
        }
    }
    items
}

/// O log traz a hora na frente de cada linha.
fn without_time(line: &str) -> &str {
    let time = |c: (usize, char)| if c.0 == 2 || c.0 == 5 { c.1 == ':' } else { c.1.is_ascii_digit() };
    match line.split_at_checked(8) {
        Some((head, rest)) if head.char_indices().all(time) => rest.strip_prefix(' ').unwrap_or(rest),
        _ => line,
    }
}

fn found(state: &str) -> Option<Found> {
    match state {
        "ok" => Some(Found::Ok),
        "ausente" => Some(Found::Absent),
        "divergente" => Some(Found::Different),
        _ => None,
    }
}

/// Existe um componente com este nome, no Windows ou dentro do Ubuntu.
pub fn exists(name: &str) -> bool {
    !title(name).is_empty()
}

/// Nome para quem não conhece o setup. Componente sem nome aqui aparece só com o dele.
fn title(name: &str) -> &'static str {
    match name {
        "wsl" => "WSL, que roda o Linux dentro do Windows",
        "vcredist" => "Visual C++, exigido por outros programas",
        "maestri" => "Maestri",
        "ollama-dir" => "Pasta dos modelos de IA",
        "edge" => "Limites de memória do Edge",
        "accounts" => "Contas secundárias do Windows",
        "wslconfig" => "Limite de memória do WSL",
        "ollama-env" => "Configuração do Ollama",
        "ollama" => "Ollama, que roda os modelos de IA",
        "ollama-models" => "Modelos de IA",
        "vscode" => "VS Code",
        "distro" => "Ubuntu",
        "linux" => "Programas dentro do Ubuntu",
        "packages" => "Pacotes básicos",
        "wsl-conf" => "Serviços (systemd)",
        "docker" => "Docker",
        "nvidia" => "Placa de vídeo no Docker",
        "node" => "Node.js",
        "shell" => "Configuração do terminal",
        "claude" => "Claude Code",
        "codex" => "Codex",
        "codex-config" => "Configuração do Codex",
        "agy" => "Antigravity",
        "gh" => "GitHub no terminal",
        "glab" => "GitLab no terminal",
        "lazygit" => "Lazygit",
        "lazydocker" => "Lazydocker",
        "git" => "Nome e e-mail do Git",
        "ssh" => "Chave SSH",
        "workspace" => "Pastas de projetos",
        "rag-local" => "Busca local nos projetos",
        "skills" => "Skills dos agentes",
        "ollama-link" => "Acesso ao Ollama",
        "compose" => "Docker Compose",
        "icone" => "Ícone na barra do GNOME",
        _ => "",
    }
}

/// Como terminou a etapa que pede administrador.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Elevated {
    /// A pessoa respondeu "não" ao Windows.
    Denied,
    /// O log da etapa, ou o motivo de ele não existir.
    Ran(Result<String, String>),
}

/// O que cada sistema precisa oferecer. Fora [`Host::simulate`] e [`Host::linux_user_exists`], tudo aqui altera algo.
pub trait Host {
    /// Roda a simulação. Nunca altera nada.
    fn simulate(&self) -> Result<Report, String>;
    fn linux_user_exists(&self) -> Result<bool, String>;
    fn lock(&self) -> Result<Lock, String>;
    /// Aplica só estes componentes como administrador, em uma janela visível, e espera terminar.
    fn apply_machine(&mut self, only: &[String], overwrite: &[String]) -> Result<Elevated, String>;
    /// Aplica só estes componentes na conta atual, com um terminal para as senhas, e espera terminar.
    fn apply_account(&mut self, only: &[String], overwrite: &[String]) -> Result<(), String>;
    /// Abre o Ubuntu para a pessoa criar o usuário dela e espera a janela fechar.
    fn create_linux_user(&mut self) -> Result<(), String>;
    /// Abre o Ollama e espera ele responder.
    fn open_ollama(&mut self) -> Result<(), String>;
    /// Pede ao Windows para continuar daqui na próxima entrada nesta conta.
    fn schedule(&mut self) -> Result<(), String>;
    /// Desfaz o [`Host::schedule`]. Sem nada agendado, não faz nada.
    fn unschedule(&mut self) -> Result<(), String>;
}

/// Como a pessoa acompanha e decide.
pub trait Talk {
    fn step(&mut self, text: &str);
    /// Mostra o que foi encontrado e espera. Devolve os diferentes que podem ser trocados, ou `None` se a pessoa desistiu.
    fn review(&mut self, report: &Report) -> Option<Vec<String>>;
    /// A pessoa desistiu enquanto algo rodava.
    fn cancelled(&self) -> bool;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// Dá para ligar. `left` é o que ficou diferente ou faltando.
    Ready {
        left: Vec<Item>,
    },
    /// Falta reiniciar o Windows; a continuação já está agendada, ou o texto diz por que não foi possível.
    Restart {
        not_scheduled: Option<String>,
    },
    Cancelled,
    /// Não dá para continuar sem a pessoa resolver algo.
    Stuck {
        why: String,
        left: Vec<Item>,
    },
}

pub const ELEVATED: &str = "O Workmode está aberto como administrador. Feche-o e abra normalmente: a permissão é pedida só na etapa que precisa dela.";
const DENIED: &str = "A permissão de administrador não foi concedida, e nada foi alterado na máquina.";

/// Percorre tudo até poder ligar. A continuação agendada só sobrevive quando falta mesmo reiniciar: desistir ou falhar em
/// qualquer ponto a cancela.
pub fn prepare(host: &mut dyn Host, talk: &mut dyn Talk, profile: &Profile) -> Result<End, String> {
    host.unschedule()?;
    let mut end = steps(host, talk, profile);
    if talk.cancelled() {
        end = Ok(End::Cancelled);
    }
    if !matches!(end, Ok(End::Restart { not_scheduled: None })) {
        host.unschedule()?;
    }
    end
}

fn steps(host: &mut dyn Host, talk: &mut dyn Talk, profile: &Profile) -> Result<End, String> {
    talk.step("Conferindo o que já existe. Nada é alterado agora.");
    let mut report = host.simulate()?;
    if report.elevated {
        return Err(ELEVATED.into());
    }
    if report.left().is_empty() {
        return Ok(End::Ready { left: vec![] });
    }
    let Some(agreed) = talk.review(&report) else { return Ok(End::Cancelled) };
    if report.manual {
        return Ok(if report.items.iter().any(|item| item.state == Found::Failed) {
            stuck("Falta algo que o Workmode não instala no Linux. Resolva o que está marcado e repita.", &report)
        } else {
            End::Ready { left: report.left() }
        });
    }
    let _lock = host.lock()?;

    let machine = names(report.pending(&agreed).into_iter().filter(|item| item.is_machine()));
    if !machine.is_empty() && profile.mode == Mode::Secondary {
        if report.get("wsl").is_some_and(|item| item.state != Found::Ok) {
            return Ok(stuck(
                "A conta principal precisa preparar a máquina primeiro: esta conta nunca a altera.",
                &report,
            ));
        }
    } else if !machine.is_empty() {
        talk.step(
            "O Windows vai pedir permissão de administrador. Se nada aparecer, clique no escudo que pisca na barra de tarefas. \
             Depois, acompanhe a janela que se abriu.",
        );
        let first_wsl = report.is("wsl", Found::Absent);
        let log = match host.apply_machine(&machine, &agreed)? {
            Elevated::Denied => return Ok(stuck(DENIED, &report)),
            Elevated::Ran(log) => log?,
        };
        let applied = Report::parse(&log)?;
        if talk.cancelled() {
            return Ok(End::Cancelled);
        }
        if let Some(item) =
            applied.items.iter().find(|i| i.state == Found::Failed && REQUIRED.contains(&i.name.as_str()))
        {
            let why = format!("A etapa de administrador não terminou: {}.", item.detail.trim_end_matches('.'));
            return Ok(stuck(&why, &applied));
        }
        if first_wsl {
            return restart(host);
        }
        talk.step("Conferindo de novo.");
        report = host.simulate()?;
    }

    let (mut last, mut opened_ollama, mut asked_user) = (vec![], false, false);
    for _ in 0..ROUNDS {
        if talk.cancelled() {
            return Ok(End::Cancelled);
        }
        let has_distro = report.is("distro", Found::Ok);
        let pending: Vec<&Item> = report.pending(&agreed).into_iter().filter(|item| !item.is_machine()).collect();
        if has_distro && pending.iter().any(|item| item.name == "linux") && !host.linux_user_exists()? {
            if asked_user {
                return Ok(stuck("O Ubuntu ainda não tem um usuário seu.", &report));
            }
            talk.step(
                "O Ubuntu abriu em outra janela. Crie nela o seu nome de usuário e uma senha; quando aparecer a linha de comando, \
                 feche essa janela para continuar.",
            );
            host.create_linux_user()?;
            asked_user = true;
        } else if !opened_ollama && report.is("ollama", Found::Ok) && closed(&report) {
            talk.step("Abrindo o Ollama.");
            host.open_ollama()?;
            opened_ollama = true;
        } else {
            // Sem a distro, a parte de dentro dela só daria erro. Com detalhes, vão só os que faltam lá dentro, sem os que a
            // pessoa preferiu manter
            let inner = report.items.iter().any(Item::is_inner_pending);
            let now = names(pending.into_iter().filter(|item| item.name != "linux" || (has_distro && !inner)));
            if now.is_empty() || now == last {
                break;
            }
            talk.step(
                "Instalando o que falta na sua conta, na outra janela. Pode demorar bastante. Se ela pedir uma senha, é a do seu \
                 usuário do Ubuntu ou a da nova chave SSH.",
            );
            host.apply_account(&now, &agreed)?;
            last = now;
        }
        let without_systemd = report.is("wsl-conf", Found::Absent);
        if talk.cancelled() {
            return Ok(End::Cancelled);
        }
        talk.step("Conferindo de novo.");
        report = host.simulate()?;
        // O systemd só vale depois que o WSL reinicia, e encerrar o WSL fecharia o que a pessoa tem aberto
        if without_systemd && report.is("wsl-conf", Found::Ok) {
            return restart(host);
        }
    }
    if !report.is("distro", Found::Ok) {
        return Ok(stuck("O Ubuntu não foi instalado.", &report));
    }
    Ok(End::Ready { left: report.left() })
}

fn restart(host: &mut dyn Host) -> Result<End, String> {
    Ok(End::Restart { not_scheduled: host.schedule().err() })
}

fn stuck(why: &str, report: &Report) -> End {
    End::Stuck { why: why.into(), left: report.left() }
}

fn names<'a>(items: impl Iterator<Item = &'a Item>) -> Vec<String> {
    items.map(|item| item.name.clone()).collect()
}

/// O Ollama está instalado, mas fechado.
fn closed(report: &Report) -> bool {
    report.get("ollama-models").is_some_and(|item| item.state == Found::Absent && item.detail.contains("não responde"))
}

#[cfg(test)]
#[path = "setup_tests.rs"]
mod tests;
