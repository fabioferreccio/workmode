//! Enxugar os aplicativos do Windows: `EmptyWorkingSet` em cada processo da própria conta. É o único lugar do projeto com `unsafe`,
//! porque só a API do Windows faz isto (decisão 0020). Nada é fechado: as páginas voltam quando o aplicativo as usa.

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
    let name = name.to_lowercase();
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    !name.is_empty() && !KEPT.contains(&name) && !KEPT_FAMILIES.iter().any(|family| name.starts_with(family))
}

#[cfg(windows)]
pub use real::trim;

#[cfg(windows)]
#[allow(unsafe_code)]
mod real {
    use super::may_trim;
    use std::collections::BTreeSet;
    use std::mem::size_of;
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Security::{EqualSid, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
    use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentProcessId, IsProcessCritical, OpenProcess, OpenProcessToken,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
    };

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
        // SAFETY: a função não recebe ponteiro
        let me = unsafe { GetCurrentProcessId() };
        let session = session(me).ok_or("o Windows não informou a sessão atual")?;
        // SAFETY: o identificador do próprio processo vale sempre e não precisa ser fechado
        let owner = owner(unsafe { GetCurrentProcess() }).ok_or("o Windows não informou a conta atual")?;
        let mut apps = BTreeSet::new();
        for (pid, name) in processes()? {
            if pid != me && may_trim(&name) && self::session(pid) == Some(session) && empty(pid, &owner) {
                apps.insert(name.to_lowercase());
            }
        }
        Ok(apps.len())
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

    /// Não conseguir abrir é o esperado para os de outra conta ou com mais permissão: ficam como estão.
    pub(super) fn empty(pid: u32, me: &[u64]) -> bool {
        // SAFETY: a função não recebe ponteiro
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, 0, pid) };
        if process.is_null() {
            return false;
        }
        let process = Handle(process);
        let mut critical = 1;
        // SAFETY: "process" está aberto, e "critical" vive até a chamada voltar
        let known = unsafe { IsProcessCritical(process.0, &mut critical) } != 0;
        known
            && critical == 0
            && owner(process.0).is_some_and(|owner| same(&owner, me))
            // SAFETY: "process" está aberto com a permissão que a função pede
            && unsafe { K32EmptyWorkingSet(process.0) } != 0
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
