//! O ambiente no Windows: distro no WSL, Docker dentro dela e Ollama fora.

use crate::common::{self, COMPOSE_LIMIT, DOCKER_LIMIT, DOCKER_VERSION, DROP_CACHES, QUERY_LIMIT, SYNC_LIMIT, reason};
use crate::system::{Output, System};
use std::time::Duration;
use workmode_core::environment::inventory::{self, Processes};
use workmode_core::memory::ranking::{self, Item, Resident};
use workmode_core::memory::reclaim::{Answer, Step};
use workmode_core::{
    Action, Container, Disk, Distro, Ended, Glance, Gpu, Loaded, Lock, Place, Profile, Program, Ranking, Server,
    Snapshot, Usage, Way,
};
use workmode_core::{
    Activity, Environment, Launcher, MemoryProbe, MemoryReclaimer, Programs, Projects, Repositories, VirtualDisk,
};
use workmode_core::{Folder, Tool};

/// Para a distro ficar pronta.
const BOOT_LIMIT: Duration = Duration::from_secs(60);
const TERMINATE_LIMIT: Duration = Duration::from_secs(60);
/// O padrão documentado para a VM ociosa parar é 60 s.
const VM_STOP_LIMIT: Duration = Duration::from_secs(120);

/// Depois de a distro parar, a VM pode segurar o disco até ela mesma parar.
const DISK_LIMIT: Duration = Duration::from_secs(120);

/// A VM devolve a memória aos poucos.
const SETTLE_LIMIT: Duration = Duration::from_secs(20);
const SETTLE_STEP: Duration = Duration::from_secs(2);
/// Variação, em MB, que já conta como parada.
const SETTLED_MB: u64 = 64;

/// Memória disponível e memória da VM, em MB. São as mesmas medidas da Fase 0 (`tests/fase-0/provas.ps1`).
const MEASURE: &str = "$ErrorActionPreference = 'Stop'; \
    $system = Get-CimInstance Win32_OperatingSystem; \
    $vm = @(Get-Process vmmemWSL -ErrorAction SilentlyContinue); \
    $sum = { param($name) ($vm | Measure-Object $name -Sum).Sum / 1MB }; \
    '{0} {1} {2} {3}' -f [int]($system.FreePhysicalMemory / 1KB), [int](& $sum WorkingSet64), [int](& $sum PrivateMemorySize64), \
    [int]($system.TotalVisibleMemorySize / 1KB)";

/// Memória privada, em bytes, e nome de cada processo: a mesma medida do Gerenciador de Tarefas. Somar a memória inteira contaria várias
/// vezes o que os processos de um navegador compartilham; ela só entra se o contador do Windows não responder.
const APPS: &str = "$ErrorActionPreference = 'Stop'; \
    try { Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property Name, WorkingSetPrivate | \
    ForEach-Object { '{0} {1}' -f $_.WorkingSetPrivate, $_.Name } } \
    catch { Get-Process | ForEach-Object { '{0} {1}' -f $_.WorkingSet64, $_.Name } }";

/// Processador que a VM já usou, em unidades de 100 ns. Sem a VM, zero.
const PROCESSOR: &str = "$ErrorActionPreference = 'Stop'; \
    $vm = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter \"Name LIKE 'vmmem%'\" -Property PercentProcessorTime; \
    [uint64]($vm | Measure-Object PercentProcessorTime -Sum).Sum";

/// Onde está o disco da distro, pelo registro do WSL: caminho, tamanho em bytes, espaço livre em bytes e se é esparso. O `{}` é a distro.
const DISK: &str = "$ErrorActionPreference = 'Stop'; [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false); \
    $entry = Get-ChildItem HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Lxss | Get-ItemProperty | \
    Where-Object DistributionName -eq '{}'; if (-not $entry) { throw 'a distro não está no registro do WSL' }; \
    $name = if ($entry.VhdFileName) { $entry.VhdFileName } else { 'ext4.vhdx' }; \
    $file = Get-Item -LiteralPath (Join-Path $entry.BasePath.Replace('\\\\?\\', '') $name); \
    $file.FullName; $file.Length; [IO.DriveInfo]::new($file.FullName.Substring(0, 1)).AvailableFreeSpace; \
    [bool]($file.Attributes -band [IO.FileAttributes]::SparseFile); $env:USERPROFILE";

/// Onde o Ollama fica nesta conta e como ele inicia sozinho: pelo atalho que o instalador dele cria ou pelo registro. O que o Gerenciador
/// de Tarefas desativou também conta como desativado. Ao tirar do início, o atalho é guardado, e não apagado.
const OLLAMA: &str = r"$ErrorActionPreference = 'Stop'
$folder = Join-Path $env:LOCALAPPDATA 'Programs\Ollama'
$program = Join-Path $folder 'ollama app.exe'
$link = Join-Path ([Environment]::GetFolderPath('Startup')) 'Ollama.lnk'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$off = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved'
$keep = Join-Path $env:LOCALAPPDATA 'workmode\ollama'
$saved = Join-Path $keep 'Ollama.lnk'
$values = Join-Path $keep 'run.json'
function Get-Allowed($Key, $Name) {
    $value = (Get-ItemProperty (Join-Path $off $Key) -ErrorAction SilentlyContinue).$Name
    -not ($value -and ($value[0] -band 1))
}
$names = @()
if (Test-Path $run) {
    $names = @((Get-Item $run).Property | Where-Object { (Get-ItemPropertyValue $run $_) -like '*\Ollama\ollama*' })
}
";
const OLLAMA_LOOK: &str = r"$login = (Test-Path $link) -and (Get-Allowed 'StartupFolder' 'Ollama.lnk')
foreach ($name in $names) { $login = $login -or (Get-Allowed 'Run' $name) }
'{0} {1}' -f (Test-Path $program), $login";
/// O mesmo atalho que abriria ao entrar na conta, com as opções dele.
const OLLAMA_OPENS: &str = r"$link, $saved, $program | Where-Object { Test-Path $_ } | Select-Object -First 1";
/// Tudo o que roda da pasta dele, só nesta sessão. O "ollama app" vem antes: ele religaria o servidor.
const OLLAMA_STOP: &str = r"$session = (Get-Process -Id $PID).SessionId
Get-Process | Where-Object { $_.SessionId -eq $session -and $_.Path -like (Join-Path $folder '*') } |
    Sort-Object { $_.Name -ne 'ollama app' } | Stop-Process -Force -ErrorAction SilentlyContinue";
const OLLAMA_BY_HAND: &str = r"$null = New-Item -ItemType Directory -Force $keep
if (Test-Path $link) { Move-Item -LiteralPath $link $saved -Force }
if ($names) {
    $old = @{}
    foreach ($name in $names) { $old[$name] = Get-ItemPropertyValue $run $name }
    ConvertTo-Json $old | Set-Content -LiteralPath $values -Encoding UTF8
    foreach ($name in $names) { Remove-ItemProperty $run $name }
}";
const OLLAMA_AT_LOGIN: &str = r"if (Test-Path $values) {
    foreach ($item in (Get-Content -LiteralPath $values -Raw -Encoding UTF8 | ConvertFrom-Json).PSObject.Properties) {
        Set-ItemProperty $run $item.Name $item.Value
        $names += $item.Name
    }
    Remove-Item -LiteralPath $values
}
if (Test-Path $saved) { Move-Item -LiteralPath $saved $link -Force }
if (-not (Test-Path $link) -and -not $names) {
    $new = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
    $new.TargetPath = $program
    $new.WorkingDirectory = $folder
    $new.Save()
}
Remove-ItemProperty (Join-Path $off 'StartupFolder') 'Ollama.lnk' -ErrorAction SilentlyContinue
foreach ($name in $names) { Remove-ItemProperty (Join-Path $off 'Run') $name -ErrorAction SilentlyContinue }";

pub struct Windows<S> {
    system: S,
    distro: String,
    ollama_port: u16,
    /// A pessoa escolheu que o Workmode cuida do servidor do Ollama.
    managed: bool,
}

impl<S: System> Windows<S> {
    pub fn new(system: S, profile: &Profile) -> Self {
        Self { system, distro: profile.distro().to_string(), ollama_port: profile.ollama.port, managed: false }
    }

    pub fn managing(self, managed: bool) -> Self {
        Self { managed, ..self }
    }

    fn ollama(&self, script: &str) -> Result<String, String> {
        // Sem o "exit", um último comando que não achou o que apagar sairia com 1. Erro de verdade para antes dele
        let output = self.powershell(&format!("{OLLAMA}{script}\nexit 0"))?;
        if output.code == 0 { Ok(String::from_utf8_lossy(&output.stdout).into_owned()) } else { Err(reason(&output)) }
    }

    /// Pelo Explorador, ele nasce com as variáveis da conta de agora, e não com as de quando o Workmode abriu.
    fn start_server(&self) -> Result<(), String> {
        let path = self.ollama(OLLAMA_OPENS)?;
        let path = path.trim();
        if path.is_empty() {
            return Err(workmode_core::environment::ollama::MISSING.into());
        }
        self.system.run("explorer.exe", &[path], QUERY_LIMIT)?;
        common::wait_server(&self.system, self.ollama_port, true)
    }

    fn wsl(&self, args: &[&str]) -> Result<Output, String> {
        Ok(self.system.run("wsl.exe", args, QUERY_LIMIT)?)
    }

    /// Roda na distro. **Liga a distro se ela estiver parada**: nas consultas, confira antes com [`Self::running`].
    fn in_distro(&self, args: &[&str], limit: Duration) -> Result<String, String> {
        let output = self.exec(args, limit)?;
        if output.code != 0 {
            return Err(format!("o {} falhou na distro {}: {}", args[0], self.distro, reason(&output)));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    /// Igual a [`Self::in_distro`], mas quem chama decide o que fazer com o código de saída.
    fn exec(&self, args: &[&str], limit: Duration) -> Result<Output, String> {
        self.enter(&["--cd", "/", "--exec"], args, limit)
    }

    fn enter(&self, options: &[&str], args: &[&str], limit: Duration) -> Result<Output, String> {
        let mut all = vec!["-d", &self.distro];
        all.extend(options);
        all.extend(args);
        Ok(self.system.run("wsl.exe", &all, limit)?)
    }

    /// Distros ligadas. Pergunta ao serviço do WSL, sem ligar a VM.
    fn running(&self) -> Result<Vec<String>, String> {
        // Sem nenhuma ligada, o wsl.exe responde só um aviso, e o código de saída não é documentado
        Ok(inventory::parse_distros(&self.wsl(&["--list", "--running", "--quiet"])?.stdout))
    }

    fn stopped(&self) -> String {
        format!("a distro {} está desligada. Ligue o ambiente antes", self.distro)
    }

    fn is_ours(&self, name: &str) -> bool {
        name.eq_ignore_ascii_case(&self.distro)
    }

    fn is_running(&self) -> Result<bool, String> {
        Ok(self.running()?.iter().any(|name| self.is_ours(name)))
    }

    fn processes(&self) -> Result<Processes, String> {
        inventory::parse_processes(&self.in_distro(&inventory::PS_ARGS, QUERY_LIMIT)?)
    }

    /// Só com a distro ligada: entrar nela a ligaria.
    fn containers(&self, processes: &Processes) -> Result<Vec<Container>, String> {
        if !processes.docker {
            return Ok(vec![]);
        }
        inventory::parse_containers(&self.in_distro(&inventory::DOCKER_PS_ARGS, QUERY_LIMIT)?)
    }

    /// Só com a distro ligada.
    fn residents(&self) -> Result<Vec<Resident>, String> {
        let me = common::user(&self.in_distro(&["id", "-u"], QUERY_LIMIT)?)?;
        ranking::parse_residents(&self.in_distro(&ranking::PS_ARGS, QUERY_LIMIT)?, me)
    }

    /// Só com a distro ligada.
    fn heavy_inside(&self) -> Result<Ranking, String> {
        let residents = self.residents()?;
        let cache_mb = ranking::cache_mb(&self.in_distro(&["cat", "/proc/meminfo"], QUERY_LIMIT)?);
        let mut items: Vec<_> = residents.into_iter().map(Item::from).collect();
        if !self.containers(&self.processes()?)?.is_empty() {
            let stats = self.in_distro(&ranking::DOCKER_STATS_ARGS, QUERY_LIMIT)?;
            let stats = ranking::parse_stats(&stats).ok_or("resposta inesperada do docker stats")?;
            items.extend(stats.into_iter().map(Item::container));
        }
        Ok(Ranking { environment: ranking::top(items), cache_mb, ..Ranking::default() })
    }

    /// Como root, o que o próprio WSL permite à conta dona da distro, sem senha. Só estes dois valores do kernel são escritos.
    fn drop_caches(&self) -> Result<Answer, String> {
        if !self.is_running()? {
            return Ok(Answer::Skipped("a distro parou, e a memória dela volta sozinha".into()));
        }
        self.in_distro(&["sync"], SYNC_LIMIT)?;
        let root = |args: &[&str]| self.enter(&["-u", "root", "--cd", "/", "--exec"], args, QUERY_LIMIT);
        let output = root(&DROP_CACHES)?;
        if output.code != 0 {
            return Err(reason(&output));
        }
        // Junta os pedaços livres, para a VM devolver mais. Nem todo kernel tem: sem isto, ela só devolve menos
        root(&[DROP_CACHES[0], "-w", "vm.compact_memory=1"]).ok();
        Ok(Answer::Done(1))
    }

    /// Sem a lista dos que podem ser encerrados, o consumo ainda aparece.
    fn heavy_apps(&self) -> Result<Vec<Item>, String> {
        let output = self.powershell(APPS)?;
        if output.code != 0 {
            return Err(reason(&output));
        }
        let ours = self.system.apps().unwrap_or_default();
        let way = |name: &str| ours.contains(&name.to_lowercase()).then_some(Way::End);
        let apps = ranking::parse_apps(&String::from_utf8_lossy(&output.stdout))?;
        Ok(apps.into_iter().map(|(name, kilobytes)| Item { way: way(&name), name, kilobytes }).collect())
    }

    fn terminate(&self) -> Result<(), String> {
        if !self.is_running()? {
            return Ok(());
        }
        // Última conferência: um contêiner pode ter subido depois da lista
        let containers = self.containers(&self.processes()?)?;
        if !containers.is_empty() {
            let names: Vec<_> = containers.iter().map(|container| container.name.as_str()).collect();
            return Err(format!("há contêiner rodando de novo ({}); rode o comando outra vez", names.join(", ")));
        }
        let output = self.wsl(&["--terminate", &self.distro])?;
        if output.code != 0 {
            return Err(reason(&output));
        }
        self.wait("a distro continua ligada", TERMINATE_LIMIT, || Ok(!self.is_running()?))
    }

    /// Abre a sessão que mantém a distro ligada. O `Start-Process` a separa deste comando: ela não segura a saída de quem
    /// nos chamou (`workmode on | more` travaria) e continua viva quando o terminal fecha.
    fn hold(&self) -> Result<(), String> {
        let [shell, option, script, name] = inventory::HOLD_ARGS;
        // O esquema do perfil só aceita letras, números, ponto, "_" e "-" no nome da distro
        let command = format!(
            "$ErrorActionPreference = 'Stop'; Start-Process -FilePath wsl.exe -WindowStyle Hidden \
             -ArgumentList '-d {} --cd / --exec {shell} {option} \"{script}\" {name}'",
            self.distro
        );
        let output = self.powershell(&command)?;
        if output.code != 0 {
            return Err(reason(&output));
        }
        self.wait("a distro não ficou ligada", BOOT_LIMIT, || Ok(self.is_running()? && self.processes()?.held))
    }

    /// O disco e o caminho completo dele, que não é mostrado: traz o nome da conta.
    fn find_disk(&self) -> Result<(Disk, String), String> {
        let output = self.powershell(&DISK.replace("{}", &self.distro))?;
        let failed = |why: String| format!("não foi possível ver o disco virtual do WSL: {why}");
        if output.code != 0 {
            return Err(failed(reason(&output)));
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let lines: Vec<_> = text.lines().map(str::trim).collect();
        let [path, size, free, sparse, home] = lines[..] else { return Err(failed("resposta inesperada".into())) };
        let megabytes =
            |text: &str| text.parse::<u64>().map(|bytes| bytes / 1024 / 1024).map_err(|e| failed(e.to_string()));
        let shown = match path.get(..home.len()) {
            Some(start) if !home.is_empty() && start.eq_ignore_ascii_case(home) => {
                format!("%USERPROFILE%{}", &path[home.len()..])
            }
            _ => path.to_string(),
        };
        let drive = path.get(..2).unwrap_or_default().to_string();
        let disk =
            Disk { path: shown, mb: megabytes(size)?, drive, free_mb: megabytes(free)?, sparse: sparse == "True" };
        Ok((disk, path.to_string()))
    }

    fn wait(&self, failure: &str, limit: Duration, ready: impl Fn() -> Result<bool, String>) -> Result<(), String> {
        common::wait(&self.system, failure, limit, ready)
    }

    fn powershell(&self, command: &str) -> Result<Output, String> {
        let options = ["-NoProfile", "-NonInteractive", "-Command", command];
        Ok(self.system.run("powershell.exe", &options, QUERY_LIMIT)?)
    }
}

impl<S: System> Environment for Windows<S> {
    fn glance(&self) -> Result<Glance, String> {
        let installed = self.wsl(&["--list", "--quiet"])?;
        if installed.code != 0 {
            return Err(format!("o WSL não respondeu ou não tem distro instalada: {}", reason(&installed)));
        }
        let running = self.running()?;
        let distro = if running.iter().any(|name| self.is_ours(name)) {
            Distro::Running
        } else if inventory::parse_distros(&installed.stdout).iter().any(|name| self.is_ours(name)) {
            Distro::Stopped
        } else {
            Distro::Missing
        };
        Ok(Glance { distro, other_distros: running.into_iter().filter(|name| !self.is_ours(name)).collect() })
    }

    fn query(&self) -> Result<Snapshot, String> {
        let Glance { distro, other_distros } = self.glance()?;
        // Só entra na distro que já está ligada, senão a consulta acordaria a VM
        let processes = if distro == Distro::Running { self.processes()? } else { Processes::default() };
        Ok(Snapshot {
            distro,
            held: processes.held,
            inside_distro: processes.called_from_here,
            other_distros,
            containers: self.containers(&processes)?,
            sessions: processes.sessions,
            services: vec![],
            models: common::models(&self.system, self.ollama_port)?,
            server: if self.managed { Some(common::answers(&self.system, self.ollama_port)?) } else { None },
        })
    }

    fn server(&self) -> Result<Option<Server>, String> {
        let running = common::answers(&self.system, self.ollama_port)?;
        let text = self.ollama(OLLAMA_LOOK)?;
        let words: Vec<_> = text.split_whitespace().collect();
        let [installed, at_login] = words[..] else { return Err("resposta inesperada sobre o Ollama".into()) };
        let at_login = at_login == "True";
        match (installed == "True", running) {
            (true, _) => Ok(Some(Server { running, at_login, managed: self.managed, ..Server::default() })),
            (false, true) => Ok(Some(Server {
                running,
                refusal: Some(
                    "o Ollama que responde não foi instalado nesta conta, e o Workmode não cuida dele".into(),
                ),
                ..Server::default()
            })),
            (false, false) => Ok(None),
        }
    }

    fn about_containers(&self) -> Vec<(String, String)> {
        // Entrar na distro parada a ligaria, e chamar o Docker parado também
        if !self.is_running().unwrap_or(false) || !self.processes().is_ok_and(|all| all.docker) {
            return vec![];
        }
        self.in_distro(&inventory::DOCKER_ABOUT_ARGS, QUERY_LIMIT).map_or(vec![], |text| inventory::parse_about(&text))
    }

    fn lock(&self) -> Result<Lock, String> {
        self.system.lock()
    }

    fn execute(&mut self, action: &Action) -> Result<(), String> {
        match action {
            Action::HoldDistro { .. } => self.hold(),
            Action::WaitDocker => self.wait("o Docker não ficou pronto", DOCKER_LIMIT, || {
                self.in_distro(&DOCKER_VERSION, QUERY_LIMIT).map(|_| true)
            }),
            Action::ComposeUp { file } => {
                self.in_distro(&["docker", "compose", "-f", file, "up", "-d"], COMPOSE_LIMIT).map(|_| ())
            }
            Action::StopContainer { name, timeout_seconds } => {
                common::stop(name, *timeout_seconds, |args, limit| self.exec(args, limit))
            }
            Action::UnloadModel { name } => common::unload(&self.system, self.ollama_port, name),
            Action::StartService { .. } | Action::StopService { .. } => {
                Err("os serviços da conta só existem no Linux nativo".into())
            }
            Action::StartServer => self.start_server(),
            Action::StopServer => {
                self.ollama(OLLAMA_STOP)?;
                common::wait_server(&self.system, self.ollama_port, false)
            }
            Action::ServerAtLogin { on } => self.ollama(if *on { OLLAMA_AT_LOGIN } else { OLLAMA_BY_HAND }).map(|_| ()),
            Action::TerminateDistro { .. } => self.terminate(),
        }
    }
}
impl<S: System> MemoryProbe for Windows<S> {
    fn measure(&self) -> Result<Usage, String> {
        let output = self.powershell(MEASURE)?;
        let text = String::from_utf8_lossy(&output.stdout);
        let numbers: Vec<u64> = text.split_whitespace().filter_map(|word| word.parse().ok()).collect();
        match numbers[..] {
            [available_mb, vm_resident_mb, vm_private_mb, total_mb] if output.code == 0 => {
                Ok(Usage { available_mb, total_mb, vm_resident_mb, vm_private_mb, containers_mb: None })
            }
            _ => Err(format!("não foi possível medir a memória: {}", reason(&output))),
        }
    }

    fn ranking(&self) -> Ranking {
        let inside = match self.is_running() {
            Ok(true) => self.heavy_inside(),
            Ok(false) => Ok(Ranking::default()),
            Err(error) => Err(error),
        };
        let mut all = inside.unwrap_or_else(|error| Ranking {
            problems: vec![format!("não foi possível ver o consumo dentro do ambiente: {error}")],
            ..Ranking::default()
        });
        match self.heavy_apps() {
            Ok(apps) => all.computer = ranking::top(apps),
            Err(error) => all.problems.push(format!("não foi possível ver o consumo dos aplicativos: {error}")),
        }
        all
    }

    fn loaded(&self) -> Vec<Loaded> {
        common::loaded(&self.system, self.ollama_port)
    }

    fn gpus(&self) -> Result<Vec<Gpu>, String> {
        common::gpus(&self.system)
    }

    fn measure_after_off(&self) -> Result<Usage, String> {
        // Com outra distro ligada, a VM não vai parar: esperar seria à toa
        if self.running()?.is_empty() {
            // Se não parar no prazo, a medida mostra a VM ainda ocupando memória
            self.wait("a VM continua ligada", VM_STOP_LIMIT, || Ok(self.measure()?.vm_resident_mb == 0)).ok();
        }
        self.measure()
    }

    /// Espera a memória da VM parar de cair. Ela demora alguns segundos para começar: antes disso, a espera é maior.
    fn measure_after_reclaim(&self) -> Result<Usage, String> {
        let (start, mut last) = (self.system.now(), self.measure()?);
        let (mut quiet, mut enough) = (0, 4);
        while last.vm_resident_mb > 0 && quiet < enough && self.system.now().saturating_sub(start) < SETTLE_LIMIT {
            self.system.sleep(SETTLE_STEP);
            let now = self.measure()?;
            if now.vm_resident_mb + SETTLED_MB < last.vm_resident_mb {
                (quiet, enough) = (0, 2);
            } else {
                quiet += 1;
            }
            last = now;
        }
        Ok(last)
    }
}
impl<S: System> MemoryReclaimer for Windows<S> {
    fn reclaim(&mut self, step: &Step) -> Result<Answer, String> {
        match step {
            Step::UnloadModel { name } => common::unload_idle(&self.system, self.ollama_port, name),
            Step::DropCaches => self.drop_caches(),
            Step::TrimApps => self.system.trim_apps().map(Answer::Done),
        }
    }
}
impl<S: System> Programs for Windows<S> {
    fn programs(&self) -> Result<Vec<Program>, String> {
        let inside = if self.is_running()? { self.residents()? } else { vec![] };
        let mut all = ranking::programs(inside.into_iter().map(Item::from), Place::Environment);
        all.extend(ranking::programs(self.heavy_apps()?, Place::Computer));
        Ok(all)
    }

    fn end(&mut self, place: Place, name: &str) -> Result<Ended, String> {
        if place == Place::Computer {
            return self.system.end_app(name);
        }
        let find = || {
            // Entrar na distro parada a ligaria
            let all = if self.is_running()? { self.residents()? } else { vec![] };
            Ok(all.into_iter().filter(|item| item.may_end && item.name.eq_ignore_ascii_case(name)).collect())
        };
        common::end(&self.system, find, |args, limit| self.exec(args, limit))
    }
}
impl<S: System> Activity for Windows<S> {
    fn keyboard_idle(&self) -> Result<Duration, String> {
        self.system.keyboard_idle()
    }

    fn processor_used(&self) -> Result<Duration, String> {
        let output = self.powershell(PROCESSOR)?;
        let units = String::from_utf8_lossy(&output.stdout).trim().parse::<u64>().ok().filter(|_| output.code == 0);
        units.map(|units| Duration::from_micros(units / 10)).ok_or_else(|| reason(&output))
    }
}
impl<S: System> VirtualDisk for Windows<S> {
    fn disk(&self) -> Result<Option<Disk>, String> {
        self.find_disk().map(|(disk, _)| Some(disk))
    }

    fn compact(&mut self) -> Result<(), String> {
        let (_, path) = self.find_disk()?;
        let start = self.system.now();
        loop {
            // Um terminal aberto na espera liga a distro de novo
            if self.is_running()? {
                return Err("a distro ligou de novo; desligue o ambiente e repita".into());
            }
            if self.system.compact_disk(&path)? {
                return Ok(());
            }
            if self.system.now().saturating_sub(start) >= DISK_LIMIT {
                return Err(
                    "o disco continua em uso. Se houver outra distro ligada, a VM do WSL pode ainda segurá-lo".into()
                );
            }
            self.system.sleep(Duration::from_secs(2));
        }
    }
}
impl<S: System> Repositories for Windows<S> {
    /// Entra na distro uma vez só, para todos.
    fn repositories(&self) -> Result<Projects, String> {
        if !self.running()?.contains(&self.distro) {
            return Err(self.stopped());
        }
        common::projects(&self.exec(&["sh", "-c", common::LIST, "sh", common::READ], common::PROJECTS_LIMIT)?)
    }
}

impl<S: System> Launcher for Windows<S> {
    /// No Terminal do Windows ou, sem ele, em uma janela do próprio WSL.
    fn open(&self, folder: &Folder, tool: Tool) -> Result<(), String> {
        let _lock = self.lock()?;
        if !self.running()?.contains(&self.distro) {
            return Err(self.stopped());
        }
        let answer = self.exec(&["sh", "-c", common::LOCATE, "sh", &tool.to_string(), folder.path()], QUERY_LIMIT)?;
        let folder = common::located(&answer, tool)?;
        let mut args = vec!["wsl.exe", "-d", &self.distro, "--cd", &folder];
        let command = common::command(tool);
        if !command.is_empty() {
            args.push("--exec");
            args.extend(command);
        }
        // Para o Terminal, o ";" começa outro comando
        let escaped: Vec<_> = args.iter().map(|arg| arg.replace(';', "\\;")).collect();
        let in_tab: Vec<_> = ["new-tab"].into_iter().chain(escaped.iter().map(String::as_str)).collect();
        let own_window = || self.system.launch(args[0], &args[1..], None, true);
        // Ele monta a linha de comando de novo, e não há garantia de que mantenha as aspas de um nome
        if folder.contains('"') {
            own_window()
        } else {
            self.system.launch("wt.exe", &in_tab, None, false).or_else(|_| own_window())
        }
    }
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
