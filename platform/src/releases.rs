//! A única ida do Workmode à internet: a lista pública de versões, pelo `curl` do sistema, e só quando a pessoa pede (decisão 0030).

use crate::system::{Output, System, Trouble};
use std::time::Duration;
use workmode_core::Releases;
use workmode_core::updates::{FEED, Failure, Reply, Version};

/// O prazo é do próprio curl; o segundo, maior, é para o caso de ele travar.
const LIMIT: Duration = Duration::from_secs(20);
const MAX_BYTES: usize = 4 * 1024 * 1024;

pub struct Web<S> {
    pub system: S,
}

/// O `-q` vem primeiro: sem ele, o curl leria o `.curlrc` da pessoa, que pode trazer senha, e a mandaria no pedido. Sem `--location`: a
/// resposta não leva a outro endereço.
const ARGS: [&str; 18] = [
    "-q",
    "--silent",
    "--show-error",
    "--proto",
    "=https",
    "--connect-timeout",
    "8",
    "--max-time",
    "15",
    "--max-filesize",
    "4194304",
    "--user-agent",
    "workmode",
    "--header",
    "Accept: application/vnd.github+json",
    "--write-out",
    "\n%{http_code}",
    "--url",
];

/// No Windows, o que vem com ele, pelo caminho inteiro: um "curl.exe" em outra pasta não é chamado no lugar.
fn tool(name: &str) -> String {
    if cfg!(windows) {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        return format!(r"{root}\System32\{name}.exe");
    }
    name.into()
}

impl<S: System> Web<S> {
    fn get(&self, address: &str) -> Result<Reply, Failure> {
        read(self.system.run(&tool("curl"), &[&ARGS[..], &[address]].concat(), LIMIT))
    }
}

fn read(answer: Result<Output, Trouble>) -> Result<Reply, Failure> {
    let output = answer.map_err(|trouble| match trouble {
        Trouble::NotOpened(_) => Failure::NoTool,
        Trouble::Other(_) => Failure::Timeout,
    })?;
    match output.code {
        0 if output.stdout.len() > MAX_BYTES => return Err(Failure::TooLarge),
        0 => {}
        // Endereço do proxy, endereço do GitHub e conexão
        5..=7 => return Err(Failure::Offline),
        28 => return Err(Failure::Timeout),
        63 => return Err(Failure::TooLarge),
        35 | 51 | 53 | 54 | 58 | 59 | 60 | 66 | 77 => {
            return Err(Failure::Other("não foi possível fazer uma conexão segura".into()));
        }
        code => return Err(Failure::Other(format!("o curl terminou com o código {code}"))),
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let (body, status) = text.rsplit_once('\n').unwrap_or_default();
    let status = status.trim().parse().map_err(|_| Failure::Other("a resposta veio incompleta".into()))?;
    Ok(Reply { status, body: body.into() })
}

impl<S: System> Releases for Web<S> {
    fn releases(&self) -> Result<Reply, Failure> {
        self.get(FEED)
    }

    fn open_page(&self, version: Version) -> Result<(), String> {
        let page = version.page();
        let opened = if cfg!(windows) {
            self.system.launch(&tool("rundll32"), &["url.dll,FileProtocolHandler", &page], None, false)
        } else {
            self.system.launch("xdg-open", &[&page], None, false)
        };
        opened.map_err(|_| format!("Não foi possível abrir o navegador. O endereço é {page}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::Real;

    fn output(code: i32, stdout: &str) -> Result<Output, Trouble> {
        Ok(Output { code, stdout: stdout.into(), stderr: b"curl: (6) segredo".to_vec() })
    }

    #[test]
    fn separa_a_resposta_do_codigo_que_o_curl_escreve_no_fim() {
        assert_eq!(read(output(0, "[\n1]\n200")), Ok(Reply { status: 200, body: "[\n1]".into() }));
        assert_eq!(read(output(0, "\n403")).unwrap().status, 403);
        assert!(read(output(0, "")).is_err());
    }
    #[test]
    fn cada_falha_tem_a_sua_explicacao_sem_repetir_a_saida_do_curl() {
        assert_eq!(read(Err(Trouble::NotOpened("x".into()))), Err(Failure::NoTool));
        assert_eq!(read(Err(Trouble::Other("x".into()))), Err(Failure::Timeout));
        for (code, failure) in
            [(6, Failure::Offline), (7, Failure::Offline), (28, Failure::Timeout), (63, Failure::TooLarge)]
        {
            assert_eq!(read(output(code, "")), Err(failure));
        }
        for code in [22, 35, 60] {
            assert!(!read(output(code, "")).unwrap_err().to_string().contains("segredo"));
        }
        assert_eq!(read(output(0, &"x".repeat(MAX_BYTES + 1))), Err(Failure::TooLarge));
    }
    #[test]
    fn o_pedido_ignora_o_arquivo_da_pessoa_so_usa_https_e_nao_leva_nada_dela() {
        assert_eq!(ARGS[0], "-q");
        assert!(FEED.starts_with("https://api.github.com/") && MAX_BYTES.to_string() == ARGS[10]);
        assert!(!ARGS.iter().any(|arg| ["--location", "-L", "--netrc", "--cookie", "--insecure"].contains(arg)));
    }
    /// Com o curl de verdade do sistema, sem sair do computador: a porta 1 recusa.
    #[test]
    fn o_curl_do_sistema_aceita_o_pedido() {
        let web = Web { system: Real::new() };
        // O Windows sempre traz o curl; um Linux enxuto, não
        if !cfg!(windows) && web.get("https://127.0.0.1:1/") == Err(Failure::NoTool) {
            return;
        }
        assert_eq!(web.get("https://127.0.0.1:1/"), Err(Failure::Offline));
        let other = web.get("http://127.0.0.1:1/").unwrap_err();
        assert!(matches!(other, Failure::Other(_)), "sem https, recusa: {other}");
    }
}
