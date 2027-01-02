use crate::{automation, updates};
use workmode_core::preparation::draft::{self, Answers};
use workmode_core::{Command, Mode, Place, Tool};

pub const USAGE: &str = "\
Uso: workmode <comando> --profile <arquivo.json> [opções]

Para começar (sem --profile, usam o perfil da sua conta):
  init        pergunta o que precisa e cria o perfil
  setup       mostra o que falta neste computador, instala depois de confirmar e liga
              o ambiente. No Linux nativo, só confere: não instala nada

Comandos:
  status      mostra o estado e o consumo, sem ligar nada
  on          liga o ambiente e sobe os serviços do perfil
  pause       para os contêineres e descarrega os modelos do Ollama
  off         pausa e, no Windows, encerra a distro do perfil
  reclaim     libera memória sem fechar nada: modelos do Ollama, cache do Linux e, no
              Windows, páginas paradas dos aplicativos

Uma coisa só:
  stop <contêiner>    para o contêiner
  unload <modelo>     descarrega o modelo do Ollama e devolve a memória de vídeo
  end <programa>      encerra um programa da sua conta; nunca uma parte do sistema

Projetos Git, em ~/projetos (só leitura e sem usar a rede):
  projects             lista os projetos, com a branch e o que mudou em cada um
  lazygit <projeto>    abre o lazygit na pasta dele, em um terminal novo
  terminal <projeto>   abre um terminal na pasta dele
                       <projeto> é o caminho ou, se só um tiver aquele nome, o nome

Servidor do Ollama:
  ollama              mostra se ele está ligado e quem cuida dele
  ollama start|stop   liga ou para o servidor, sem mexer no resto do ambiente
  ollama manage       o Workmode o liga e o desliga com o ambiente, e ele deixa de
                      iniciar com o sistema
  ollama system       volta a iniciar com o sistema, e o Workmode não mexe nele

Manutenção, com o ambiente desligado:
  compact     devolve ao Windows o espaço livre do disco virtual do WSL (.vhdx)

Agir sozinho (vale com a bandeja aberta; não usa --profile):
  automation  mostra as regras ou, com as opções abaixo, muda

Atualizações (não usa --profile):
  check-update   mostra a versão instalada, o que mudou nela e se há uma mais nova. Consulta
                 o GitHub só nessa hora, e não baixa nem instala nada

Opções:
  --profile <arquivo>  perfil usado no setup
  --dry-run            só mostra o que seria feito (menos no status)
  --yes                não pede confirmação (menos no status)
  --in <environment|computer>  no end: onde procurar, se o programa estiver nos dois
  --json               resposta em JSON; nunca faz perguntas
  --version, --help

Opções do init (o que faltar é perguntado ou, com --yes, usa o padrão):
  --mode <primary|secondary>   conta principal ou secundária do Windows
  --empresa --areas --git-nome --git-email --memoria --modelos --gpu --chave-ssh
  --edge --contas-secundarias --compose --servicos --porta-ollama   cada uma com um valor

Opções do automation:
  --idle <minutos|off>        depois de um tempo sem uso
  --daily <HH:MM|off>         em um horário
  --days <weekdays|all>       de segunda a sexta ou todos os dias
  --idle-action --daily-action <pause|off>   off só desliga sem sessões abertas
  --off-with-sessions <yes|no>   permite desligar mesmo com sessões abertas

Opções do check-update:
  --include-prereleases   conta também as versões de teste, mesmo que a opção esteja desligada
                          nas configurações

Opções do setup:
  --overwrite <a,b>    troca também estes componentes, que já existem diferentes do perfil
  --wait               no fim, espera Enter antes de fechar

Saída: 0 certo | 1 erro | 2 há pendência, falta confirmação ou falta reiniciar
";

#[derive(Debug, PartialEq, Eq)]
pub enum Request {
    Help,
    Version,
    Run(Options),
    Prepare(Prepare),
    Automation(automation::Options),
    CheckUpdate(updates::Options),
}

/// `init` e `setup`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Prepare {
    pub init: bool,
    /// `None` é o perfil padrão da conta.
    pub profile: Option<String>,
    pub mode: Option<Mode>,
    pub answers: Answers,
    pub overwrite: Vec<String>,
    pub json: bool,
    pub dry_run: bool,
    pub yes: bool,
    pub wait: bool,
}

enum Name {
    Init,
    Setup,
    Automation,
    CheckUpdate,
    Run(Task),
    /// Falta o nome do alvo, que vem depois.
    One(Kind),
    /// Falta o projeto, que vem depois.
    Open(Tool),
    /// A palavra que vem depois é opcional.
    Ollama,
}

/// O que o comando com alvo alcança.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Container,
    Model,
    Program,
}

/// O que fazer com o servidor do Ollama.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Server {
    Start,
    Stop,
    Manage,
    System,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Task {
    Status,
    Run(Command),
    /// Liberar memória.
    Reclaim,
    /// Compactar o disco virtual.
    Compact,
    /// Listar os projetos.
    Projects,
    /// Abrir algo em um projeto.
    Open {
        tool: Tool,
        project: String,
    },
    /// O servidor do Ollama. Sem nada, só mostra.
    Ollama(Option<Server>),
    /// Parar, descarregar ou encerrar uma coisa só.
    One {
        kind: Kind,
        name: String,
        place: Option<Place>,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub struct Options {
    pub task: Task,
    pub profile: String,
    pub json: bool,
    pub dry_run: bool,
    pub yes: bool,
}

pub fn parse(args: &[String]) -> Result<Request, String> {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        return Ok(Request::Help);
    }
    if args.iter().any(|a| a == "--version" || a == "-V") {
        return Ok(Request::Version);
    }
    let (mut command, mut target, mut place, mut prepare) = (None, None, None, Prepare::default());
    let (mut rules, mut prereleases) = (vec![], false);
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value =
            || rest.next().filter(|v| !v.starts_with("--")).cloned().ok_or(format!("falta o valor de {arg}"));
        match arg.as_str() {
            "--json" => prepare.json = true,
            "--dry-run" => prepare.dry_run = true,
            "--yes" => prepare.yes = true,
            "--include-prereleases" => prereleases = true,
            "--wait" => prepare.wait = true,
            "--profile" => prepare.profile = Some(value()?),
            "--overwrite" => prepare.overwrite = value()?.split(',').map(|name| name.trim().into()).collect(),
            "--in" => {
                place = Some(match value()?.as_str() {
                    "environment" => Place::Environment,
                    "computer" => Place::Computer,
                    other => return Err(format!("--in é environment ou computer, não {other}")),
                });
            }
            "--mode" => {
                prepare.mode = Some(match value()?.as_str() {
                    "primary" => Mode::Primary,
                    "secondary" => Mode::Secondary,
                    other => return Err(format!("--mode é primary ou secondary, não {other}")),
                });
            }
            option if automation::KEYS.iter().any(|key| option.strip_prefix("--") == Some(key)) => {
                rules.push((option[2..].to_string(), value()?));
            }
            option if option.starts_with('-') => {
                let key = draft::keys().find(|key| option.strip_prefix("--") == Some(key));
                let key = key.ok_or_else(|| format!("opção desconhecida: {option}"))?;
                prepare.answers.insert(key.into(), value()?);
            }
            name if matches!(command, Some(Name::One(_) | Name::Open(_) | Name::Ollama)) && target.is_none() => {
                target = Some(name.to_string())
            }
            name => {
                let parsed = match name {
                    "init" => Name::Init,
                    "setup" => Name::Setup,
                    "automation" => Name::Automation,
                    "check-update" => Name::CheckUpdate,
                    "status" => Name::Run(Task::Status),
                    "on" => Name::Run(Task::Run(Command::On)),
                    "pause" => Name::Run(Task::Run(Command::Pause)),
                    "off" => Name::Run(Task::Run(Command::Off)),
                    "compact" => Name::Run(Task::Compact),
                    "projects" => Name::Run(Task::Projects),
                    "lazygit" => Name::Open(Tool::Lazygit),
                    "terminal" => Name::Open(Tool::Terminal),
                    "ollama" => Name::Ollama,
                    "stop" => Name::One(Kind::Container),
                    "unload" => Name::One(Kind::Model),
                    "end" => Name::One(Kind::Program),
                    "reclaim" => Name::Run(Task::Reclaim),
                    _ => return Err(format!("comando desconhecido: {name}")),
                };
                if command.replace(parsed).is_some() {
                    return Err("use só um comando por vez".into());
                }
            }
        }
    }
    let command = command.ok_or("falta o comando")?;
    if !matches!(command, Name::Init) && (prepare.mode.is_some() || !prepare.answers.is_empty()) {
        return Err("as opções que respondem às perguntas só valem para o init".into());
    }
    if !matches!(command, Name::Setup) && (prepare.wait || !prepare.overwrite.is_empty()) {
        return Err("--overwrite e --wait só valem para o setup".into());
    }
    if place.is_some() && !matches!(command, Name::One(Kind::Program)) {
        return Err("--in só vale para o end".into());
    }
    if !matches!(command, Name::Automation) && !rules.is_empty() {
        return Err("--idle, --daily e as outras regras só valem para o automation".into());
    }
    if prereleases && !matches!(command, Name::CheckUpdate) {
        return Err("--include-prereleases só vale para o check-update".into());
    }
    let task = match command {
        Name::CheckUpdate if prepare.profile.is_some() || prepare.dry_run || prepare.yes => {
            return Err("--profile, --dry-run e --yes não valem para o check-update".into());
        }
        Name::CheckUpdate => return Ok(Request::CheckUpdate(updates::Options { prereleases, json: prepare.json })),
        Name::Automation if prepare.profile.is_some() => return Err("--profile não vale para o automation".into()),
        Name::Automation => {
            let Prepare { json, dry_run, .. } = prepare;
            return Ok(Request::Automation(automation::Options { changes: rules, json, dry_run }));
        }
        Name::Init => return Ok(Request::Prepare(Prepare { init: true, ..prepare })),
        Name::Setup => return Ok(Request::Prepare(prepare)),
        Name::Run(task) => task,
        Name::Ollama => Task::Ollama(match target.as_deref() {
            None => None,
            Some("start") => Some(Server::Start),
            Some("stop") => Some(Server::Stop),
            Some("manage") => Some(Server::Manage),
            Some("system") => Some(Server::System),
            Some(other) => return Err(format!("ollama aceita start, stop, manage ou system, não {other}")),
        }),
        Name::Open(tool) => Task::Open { tool, project: target.ok_or("falta dizer qual: o nome aparece no projects")? },
        Name::One(kind) => {
            let name = target.ok_or("falta dizer qual: o nome aparece no status")?;
            Task::One { kind, name, place }
        }
    };
    let Prepare { profile, json, dry_run, yes, .. } = prepare;
    if matches!(task, Task::Status | Task::Projects | Task::Ollama(None)) && (dry_run || yes) {
        return Err("--dry-run e --yes não valem para o status, o projects nem o ollama sozinho".into());
    }
    let profile = profile.ok_or("falta --profile <arquivo.json>")?;
    Ok(Request::Run(Options { task, profile, json, dry_run, yes }))
}
