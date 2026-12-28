//! O contato com o sistema: rodar programa e falar com o Ollama. Sem regra nenhuma, para os testes trocarem por um falso.

use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Output {
    pub code: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

pub trait System {
    /// Roda até o fim. Passou do limite, encerra o programa e devolve erro.
    fn run(&self, program: &str, args: &[&str], limit: Duration) -> Result<Output, String>;
    /// Pede algo ao Ollama desta conta. `None` quando ele está fechado.
    fn ollama(&self, port: u16, method: &str, path: &str, body: &str) -> Result<Option<String>, String>;
    /// Relógio que só anda para a frente.
    fn now(&self) -> Duration;
    fn sleep(&self, time: Duration);
}

pub struct Real {
    start: Instant,
}

impl Real {
    pub fn new() -> Self {
        Self { start: Instant::now() }
    }
}

impl System for Real {
    fn run(&self, program: &str, args: &[&str], limit: Duration) -> Result<Output, String> {
        let mut child = Command::new(program)
            .args(args)
            .env("WSL_UTF8", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("não foi possível abrir o {program}: {e}"))?;
        let stdout = read_all(child.stdout.take());
        let stderr = read_all(child.stderr.take());
        let start = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                break status;
            }
            if start.elapsed() >= limit {
                child.kill().ok();
                child.wait().ok();
                return Err(format!("o {program} não respondeu em {} s", limit.as_secs()));
            }
            thread::sleep(Duration::from_millis(20));
        };
        // O programa já terminou; a espera curta é para o caso de um filho dele segurar a saída
        let finish = |output: mpsc::Receiver<Vec<u8>>| {
            output.recv_timeout(Duration::from_secs(5)).map_err(|_| format!("a resposta do {program} não terminou"))
        };
        Ok(Output { code: status.code().unwrap_or(-1), stdout: finish(stdout)?, stderr: finish(stderr)? })
    }

    fn ollama(&self, port: u16, method: &str, path: &str, body: &str) -> Result<Option<String>, String> {
        let failed = |e: std::io::Error| format!("o Ollama não respondeu: {e}");
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let mut stream = match TcpStream::connect_timeout(&address, Duration::from_secs(5)) {
            Ok(stream) => stream,
            Err(e) if e.kind() == ErrorKind::ConnectionRefused => return Ok(None),
            Err(e) => return Err(failed(e)),
        };
        stream.set_read_timeout(Some(Duration::from_secs(10))).map_err(failed)?;
        // HTTP/1.0: a resposta vem inteira e a conexão fecha no fim
        write!(
            stream,
            "{method} {path} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .map_err(failed)?;
        let mut response = Vec::new();
        stream.read_to_end(&mut response).map_err(failed)?;
        let response = String::from_utf8_lossy(&response);
        let (head, content) = response.split_once("\r\n\r\n").ok_or("resposta inesperada do Ollama")?;
        match head.split_whitespace().nth(1) {
            Some("200") => Ok(Some(content.to_string())),
            code => Err(format!("o Ollama recusou o pedido (código {})", code.unwrap_or("ausente"))),
        }
    }

    fn now(&self) -> Duration {
        self.start.elapsed()
    }

    fn sleep(&self, time: Duration) {
        thread::sleep(time);
    }
}

fn read_all(source: Option<impl Read + Send + 'static>) -> mpsc::Receiver<Vec<u8>> {
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        let mut content = Vec::new();
        if let Some(mut source) = source {
            source.read_to_end(&mut content).ok();
        }
        send.send(content).ok();
    });
    receive
}

/// Usam o `sh`, porque os testes rodam no Linux. O `wsl.exe` de verdade só é exercitado na VM.
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn server(response: &'static str) -> (u16, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let (mut request, mut chunk) = (String::new(), [0; 1024]);
            while !request.ends_with('}') {
                let size = stream.read(&mut chunk).unwrap();
                request.push_str(&String::from_utf8_lossy(&chunk[..size]));
            }
            stream.write_all(response.as_bytes()).unwrap();
            request
        });
        (port, handle)
    }

    #[test]
    fn devolve_codigo_e_as_duas_saidas_mesmo_grandes() {
        let script = "head -c 300000 /dev/zero; echo erro >&2; exit 3";
        let output = Real::new().run("sh", &["-c", script], Duration::from_secs(10)).unwrap();
        assert_eq!((output.code, output.stdout.len(), output.stderr), (3, 300_000, b"erro\n".to_vec()));
    }
    #[test]
    fn programa_que_trava_ou_nao_existe_e_erro() {
        let start = Instant::now();
        let error = Real::new().run("sleep", &["30"], Duration::from_millis(100)).unwrap_err();
        assert!(error.contains("não respondeu") && start.elapsed() < Duration::from_secs(5));
        assert!(Real::new().run("programa-que-nao-existe", &[], Duration::from_secs(1)).is_err());
    }
    #[test]
    fn ollama_responde_recusa_ou_esta_fechado() {
        let (port, request) = server("HTTP/1.0 200 OK\r\nContent-Type: application/json\r\n\r\n{\"models\":[]}");
        assert_eq!(
            Real::new().ollama(port, "POST", "/api/x", "{\"a\":1}").unwrap().as_deref(),
            Some("{\"models\":[]}")
        );
        let request = request.join().unwrap();
        assert!(request.starts_with("POST /api/x HTTP/1.0\r\n") && request.contains("Content-Length: 7\r\n"));

        let (port, request) = server("HTTP/1.0 500 Internal Server Error\r\n\r\n");
        assert!(Real::new().ollama(port, "POST", "/", "{}").unwrap_err().contains("500"));
        request.join().unwrap();

        // Porta fixa: uma recém-liberada pode seguir aberta, herdada por um programa que outro teste está abrindo
        assert_eq!(Real::new().ollama(1, "GET", "/", "").unwrap(), None);
    }
}
