//! Os aplicativos da própria conta do Windows: enxugar todos sem fechar nenhum (decisão 0020) e encerrar o que a pessoa escolheu
//! (decisão 0021). Aqui também se sabe há quanto tempo ninguém usa o computador e que horas são. Usa `unsafe` porque só a API do Windows faz isto.

/// Ficam como estão: partes do Windows que rodam na conta da pessoa, o WSL, o Ollama, que pode estar respondendo, e o próprio Workmode.
const KEPT: [&str; 26] = [
    "applicationframehost",
    "audiodg",
    "conhost",
    "csrss",
    "ctfmon",
    "dllhost",
    "dwm",
    "explorer",
    "fontdrvhost",
    "llama-server",
    "lockapp",
    "logonui",
    "lsass",
    "rdpclip",
    "runtimebroker",
    "searchhost",
    "services",
    "shellexperiencehost",
    "shellhost",
    "sihost",
    "smss",
    "startmenuexperiencehost",
    "svchost",
    "taskhostw",
    "textinputhost",
    "winlogon",
];
const KEPT_FAMILIES: [&str; 5] = ["ollama", "vmmem", "wsl", "workmode", "system"];

/// `name` como o Windows o dá: "Code.exe".
#[cfg_attr(not(windows), allow(dead_code))]
fn may_trim(name: &str) -> bool {
    let name = plain(name);
    !name.is_empty() && !KEPT.contains(&name.as_str()) && !KEPT_FAMILIES.iter().any(|family| name.starts_with(family))
}

/// Além dos que ficam de fora ao enxugar: os terminais por onde a pessoa pode estar chamando o Workmode e o navegador embutido, que
/// desenha as janelas dele.
const NOT_ENDED: [&str; 7] = ["bash", "cmd", "msedgewebview2", "openconsole", "powershell", "pwsh", "taskmgr"];

#[cfg_attr(not(windows), allow(dead_code))]
fn may_end(name: &str) -> bool {
    may_trim(name) && !NOT_ENDED.contains(&plain(name).as_str())
}

/// Como os contadores do Windows mostram: sem o ".exe". Em minúsculas, para comparar.
#[cfg_attr(not(windows), allow(dead_code))]
fn plain(name: &str) -> String {
    let name = name.to_lowercase();
    name.strip_suffix(".exe").map_or(name.clone(), String::from)
}

#[cfg(windows)]
pub use real::{clock, end, keyboard_idle, list, trim};

#[cfg(windows)]
#[allow(unsafe_code)]
mod real {
    use super::{may_end, may_trim, plain};
    use std::collections::BTreeSet;
    use std::mem::size_of;
    use std::ptr::null_mut;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{
        CloseHandle, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, SYSTEMTIME, WAIT_TIMEOUT,
    };
    use windows_sys::Win32::Security::{EqualSid, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
    use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetTickCount};
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentProcessId, IsProcessCritical, OpenProcess, OpenProcessToken,
        PROCESS_ACCESS_RIGHTS, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA, PROCESS_SYNCHRONIZE,
        PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE,
    };
    use workmode_core::Ended;
    use workmode_core::automation::routine::Clock;

    /// Para o programa fechar sozinho. Se ele estiver perguntando algo à pessoa, o resultado diz que continua aberto.
    const CLOSE_LIMIT: Duration = Duration::from_secs(10);

    /// Fecha ao sair de cena.
    struct Handle(HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: só é criado com um identificador válido, que é nosso e ainda está aberto
            unsafe { CloseHandle(self.0) };
        }
    }

    /// Devolve em quantos aplicativos mexeu, contando uma vez os que têm vários processos.
    pub fn trim() -> Result<usize, String> {
        let mut apps = BTreeSet::new();
        for (_, name, process) in ours(may_trim, PROCESS_SET_QUOTA)? {
            // SAFETY: "process" está aberto com a permissão que a função pede
            if unsafe { K32EmptyWorkingSet(process.0) } != 0 {
                apps.insert(name.to_lowercase());
            }
        }
        Ok(apps.len())
    }

    /// O nome de cada processo que pode ser encerrado, sem o ".exe".
    pub fn list() -> Result<Vec<String>, String> {
        Ok(ours(may_end, PROCESS_TERMINATE)?.into_iter().map(|(_, name, _)| plain(&name)).collect())
    }

    /// Pede para fechar, como o X da janela. Só o programa sem nenhuma janela à vista é encerrado direto.
    pub fn end(name: &str) -> Result<Ended, String> {
        let wanted = plain(name);
        let found = ours(|other| may_end(other) && plain(other) == wanted, PROCESS_TERMINATE | PROCESS_SYNCHRONIZE)?;
        let pids: Vec<_> = found.iter().map(|(pid, ..)| *pid).collect();
        let windows = windows(&pids);
        for window in &windows {
            // SAFETY: a mensagem não leva ponteiro; janela que já fechou só devolve erro
            unsafe { PostMessageW(*window, WM_CLOSE, 0, 0) };
        }
        if windows.is_empty() {
            for (_, _, process) in &found {
                // SAFETY: "process" está aberto com a permissão que a função pede
                unsafe { TerminateProcess(process.0, 1) };
            }
        }
        let start = Instant::now();
        // SAFETY: "process" está aberto com a permissão de espera
        let open = |process: &Handle, wait| unsafe { WaitForSingleObject(process.0, wait) } == WAIT_TIMEOUT;
        for (_, _, process) in &found {
            open(process, CLOSE_LIMIT.saturating_sub(start.elapsed()).as_millis() as u32);
        }
        Ok(Ended { asked: found.len(), left: found.iter().filter(|(_, _, process)| open(process, 0)).count() })
    }

    /// Há quanto tempo ninguém usa o teclado nem o mouse, nesta sessão.
    pub fn keyboard_idle() -> Result<Duration, String> {
        let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        // SAFETY: "last" tem o tamanho informado em cbSize
        if unsafe { GetLastInputInfo(&mut last) } == 0 {
            return Err("o Windows não informou o último uso do teclado".into());
        }
        // SAFETY: a função não recebe ponteiro. Os dois contadores têm 32 bits e recomeçam juntos a cada 49 dias
        let passed = unsafe { GetTickCount() }.wrapping_sub(last.dwTime);
        Ok(Duration::from_millis(passed.into()))
    }

    pub fn clock() -> Clock {
        let mut now = SYSTEMTIME::default();
        // SAFETY: "now" vive até a chamada voltar
        unsafe { GetLocalTime(&mut now) };
        let day = u32::from(now.wYear) * 10_000 + u32::from(now.wMonth) * 100 + u32::from(now.wDay);
        // No Windows, domingo é 0
        let weekday = if now.wDayOfWeek == 0 { 7 } else { now.wDayOfWeek as u8 };
        Clock { day, weekday, minute: now.wHour * 60 + now.wMinute }
    }

    /// Janelas à vista destes processos.
    fn windows(pids: &[u32]) -> Vec<HWND> {
        struct Search<'a> {
            pids: &'a [u32],
            found: Vec<HWND>,
        }
        unsafe extern "system" fn visit(window: HWND, search: LPARAM) -> i32 {
            // SAFETY: "search" é o endereço passado a EnumWindows logo abaixo, e ninguém mais o usa durante a chamada
            let search = unsafe { &mut *(search as *mut Search) };
            let mut pid = 0;
            // SAFETY: "window" veio do Windows, e "pid" vive até a chamada voltar
            let visible = unsafe {
                GetWindowThreadProcessId(window, &mut pid);
                IsWindowVisible(window) != 0
            };
            if visible && search.pids.contains(&pid) {
                search.found.push(window);
            }
            1
        }
        let mut search = Search { pids, found: vec![] };
        // SAFETY: "search" vive até a chamada voltar, e EnumWindows só usa o endereço dentro dela
        unsafe { EnumWindows(Some(visit), &raw mut search as LPARAM) };
        search.found
    }

    /// Os processos da própria conta e sessão que passam em `wanted`, já abertos com a permissão pedida. Ficam de fora os críticos e os
    /// que não abrem, que são de outra conta ou têm mais permissão.
    fn ours(
        wanted: impl Fn(&str) -> bool,
        rights: PROCESS_ACCESS_RIGHTS,
    ) -> Result<Vec<(u32, String, Handle)>, String> {
        // SAFETY: a função não recebe ponteiro
        let me = unsafe { GetCurrentProcessId() };
        let session = session(me).ok_or("o Windows não informou a sessão atual")?;
        // SAFETY: o identificador do próprio processo vale sempre e não precisa ser fechado
        let owner = owner(unsafe { GetCurrentProcess() }).ok_or("o Windows não informou a conta atual")?;
        let mut all = vec![];
        for (pid, name) in processes()? {
            if pid == me || !wanted(&name) || self::session(pid) != Some(session) {
                continue;
            }
            // O número pode ter passado para outro programa desde a lista: o nome é conferido de novo no processo já aberto
            if let Some(process) = open(pid, &owner, rights).filter(|process| is_named(process, &name)) {
                all.push((pid, name, process));
            }
        }
        Ok(all)
    }

    fn is_named(process: &Handle, name: &str) -> bool {
        let mut path = vec![0_u16; 32768];
        let mut size = path.len() as u32;
        // SAFETY: "path" tem "size" posições, e o Windows não escreve além disso
        let read = unsafe { QueryFullProcessImageNameW(process.0, 0, path.as_mut_ptr(), &mut size) };
        let path = String::from_utf16_lossy(&path[..size as usize]);
        read != 0 && path.rsplit('\\').next().is_some_and(|file| file.eq_ignore_ascii_case(name))
    }

    fn processes() -> Result<Vec<(u32, String)>, String> {
        let failed = || format!("o Windows não listou os processos: {}", std::io::Error::last_os_error());
        // SAFETY: a função não recebe ponteiro
        let list = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if list == INVALID_HANDLE_VALUE {
            return Err(failed());
        }
        let list = Handle(list);
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut all = vec![];
        // SAFETY: a lista está aberta, e "entry" tem o tamanho informado em dwSize
        let mut more = unsafe { Process32FirstW(list.0, &mut entry) };
        if more == 0 {
            return Err(failed());
        }
        while more != 0 {
            let end = entry.szExeFile.iter().position(|unit| *unit == 0).unwrap_or(entry.szExeFile.len());
            all.push((entry.th32ProcessID, String::from_utf16_lossy(&entry.szExeFile[..end])));
            // SAFETY: igual à chamada acima
            more = unsafe { Process32NextW(list.0, &mut entry) };
        }
        Ok(all)
    }

    fn session(pid: u32) -> Option<u32> {
        let mut session = 0;
        // SAFETY: "session" vive até a chamada voltar
        (unsafe { ProcessIdToSessionId(pid, &mut session) } != 0).then_some(session)
    }

    /// A conta dona do processo, como o Windows a devolve: um `TOKEN_USER` seguido do que ele aponta.
    fn owner(process: HANDLE) -> Option<Vec<u64>> {
        let mut token = null_mut();
        // SAFETY: "process" está aberto, e "token" vive até a chamada voltar
        if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
            return None;
        }
        let token = Handle(token);
        // Uma conta tem no máximo 68 bytes; u64 dá o alinhamento de que o TOKEN_USER precisa
        let (mut buffer, mut used) = (vec![0_u64; 32], 0);
        let size = size_of::<u64>() * buffer.len();
        // SAFETY: "buffer" tem "size" bytes, e o Windows não escreve além disso
        let read =
            unsafe { GetTokenInformation(token.0, TokenUser, buffer.as_mut_ptr().cast(), size as u32, &mut used) };
        (read != 0).then_some(buffer)
    }

    fn same(a: &[u64], b: &[u64]) -> bool {
        // SAFETY: os dois vieram de "owner": têm um TOKEN_USER no começo, e o que ele aponta está no mesmo bloco, que continua vivo
        unsafe {
            let sid = |buffer: &[u64]| (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid;
            EqualSid(sid(a), sid(b)) != 0
        }
    }

    fn open(pid: u32, me: &[u64], rights: PROCESS_ACCESS_RIGHTS) -> Option<Handle> {
        // SAFETY: a função não recebe ponteiro
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | rights, 0, pid) };
        if process.is_null() {
            return None;
        }
        let process = Handle(process);
        let mut critical = 1;
        // SAFETY: "process" está aberto, e "critical" vive até a chamada voltar
        let known = unsafe { IsProcessCritical(process.0, &mut critical) } != 0;
        let safe = known && critical == 0 && owner(process.0).is_some_and(|owner| same(&owner, me));
        safe.then_some(process)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partes_do_windows_wsl_ollama_e_workmode_ficam_como_estao() {
        for name in ["msedge.exe", "Code.exe", "WindowsTerminal.exe", "claude.exe", "sem-extensao"] {
            assert!(may_trim(name), "{name}");
        }
        let kept = ["Explorer.EXE", "dwm.exe", "svchost.exe", "lsass.exe", "csrss.exe", "vmmemWSL", "wslhost.exe"];
        let ours = ["ollama.exe", "ollama app.exe", "workmode-bandeja.exe", "workmode.exe", "System", ""];
        for name in kept.iter().chain(&ours) {
            assert!(!may_trim(name), "{name}");
        }
    }

    #[test]
    fn encerrar_tambem_poupa_os_terminais_e_o_que_desenha_as_janelas_do_workmode() {
        for name in ["msedge.exe", "Code.exe", "node.exe", "claude.exe"] {
            assert!(may_end(name), "{name}");
        }
        for name in [
            "explorer.exe",
            "PowerShell.exe",
            "cmd.exe",
            "OpenConsole.exe",
            "msedgewebview2.exe",
            "workmode.exe",
            "svchost.exe",
        ] {
            assert!(!may_end(name), "{name}");
        }
    }

    /// No Windows de verdade, com uma cópia de um programa dele sob um nome só nosso.
    #[cfg(windows)]
    #[test]
    fn encerra_so_o_programa_pedido() {
        use std::process::{Command, Stdio};
        let folder = std::env::temp_dir().join(format!("workmode-encerrar-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let ping = std::path::Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32/ping.exe");
        let run = |name: &str| {
            let program = folder.join(name);
            std::fs::copy(&ping, &program).unwrap();
            Command::new(program).args(["-n", "120", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap()
        };
        let (mut wanted, mut other) = (run("wm-prova-a.exe"), run("wm-prova-b.exe"));
        let listed = list().unwrap();
        let ended = end("WM-prova-A");
        let (closed, alive) = (wanted.try_wait().unwrap().is_some(), other.try_wait().unwrap().is_none());
        for child in [&mut wanted, &mut other] {
            child.kill().ok();
            child.wait().unwrap();
        }
        std::fs::remove_dir_all(&folder).ok();
        assert!(listed.contains(&"wm-prova-a".to_string()) && listed.contains(&"wm-prova-b".to_string()));
        assert_eq!(ended, Ok(workmode_core::Ended { asked: 1, left: 0 }));
        assert!(closed && alive, "{closed} {alive}");
        assert_eq!(end("explorer"), Ok(workmode_core::Ended::default()));
    }

    /// No Windows de verdade: a memória do outro programa cai, e ele continua rodando.
    #[cfg(windows)]
    #[test]
    fn enxuga_outro_programa_da_conta_sem_fechar() {
        use std::process::{Command, Stdio};
        let shell = |script: &str| {
            let mut command = Command::new("powershell.exe");
            command.args(["-NoProfile", "-Command", script]).stdin(Stdio::null()).stdout(Stdio::piped());
            command
        };
        let mut other = shell(
            "$x = [byte[]]::new(80MB); for ($i = 0; $i -lt $x.Length; $i += 4096) { $x[$i] = 1 }; Start-Sleep 120",
        )
        .spawn();
        let other = other.as_mut().unwrap();
        let memory = || -> u64 {
            let output = shell(&format!("(Get-Process -Id {}).WorkingSet64", other.id())).output().unwrap();
            String::from_utf8(output.stdout).unwrap().trim().parse().unwrap()
        };
        std::thread::sleep(std::time::Duration::from_secs(5));
        let before = memory();
        assert!(trim().unwrap() >= 1);
        let after = memory();
        let alive = other.try_wait().unwrap().is_none();
        other.kill().unwrap();
        other.wait().unwrap();
        assert!(alive && after < before / 2, "{before} -> {after}, vivo: {alive}");
    }
}
