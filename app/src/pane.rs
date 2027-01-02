//! O que as janelas têm em comum: mostrar uma tela, esperar a pessoa e perceber que ela fechou.

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;

/// A janela.
pub trait Page {
    fn show(&self, screen: &Value);
    fn pick_profile(&self) -> Option<PathBuf>;
    fn close(&self);
}

/// O que a pessoa fez na página: `{"kind": "...", ...}`.
pub type Messages = Receiver<Value>;

/// A pessoa fechou a janela.
pub struct Closed;

pub struct Pane<P> {
    page: P,
    messages: Messages,
    /// Vale mesmo com uma etapa em andamento, que só termina o que já começou.
    closed: Arc<AtomicBool>,
}

impl<P: Page> Pane<P> {
    pub fn new(page: P, messages: Messages, closed: Arc<AtomicBool>) -> Self {
        Self { page, messages, closed }
    }

    pub fn show(&self, screen: &Value) {
        self.page.show(screen);
    }

    pub fn busy(&self, text: &str) {
        self.show(&json!({ "kind": "busy", "text": text }));
    }

    pub fn pick_profile(&self) -> Option<PathBuf> {
        self.page.pick_profile()
    }

    pub fn close(&self) {
        self.page.close();
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Relaxed)
    }

    /// Espera uma destas respostas. Outras são de uma tela que já passou.
    pub fn wait(&self, kinds: &[&str]) -> Result<Value, Closed> {
        // Quem já soube que ela fechou pode chamar de novo: não chega mais nenhuma mensagem
        while !self.is_closed() {
            let message = self.messages.recv().map_err(|_| Closed)?;
            let kind = message["kind"].as_str().unwrap_or_default();
            if kind == "close" {
                self.closed.store(true, Ordering::Relaxed);
            } else if kinds.contains(&kind) && !self.is_closed() {
                return Ok(message);
            }
        }
        Err(Closed)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    /// A página carrega todos os arquivos no mesmo espaço de nomes: uma função repetida troca a da outra janela em silêncio, e uma constante
    /// repetida impede o arquivo inteiro de carregar.
    #[test]
    fn nenhum_nome_se_repete_entre_os_arquivos_das_janelas() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("janela");
        let page = std::fs::read_to_string(folder.join("index.html")).unwrap();
        let mut seen = BTreeMap::<String, String>::new();
        let mut files = 0;
        for file in std::fs::read_dir(&folder).unwrap().map(|file| file.unwrap().path()) {
            if file.extension().is_none_or(|name| name != "js") {
                continue;
            }
            files += 1;
            let name = file.file_name().unwrap().to_string_lossy().into_owned();
            assert!(page.contains(&format!("src=\"{name}\"")), "{name} não é carregado");
            for line in std::fs::read_to_string(&file).unwrap().lines() {
                // Só o que começa na margem é global
                let mut words = line.strip_prefix("async ").unwrap_or(line).split([' ', '(', '=', ';']);
                let global = match words.next() {
                    Some("function" | "const" | "let" | "var" | "class") => words.find(|word| !word.is_empty()),
                    // Uma tela por janela
                    Some(first) if first.starts_with("telas.") => Some(first),
                    _ => None,
                };
                if let Some(other) = global.and_then(|global| seen.insert(global.into(), name.clone())) {
                    panic!("{:?} está em {other} e em {name}", global.unwrap());
                }
            }
        }
        assert!(files >= 4 && seen.len() > 20, "{files} arquivos, {} nomes", seen.len());
    }
}
