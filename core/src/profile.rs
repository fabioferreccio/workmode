//! Leitura e validação do perfil. As regras vêm de `schema/profile.schema.json`, o mesmo arquivo usado por
//! `components/linux/lib/profile.py` e `components/windows/lib/profile.ps1`.

use crate::Container;
use regex::Regex;
use serde::Deserialize;
use serde_json::Value;

const SCHEMA: &str = include_str!("../../schema/profile.schema.json");

/// Só os campos que o núcleo usa; o esquema confere os demais.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Profile {
    pub mode: Mode,
    /// Conta do Windows dona do perfil. O Linux nativo ignora.
    #[serde(rename = "windowsUser")]
    pub windows_user: String,
    /// Só o Windows usa, e lá é obrigatória: veja [`Profile::require_wsl`].
    pub wsl: Option<Wsl>,
    pub ollama: Ollama,
    #[serde(default)]
    pub lifecycle: Lifecycle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Primary,
    /// Nunca altera a máquina.
    Secondary,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Wsl {
    pub distro: String,
    /// Limite da VM, como "12GB".
    pub memory: String,
}

impl Wsl {
    pub fn memory_mb(&self) -> Option<u64> {
        Some(self.memory.strip_suffix("GB")?.parse::<u64>().ok()? * 1024)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Ollama {
    pub port: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Lifecycle {
    pub compose_files: Vec<String>,
    /// Serviços do systemd da própria conta. Só o Linux nativo usa (decisão 0016).
    pub user_services: Vec<String>,
    pub stop_timeout_seconds: u32,
}

impl Default for Lifecycle {
    fn default() -> Self {
        Self { compose_files: vec![], user_services: vec![], stop_timeout_seconds: 30 }
    }
}

impl Profile {
    /// Devolve todos os problemas encontrados, um por item.
    pub fn parse(text: &str) -> Result<Self, Vec<String>> {
        let unreadable = |e: serde_json::Error| vec![format!("perfil ilegível: {e}")];
        let value: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(unreadable)?;
        let schema: Value = serde_json::from_str(SCHEMA).map_err(unreadable)?;
        let mut errors = Vec::new();
        validate(&value, &schema, "perfil", &mut errors);
        if errors.is_empty() && value["mode"] == "secondary" && value["ollama"]["port"] == 11434 {
            errors.push("perfil.ollama.port: a conta secundária não pode usar a 11434, que é da principal".into());
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        serde_json::from_value(value).map_err(unreadable)
    }

    /// O formato aceita um perfil sem `wsl`, para o Linux nativo. No Windows ela é obrigatória (decisão 0015).
    pub fn require_wsl(self) -> Result<Self, String> {
        if self.wsl.is_some() { Ok(self) } else { Err("perfil.wsl: campo obrigatório no Windows".into()) }
    }

    /// O contêiner é de um serviço do perfil: o `on` o sobe.
    pub fn owns(&self, container: &Container) -> bool {
        container.compose_file.as_ref().is_some_and(|file| self.lifecycle.compose_files.contains(file))
    }

    /// Nome da distro do perfil. Vazio só sem `wsl`, o que [`Profile::require_wsl`] impede no Windows.
    pub fn distro(&self) -> &str {
        self.wsl.as_ref().map_or("", |wsl| &wsl.distro)
    }

    #[cfg(test)]
    pub(crate) fn example() -> Self {
        Self::parse(include_str!("../../config/primary.example.json")).unwrap()
    }
}

/// Subconjunto de JSON Schema usado no perfil. Palavra desconhecida no esquema é erro, para não ignorar regra nova.
fn validate(value: &Value, schema: &Value, path: &str, errors: &mut Vec<String>) {
    const KNOWN: [&str; 14] = [
        "$schema",
        "title",
        "description",
        "type",
        "enum",
        "pattern",
        "minimum",
        "maximum",
        "required",
        "properties",
        "additionalProperties",
        "propertyNames",
        "items",
        "minItems",
    ];
    for key in schema.as_object().into_iter().flat_map(|s| s.keys()) {
        if !KNOWN.contains(&key.as_str()) {
            errors.push(format!("{path}: o esquema usa \"{key}\", que o validador não conhece"));
        }
    }
    if let Some(kind) = schema["type"].as_str() {
        let valid = match kind {
            "object" => value.is_object(),
            "array" => value.is_array(),
            "string" => value.is_string(),
            "boolean" => value.is_boolean(),
            "integer" => value.is_i64() || value.is_u64(),
            _ => false,
        };
        if !valid {
            errors.push(format!("{path}: esperado {kind}"));
            return;
        }
    }
    if let Some(options) = schema["enum"].as_array()
        && !options.contains(value)
    {
        let list: Vec<_> = options.iter().map(|o| o.as_str().map_or_else(|| o.to_string(), str::to_string)).collect();
        errors.push(format!("{path}: use um destes valores: {}", list.join(", ")));
    }
    if let (Some(pattern), Some(text)) = (schema["pattern"].as_str(), value.as_str())
        && !matches(pattern, text)
    {
        errors.push(format!("{path}: formato inválido"));
    }
    if let Some(number) = value.as_i64() {
        let below = schema["minimum"].as_i64().is_some_and(|min| number < min);
        let above = schema["maximum"].as_i64().is_some_and(|max| number > max);
        if below || above {
            errors.push(format!("{path}: fora do intervalo permitido"));
        }
    } else if value.is_u64() {
        errors.push(format!("{path}: fora do intervalo permitido"));
    }
    if let Some(object) = value.as_object() {
        for key in schema["required"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            if !object.contains_key(key) {
                errors.push(format!("{path}.{key}: campo obrigatório ausente"));
            }
        }
        for (key, item) in object {
            let path = format!("{path}.{key}");
            if let Some(names) = schema["propertyNames"]["pattern"].as_str()
                && !matches(names, key)
            {
                errors.push(format!("{path}: nome não permitido"));
            }
            match (schema["properties"].get(key), &schema["additionalProperties"]) {
                (Some(rule), _) => validate(item, rule, &path, errors),
                (None, Value::Bool(false)) => errors.push(format!("{path}: campo desconhecido")),
                (None, rule @ Value::Object(_)) => validate(item, rule, &path, errors),
                _ => {}
            }
        }
    }
    if let Some(list) = value.as_array() {
        if schema["minItems"].as_u64().is_some_and(|min| (list.len() as u64) < min) {
            errors.push(format!("{path}: lista vazia"));
        }
        for (i, item) in list.iter().enumerate() {
            validate(item, &schema["items"], &format!("{path}[{i}]"), errors);
        }
    }
}

fn matches(pattern: &str, text: &str) -> bool {
    Regex::new(pattern).is_ok_and(|r| r.is_match(text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn base() -> Value {
        serde_json::from_str(include_str!("../../config/primary.example.json")).unwrap()
    }
    fn errors(value: &Value) -> Vec<String> {
        Profile::parse(&value.to_string()).err().unwrap_or_default()
    }

    #[test]
    fn os_exemplos_sao_validos_com_ou_sem_bom() {
        for text in
            [include_str!("../../config/primary.example.json"), include_str!("../../config/secondary.example.json")]
        {
            Profile::parse(text).unwrap();
            Profile::parse(&format!("\u{feff}{text}")).unwrap();
        }
    }
    #[test]
    fn perfil_antigo_sem_lifecycle_usa_os_padroes() {
        let mut value = base();
        value.as_object_mut().unwrap().remove("lifecycle");
        let profile = Profile::parse(&value.to_string()).unwrap();
        assert_eq!(profile.lifecycle, Lifecycle::default());
        assert_eq!(profile.lifecycle.stop_timeout_seconds, 30);
    }
    #[test]
    fn perfil_sem_wsl_e_valido_mas_o_windows_o_recusa() {
        let with = Profile::parse(&base().to_string()).unwrap();
        assert_eq!((with.distro(), with.clone().require_wsl()), ("Ubuntu", Ok(with.clone())));
        let mut value = base();
        value.as_object_mut().unwrap().remove("wsl");
        let without = Profile::parse(&value.to_string()).unwrap();
        assert!(without.require_wsl().unwrap_err().contains("perfil.wsl"));
        value["wsl"] = json!({});
        assert!(!errors(&value).is_empty(), "se a seção existe, ela é conferida");
    }
    #[test]
    fn casos_iguais_aos_dos_outros_validadores() {
        let cases: Vec<Value> = serde_json::from_str(include_str!("../../tests/perfil-casos.json")).unwrap();
        assert!(cases.len() > 100);
        // "git.name": onde está e o nome do campo
        let place = |path: &str| {
            let (parent, key) = path.rsplit_once('.').unwrap_or(("", path));
            let parent = if parent.is_empty() { String::new() } else { format!("/{}", parent.replace('.', "/")) };
            (parent, key.to_string())
        };
        for case in cases {
            let mut value = base();
            for path in case["remove"].as_array().into_iter().flatten() {
                let (parent, key) = place(path.as_str().unwrap());
                value.pointer_mut(&parent).unwrap().as_object_mut().unwrap().remove(&key).unwrap();
            }
            for (path, new) in case["set"].as_object().into_iter().flatten() {
                let (parent, key) = place(path);
                value.pointer_mut(&parent).unwrap()[key] = new.clone();
            }
            let errors = errors(&value);
            assert_eq!(errors.is_empty(), case["valid"] == true, "{}: {errors:?}", case["name"]);
        }
    }
    #[test]
    fn recusa_o_que_os_outros_validadores_recusam() {
        let cases = [
            ("/ollama/port", json!("1"), "esperado integer"),
            ("/ollama/port", json!(80), "fora do intervalo"),
            ("/ollama/port", json!(u64::MAX), "fora do intervalo"),
            ("/wsl/distro", json!("a;b"), "formato inválido"),
            ("/wsl/memory", json!("8GB\n"), "formato inválido"),
            ("/workspace/areas", json!([]), "lista vazia"),
            ("/ollama/env", json!({"PATH": "x"}), "nome não permitido"),
            ("/mode", json!("outro"), "use um destes valores"),
            ("/mode", json!("secondary"), "11434"),
        ];
        for (path, bad, expected) in cases {
            let mut value = base();
            *value.pointer_mut(path).unwrap() = bad;
            let errors = errors(&value).join("\n");
            assert!(errors.contains(expected), "{path}: {errors}");
        }
        let mut value = base();
        value["senha"] = json!("x");
        value.as_object_mut().unwrap().remove("git");
        assert_eq!(errors(&value).len(), 2);
        assert!(Profile::parse("{").is_err());
    }
    #[test]
    fn regra_desconhecida_no_esquema_nao_passa_em_silencio() {
        let mut errors = vec![];
        validate(&json!(1), &json!({"type": "integer", "multipleOf": 2}), "x", &mut errors);
        assert!(errors[0].contains("multipleOf"));
    }
}
