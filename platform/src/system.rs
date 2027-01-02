//! O contato com o sistema: rodar programa e falar com o Ollama. Sem regra nenhuma, para os testes trocarem por um falso.

use std::fs::{self, File, TryLockError};
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};
use workmode_core::{Ended, Lock};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Output {
    pub code: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Por que um programa não respondeu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// Ele não existe ou não pode ser aberto.
    NotOpened(String),
    Other(String),
}

impl From<Trouble> for String {
    fn from(trouble: Trouble) -> Self {
        let (Trouble::NotOpened(text) | Trouble::Other(text)) = trouble;
        text
    }
}

impl From<String> for Trouble {
    fn from(text: String) -> Self {
        Self::Other(text)
    }
}

pub trait System {
    /// Roda até o fim. Passou do limite, encerra o programa e devolve erro.
    fn run(&self, program: &str, args: &[&str], limit: Duration) -> Result<Output, Trouble>;
    /// Roda com a pessoa vendo e respondendo, sem limite de tempo, e devolve o código. `own_window` abre um terminal só para ele;
    /// sem isso, usa o atual.
    fn show(&self, program: &str, args: &[&str], own_window: bool) -> Result<i32, String>;
    /// Abre um programa que continua sozinho. Só é erro se ele não abrir ou falhar logo no começo. `own_window`, como em [`Self::show`].
    fn launch(&self, program: &str, args: &[&str], folder: Option<&str>, own_window: bool) -> Result<(), String>;
    /// Pede algo ao Ollama desta conta. `None` quando ele está fechado.
    fn ollama(&self, port: u16, method: &str, path: &str, body: &str) -> Result<Option<String>, String>;
    /// Tira da memória as páginas paradas dos aplicativos da conta, sem fechar nenhum, e devolve quantos foram. Só no Windows.
    fn trim_apps(&self) -> Result<usize, String>;
    /// O nome de cada processo que pode ser encerrado: os da conta, sem as partes do Windows. Só no Windows.
    fn apps(&self) -> Result<Vec<String>, String>;
    /// Pede para todos os processos deste nome fecharem e espera um pouco. Só no Windows.
    fn end_app(&self, name: &str) -> Result<Ended, String>;
    /// Há quanto tempo ninguém usa o teclado nem o mouse. Só no Windows.
    fn keyboard_idle(&self) -> Result<Duration, String>;
    /// Compacta um disco virtual e só volta ao terminar. `false` se ele ainda está em uso. Só no Windows.
    fn compact_disk(&self, path: &str) -> Result<bool, String>;
    /// Reserva o ambiente para uma operação, entre todos os programas desta conta.
    fn lock(&self) -> Result<Lock, String>;
    /// Relógio que só anda para a frente.
    fn now(&self) -> Duration;
    fn sleep(&self, time: Duration);
}

pub struct Real {
    start: Instant,
    folder: PathBuf,
}

impl Real {
    pub fn new() -> Self {
        // Por conta, em uma pasta só dela: no Windows, cada conta tem a própria VM do WSL
        let folder = |name: &str| std::env::var_os(name).map(PathBuf::from);
        let base =
            if cfg!(windows) { folder("LOCALAPPDATA") } else { folder("HOME").map(|home| home.join(".local/state")) };
        let base = base.unwrap_or_else(std::env::temp_dir);
        Self { start: Instant::now(), folder: base.join("workmode") }
    }
}

fn in_window(command: &mut Command, own: bool) {
    #[cfg(windows)]
    if own {
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
        std::os::windows::process::CommandExt::creation_flags(command, CREATE_NEW_CONSOLE);
    }
    #[cfg(not(windows))]
    let _ = (command, own);
}

impl System for Real {
    fn run(&self, program: &str, args: &[&str], limit: Duration) -> Result<Output, Trouble> {
        let mut command = Command::new(program);
        #[cfg(windows)]
        {
            // Sem isto, cada programa chamado pela bandeja abriria uma janela preta
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            std::os::windows::process::CommandExt::creation_flags(&mut command, CREATE_NO_WINDOW);
        }
        let mut child = command
            .args(args)
            .env("WSL_UTF8", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| Trouble::NotOpened(format!("não foi possível abrir o {program}: {e}")))?;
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
                return Err(format!("o {program} não respondeu em {} s", limit.as_secs()).into());
            }
            thread::sleep(Duration::from_millis(20));
        };
        // O programa já terminou; a espera curta é para o caso de um filho dele segurar a saída
        let finish = |output: mpsc::Receiver<Vec<u8>>| {
            output.recv_timeout(Duration::from_secs(5)).map_err(|_| format!("a resposta do {program} não terminou"))
        };
        Ok(Output { code: status.code().unwrap_or(-1), stdout: finish(stdout)?, stderr: finish(stderr)? })
    }

    fn launch(&self, program: &str, args: &[&str], folder: Option<&str>, own_window: bool) -> Result<(), String> {
        let mut command = Command::new(program);
        in_window(&mut command, own_window);
        // Um Ctrl+C em quem abriu o Workmode não pode fechá-lo
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        if let Some(folder) = folder {
            command.current_dir(folder);
        }
        let mut child = command.args(args).spawn().map_err(|e| format!("não foi possível abrir o {program}: {e}"))?;
        let (send, ended) = mpsc::channel();
        // Sem ninguém esperando, no Linux ele continuaria na lista de processos depois de terminar
        thread::spawn(move || send.send(child.wait()));
        match ended.recv_timeout(Duration::from_millis(700)) {
            Ok(Ok(status)) if !status.success() => Err(format!("não foi possível abrir o {program}: {status}")),
            _ => Ok(()),
        }
    }

    fn show(&self, program: &str, args: &[&str], own_window: bool) -> Result<i32, String> {
        let mut command = Command::new(program);
        in_window(&mut command, own_window);
        let status = command.args(args).env("WSL_UTF8", "1").status();
        Ok(status.map_err(|e| format!("não foi possível abrir o {program}: {e}"))?.code().unwrap_or(-1))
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

    #[cfg(windows)]
    fn trim_apps(&self) -> Result<usize, String> {
        crate::apps::trim()
    }

    #[cfg(windows)]
    fn apps(&self) -> Result<Vec<String>, String> {
        crate::apps::list()
    }

    #[cfg(windows)]
    fn end_app(&self, name: &str) -> Result<Ended, String> {
        crate::apps::end(name)
    }

    #[cfg(not(windows))]
    fn trim_apps(&self) -> Result<usize, String> {
        Err("só existe no Windows".into())
    }

    #[cfg(not(windows))]
    fn apps(&self) -> Result<Vec<String>, String> {
        Ok(vec![])
    }

    #[cfg(not(windows))]
    fn end_app(&self, _: &str) -> Result<Ended, String> {
        Err("só existe no Windows".into())
    }

    #[cfg(windows)]
    fn keyboard_idle(&self) -> Result<Duration, String> {
        crate::apps::keyboard_idle()
    }

    #[cfg(not(windows))]
    fn keyboard_idle(&self) -> Result<Duration, String> {
        Err("só existe no Windows".into())
    }

    #[cfg(windows)]
    fn compact_disk(&self, path: &str) -> Result<bool, String> {
        crate::disk::compact(path.as_ref())
    }

    #[cfg(not(windows))]
    fn compact_disk(&self, _: &str) -> Result<bool, String> {
        Err("só existe no Windows".into())
    }

    fn lock(&self) -> Result<Lock, String> {
        let failed = |e: std::io::Error| format!("não foi possível reservar o ambiente: {e}; nada foi alterado");
        fs::create_dir_all(&self.folder).map_err(failed)?;
        let path = self.folder.join("operacao.lock");
        let file = File::options().create(true).truncate(false).write(true).open(path).map_err(failed)?;
        match file.try_lock() {
            Ok(()) => Ok(Box::new(file)),
            Err(TryLockError::WouldBlock) => {
                Err("outra operação do Workmode está em andamento; espere ela terminar. Nada foi alterado".into())
            }
            Err(TryLockError::Error(e)) => Err(failed(e)),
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
        assert!(
            matches!(error, Trouble::Other(text) if text.contains("não respondeu"))
                && start.elapsed() < Duration::from_secs(5)
        );
        let missing = Real::new().run("programa-que-nao-existe", &[], Duration::from_secs(1));
        assert!(matches!(missing, Err(Trouble::NotOpened(_))));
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
    #[test]
    fn so_uma_operacao_por_vez_e_quem_morre_solta_a_trava() {
        // Outro teste pode herdar o arquivo por um instante ao abrir um programa: por isso, espera
        let eventually = |ready: &dyn Fn() -> bool| {
            (0..100).any(|_| {
                ready() || {
                    thread::sleep(Duration::from_millis(50));
                    false
                }
            })
        };
        let folder = std::env::temp_dir().join(format!("workmode-trava-{}", std::process::id()));
        let real = || Real { folder: folder.clone(), ..Real::new() };
        let held = real().lock().unwrap();
        assert!(real().lock().unwrap_err().contains("outra operação"));
        drop(held);
        assert!(eventually(&|| real().lock().is_ok()));

        // Outro programa com a trava; o "-o" evita que o "sleep" a herde
        let file = folder.join("operacao.lock");
        let mut other = Command::new("flock").arg("-o").arg(&file).args(["sleep", "10"]).spawn().unwrap();
        assert!(eventually(&|| real().lock().is_err()));
        other.kill().unwrap();
        other.wait().unwrap();
        assert!(eventually(&|| real().lock().is_ok()));
        fs::remove_dir_all(&folder).unwrap();
    }
}
