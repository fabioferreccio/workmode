//! O que as janelas têm em comum: mostrar uma tela, esperar a pessoa e perceber que ela fechou.

use crate::screens::Screen;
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

    pub fn show(&self, screen: &Screen) {
        self.page.show(&json!(screen));
    }

    pub fn busy(&self, text: &str) {
        self.show(&Screen::Busy { text: text.into() });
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
