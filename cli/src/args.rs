use workmode_core::draft::{self, Answers};
use workmode_core::{Command, Mode};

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

Opções:
  --profile <arquivo>  perfil usado no setup
  --dry-run            só mostra o que seria feito (menos no status)
  --yes                não pede confirmação (menos no status)
  --json               resposta em JSON; nunca faz perguntas
  --version, --help

Opções do init (o que faltar é perguntado ou, com --yes, usa o padrão):
  --mode <primary|secondary>   conta principal ou secundária do Windows
  --empresa --areas --git-nome --git-email --memoria --modelos --gpu --chave-ssh
  --edge --contas-secundarias --compose --servicos --porta-ollama   cada uma com um valor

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
    Run(Task),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Task {
    Status,
    Run(Command),
    /// Liberar memória.
    Reclaim,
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
    let (mut command, mut prepare) = (None, Prepare::default());
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value =
            || rest.next().filter(|v| !v.starts_with("--")).cloned().ok_or(format!("falta o valor de {arg}"));
        match arg.as_str() {
            "--json" => prepare.json = true,
            "--dry-run" => prepare.dry_run = true,
            "--yes" => prepare.yes = true,
            "--wait" => prepare.wait = true,
            "--profile" => prepare.profile = Some(value()?),
            "--overwrite" => prepare.overwrite = value()?.split(',').map(|name| name.trim().into()).collect(),
            "--mode" => {
                prepare.mode = Some(match value()?.as_str() {
                    "primary" => Mode::Primary,
                    "secondary" => Mode::Secondary,
                    other => return Err(format!("--mode é primary ou secondary, não {other}")),
                });
            }
            option if option.starts_with('-') => {
                let key = draft::keys().find(|key| option.strip_prefix("--") == Some(key));
                let key = key.ok_or_else(|| format!("opção desconhecida: {option}"))?;
                prepare.answers.insert(key.into(), value()?);
            }
            name => {
                let parsed = match name {
                    "init" => Name::Init,
                    "setup" => Name::Setup,
                    "status" => Name::Run(Task::Status),
                    "on" => Name::Run(Task::Run(Command::On)),
                    "pause" => Name::Run(Task::Run(Command::Pause)),
                    "off" => Name::Run(Task::Run(Command::Off)),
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
    let task = match command {
        Name::Init => return Ok(Request::Prepare(Prepare { init: true, ..prepare })),
        Name::Setup => return Ok(Request::Prepare(prepare)),
        Name::Run(task) => task,
    };
    let Prepare { profile, json, dry_run, yes, .. } = prepare;
    if task == Task::Status && (dry_run || yes) {
        return Err("--dry-run e --yes não valem para o status".into());
    }
    let profile = profile.ok_or("falta --profile <arquivo.json>")?;
    Ok(Request::Run(Options { task, profile, json, dry_run, yes }))
}
