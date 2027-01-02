//! Compara cada resposta da CLI, letra por letra, com `cli/amostras/`. Quem usa a CLI em scripts depende dela.
//!
//! Mudou de propósito? Grave de novo com `WORKMODE_GRAVAR_AMOSTRAS=1 cargo test -p workmode amostras` e confira a diferença no commit.

use std::fmt::Write;
use std::fs;
use std::path::Path;

pub type Said = (u8, String, String);

/// Cada conversa: o comando e o que ele respondeu.
pub fn check(name: &str, talks: &[(String, Said)]) {
    let mut now = String::new();
    for (args, (code, out, err)) in talks {
        writeln!(now, "$ workmode {args}\n[saída {code}]").unwrap();
        for (title, text) in [("", out), ("[erro]\n", err)] {
            if !text.is_empty() {
                write!(now, "{title}{text}").unwrap();
            }
        }
        now.push('\n');
    }
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("amostras").join(format!("{name}.txt"));
    if std::env::var_os("WORKMODE_GRAVAR_AMOSTRAS").is_some() {
        return fs::write(&file, now).unwrap();
    }
    let saved = fs::read_to_string(&file).unwrap_or_default();
    if let Some((line, (is, was))) = now.lines().zip(saved.lines()).enumerate().find(|(_, (is, was))| is != was) {
        panic!("{name}.txt, linha {}:\n  era: {was}\n  é:   {is}", line + 1);
    }
    assert_eq!(now, saved, "{name}.txt");
}
