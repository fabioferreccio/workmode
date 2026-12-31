use workmode_core::Command;

pub const USAGE: &str = "\
Uso: workmode <comando> --profile <arquivo.json> [opções]

Comandos:
  status      mostra o estado e o consumo, sem ligar nada
  on          liga o ambiente e sobe os serviços do perfil
  pause       para os contêineres e descarrega os modelos do Ollama
  off         pausa e, no Windows, encerra a distro do perfil

Opções:
  --profile <arquivo>  perfil usado no setup
  --dry-run            só mostra o que seria feito (on, pause e off)
  --yes                não pede confirmação (on, pause e off)
  --json               resposta em JSON; nunca faz perguntas
  --version, --help

Saída: 0 certo | 1 erro | 2 há pendência ou falta confirmação
";

#[derive(Debug, PartialEq, Eq)]
pub enum Request {
    Help,
    Version,
    Run(Options),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Options {
    /// `None` é o `status`.
    pub command: Option<Command>,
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
    let (mut command, mut profile) = (None, None);
    let (mut json, mut dry_run, mut yes) = (false, false, false);
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--json" => json = true,
            "--dry-run" => dry_run = true,
            "--yes" => yes = true,
            "--profile" => {
                let value = rest.next().filter(|v| !v.starts_with("--"));
                profile = Some(value.ok_or("falta o valor de --profile")?.clone());
            }
            option if option.starts_with('-') => return Err(format!("opção desconhecida: {option}")),
            name => {
                let parsed = match name {
                    "status" => None,
                    "on" => Some(Command::On),
                    "pause" => Some(Command::Pause),
                    "off" => Some(Command::Off),
                    _ => return Err(format!("comando desconhecido: {name}")),
                };
                if command.replace(parsed).is_some() {
                    return Err("use só um comando por vez".into());
                }
            }
        }
    }
    let command = command.ok_or("falta o comando")?;
    if command.is_none() && (dry_run || yes) {
        return Err("--dry-run e --yes não valem para o status".into());
    }
    let profile = profile.ok_or("falta --profile <arquivo.json>")?;
    Ok(Request::Run(Options { command, profile, json, dry_run, yes }))
}
