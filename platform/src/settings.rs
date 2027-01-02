//! O que o Workmode lembra da conta: onde está o perfil, os últimos usados e se liga o ambiente ao iniciar.

use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use workmode_core::automation::routine::Automation;

/// Quantos perfis usados antes continuam na lista.
const RECENT: usize = 5;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub profile: Option<PathBuf>,
    /// Do mais novo para o mais antigo, com o atual.
    pub recent: Vec<PathBuf>,
    /// Liga o ambiente quando o Workmode é aberto pelo sistema, ao entrar na conta.
    pub turn_on: bool,
    /// O Workmode liga e desliga o servidor do Ollama com o ambiente.
    pub ollama: bool,
    /// Ao verificar atualizações, conta também os pré-lançamentos.
    pub prereleases: bool,
    /// Pausar ou desligar sozinho.
    pub automation: Automation,
}

/// Vale o padrão para o que faltar ou não puder ser lido: no pior caso, basta escolher o perfil de novo.
pub fn read(file: &Path) -> Settings {
    let value = value(file);
    Settings {
        profile: value["profile"].as_str().map(PathBuf::from),
        recent: value["recent"].as_array().into_iter().flatten().filter_map(Value::as_str).map(PathBuf::from).collect(),
        turn_on: value["turnOnAtStartup"] == true,
        ollama: value["ollamaManaged"] == true,
        prereleases: value["includePrereleases"] == true,
        // Um valor que não dá para usar desliga tudo: nada age sozinho por engano
        automation: serde_json::from_value::<Automation>(value["automation"].clone())
            .ok()
            .filter(|automation| automation.check().is_ok())
            .unwrap_or_default(),
    }
}

/// `None` no primeiro uso.
pub fn load(file: &Path) -> Option<PathBuf> {
    read(file).profile
}

/// Troca o perfil, e só ele.
pub fn save(file: &Path, profile: &Path) -> Result<(), String> {
    let text = profile.to_str().ok_or("o caminho do perfil tem caracteres que não podem ser gravados")?;
    let old = read(file);
    // O atual entra também: um arquivo de uma versão anterior não tem a lista
    let known = old.profile.into_iter().chain(old.recent).filter_map(|path| path.to_str().map(String::from));
    let mut recent = vec![text.to_string()];
    for path in known {
        if !recent.contains(&path) {
            recent.push(path);
        }
    }
    recent.truncate(RECENT);
    change(file, &[("profile", json!(text)), ("recent", json!(recent))])
}

pub fn save_turn_on(file: &Path, on: bool) -> Result<(), String> {
    change(file, &[("turnOnAtStartup", json!(on))])
}

pub fn save_ollama(file: &Path, managed: bool) -> Result<(), String> {
    change(file, &[("ollamaManaged", json!(managed))])
}

pub fn save_prereleases(file: &Path, included: bool) -> Result<(), String> {
    change(file, &[("includePrereleases", json!(included))])
}

pub fn save_automation(file: &Path, automation: &Automation) -> Result<(), String> {
    automation.check()?;
    change(file, &[("automation", json!(automation))])
}

/// Onde ficam, para a CLI: a pasta que a bandeja usa, pelo identificador dela.
pub fn file() -> Result<PathBuf, String> {
    let folder = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|path| path.is_absolute());
    let base = if cfg!(windows) {
        folder("APPDATA")
    } else {
        folder("XDG_CONFIG_HOME").or_else(|| folder("HOME").map(|home| home.join(".config")))
    };
    Ok(base.ok_or("não foi possível localizar a pasta de preferências desta conta")?.join(TRAY).join("bandeja.json"))
}

/// O "identifier" de `app/tauri.conf.json`.
const TRAY: &str = "dev.workmode.bandeja";

fn value(file: &Path) -> Value {
    fs::read_to_string(file).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

/// Mantém os outros campos. Troca o arquivo de uma vez: a bandeja e as janelas são processos diferentes e podem estar lendo.
fn change(file: &Path, fields: &[(&str, Value)]) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("não foi possível gravar as preferências: {e}");
    let mut value = value(file);
    if !value.is_object() {
        value = json!({});
    }
    for (name, field) in fields {
        value[*name] = field.clone();
    }
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(failed)?;
    }
    let new = file.with_extension(format!("{}.novo", std::process::id()));
    fs::write(&new, value.to_string()).and_then(|()| fs::rename(&new, file)).map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cli_e_a_bandeja_usam_o_mesmo_arquivo() {
        assert!(include_str!("../../app/tauri.conf.json").contains(&format!("\"identifier\": \"{TRAY}\"")));
    }
    #[test]
    fn cada_gravacao_muda_so_o_seu_campo_e_entende_o_arquivo_antigo() {
        let folder = std::env::temp_dir().join(format!("workmode-preferencias-{}", std::process::id()));
        let file = folder.join("nova/bandeja.json");
        assert_eq!(read(&file), Settings::default());
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        // O que a 0.3 gravava, mais um campo de uma versão futura
        fs::write(&file, r#"{"profile":"/0.json","futuro":1}"#).unwrap();
        save_turn_on(&file, true).unwrap();
        save_prereleases(&file, true).unwrap();
        save(&file, Path::new("/1.json")).unwrap();
        let settings = read(&file);
        assert!(
            settings.turn_on && settings.prereleases && settings.recent == [Path::new("/1.json"), Path::new("/0.json")]
        );
        for number in 2..9 {
            save(&file, Path::new(&format!("/{number}.json"))).unwrap();
        }
        save(&file, Path::new("/7.json")).unwrap();
        let settings = read(&file);
        assert_eq!(settings.profile.unwrap(), Path::new("/7.json"));
        assert_eq!(settings.recent, ["/7.json", "/8.json", "/6.json", "/5.json", "/4.json"].map(PathBuf::from));
        assert!(fs::read_to_string(&file).unwrap().contains(r#""futuro":1"#));
        assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1, "não sobra arquivo temporário");
        // Valor que não dá para usar desliga a automação, sem levar o resto junto
        let automation = Automation { off_with_sessions: true, ..Automation::default() };
        save_automation(&file, &automation).unwrap();
        assert_eq!(read(&file).automation, automation);
        change(&file, &[("automation", json!({ "idle": { "on": true, "minutes": 0 } }))]).unwrap();
        assert!(read(&file).automation == Automation::default() && read(&file).turn_on);
        // Ilegível vale como novo
        fs::write(&file, "[1").unwrap();
        save_turn_on(&file, true).unwrap();
        assert_eq!(read(&file), Settings { turn_on: true, ..Settings::default() });
        fs::remove_dir_all(folder).unwrap();
    }
}
