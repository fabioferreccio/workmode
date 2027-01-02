# Instala, reinstala e remove em silêncio, e confere o que fica. Só para uma máquina descartável do GitHub.
# Uso: testar-instalador.ps1 <instalador> <versão>
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Version)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw 'altera o PATH e instala programas: rode só no GitHub Actions' }

$folder = "$env:LOCALAPPDATA\Workmode"
$settings = "$env:APPDATA\dev.workmode.bandeja\bandeja.json"
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Workmode'
$environment = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
function Get-UserPath { $environment.GetValue('Path', '', 'DoNotExpandEnvironmentNames') }
function Assert([bool]$Condition, [string]$What) { if (-not $Condition) { throw "FALHOU: $What" }; "ok: $What" }
function Assert-Path([string]$Expected, [string]$What) { Assert ((Get-UserPath) -eq $Expected) "$What (esperado: $Expected | atual: $(Get-UserPath))" }
# Programas e a trava que outro processo ainda segura
function Get-Held {
    Get-ChildItem $folder -Recurse -File -Include *.exe, *.lock | Where-Object {
        try { [IO.File]::Open($_.FullName, 'Open', 'ReadWrite', 'None').Dispose(); $false } catch { $true }
    } | ForEach-Object Name
}
# O Windows e o antivírus seguram por instantes um programa que acabou de rodar. Na tela, o instalador oferece repetir; em silêncio, desiste
function Wait-Free([string]$What) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $first = @(Get-Held)
    while (@(Get-Held) -and $clock.Elapsed.TotalSeconds -lt 30) { Start-Sleep -Milliseconds 200 }
    "${What}: presos no início: [$($first -join ', ')]; livres após $($clock.ElapsedMilliseconds) ms"
}
function Invoke-Silent([string]$Program) { (Start-Process $Program -ArgumentList '/S' -Wait -PassThru).ExitCode }

# Sem item vazio: o PATH padrão do Windows termina em ";", e o instalador descarta essa sobra
$original = (@((Get-UserPath) -split ';') + '%USERPROFILE%\exemplo' | Where-Object { $_ }) -join ';'
$environment.SetValue('Path', $original, 'ExpandString')
New-Item -ItemType Directory -Force (Split-Path $settings), $folder | Out-Null
Set-Content $settings '{"profile":"C:\\perfil.json"}'

# Operação em andamento: o instalador desiste sem copiar nada
$lock = [IO.File]::Open("$folder\operacao.lock", 'OpenOrCreate', 'ReadWrite', 'ReadWrite')
$lock.Lock(0, 1)
$code = Invoke-Silent $Setup
$lock.Unlock(0, 1); $lock.Dispose()
Assert ($code -ne 0 -and -not (Test-Path "$folder\workmode.exe")) 'desiste durante uma operação'

# Uma versão antiga, com outro ícone. Daqui só dá para conferir o que o arquivo novo traz: cada processo guarda os próprios ícones, e o
# aviso que o instalador dá é para o Explorer
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class ShellIcon {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Info {
        public IntPtr Icon; public int Index; public uint Attributes;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)] public string Name;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 80)] public string Type;
    }
    [DllImport("shell32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SHGetFileInfo(string path, uint attributes, ref Info info, uint size, uint flags);
    [DllImport("user32.dll")] public static extern bool DestroyIcon(IntPtr icon);
    // SHGFI_ICON: o desenho de 32 pontos que o Windows tem guardado para o caminho
    public static IntPtr Get(string path) {
        var info = new Info();
        SHGetFileInfo(path, 0, ref info, (uint)Marshal.SizeOf(info), 0x100);
        return info.Icon;
    }
}
'@
function Get-ShellIcon([string]$Path) {
    $handle = [ShellIcon]::Get($Path)
    if ($handle -eq [IntPtr]::Zero) { throw "sem ícone: $Path" }
    $image = [Drawing.Icon]::FromHandle($handle).ToBitmap()
    $pixels = foreach ($y in 0..($image.Height - 1)) { foreach ($x in 0..($image.Width - 1)) { $image.GetPixel($x, $y).ToArgb().ToString('x8') } }
    $image.Dispose()
    [void][ShellIcon]::DestroyIcon($handle)
    -join $pixels
}
# Um caminho nunca visto não tem nada guardado: mostra o ícone que o arquivo traz de fato
function Get-RealIcon([string]$Program) {
    $copy = Join-Path $env:RUNNER_TEMP "$([guid]::NewGuid()).exe"
    Copy-Item $Program $copy
    Get-ShellIcon $copy
    Remove-Item $copy
}
$program = "$folder\workmode-bandeja.exe"
Copy-Item "$env:WINDIR\System32\charmap.exe" $program
$old = Get-RealIcon $program

foreach ($round in @('instala') + (1..5 | ForEach-Object { "instala por cima ($_)" })) {
    Wait-Free $round
    $code = Invoke-Silent $Setup
    Assert ($code -eq 0) "$round (código $code; presos depois: [$(@(Get-Held) -join ', ')])"
    Assert ((& "$folder\workmode.exe" --version) -eq "workmode $Version") "${round}: a CLI abre"
    Assert-Path "$original;$folder" "${round}: PATH com a pasta uma vez e o resto igual"
}
$new = Get-RealIcon $program
Assert ($new -ne $old) 'instalar por cima troca o ícone do programa'
Assert ((Get-RealIcon "$folder\uninstall.exe") -eq $new) 'o desinstalador usa o mesmo ícone'
$shell = New-Object -ComObject WScript.Shell
foreach ($place in 'Desktop', 'Programs') {
    $link = $shell.CreateShortcut("$([Environment]::GetFolderPath($place))\Workmode.lnk")
    Assert ($link.TargetPath -eq $program -and $link.IconLocation -eq ',0') "o atalho em $place usa o ícone do programa"
}
Assert ((Get-ItemPropertyValue $uninstallKey DisplayVersion) -eq $Version) 'aparece em Aplicativos instalados'
foreach ($file in 'workmode-bandeja.exe', 'LICENSE.txt', 'LICENCAS-DE-TERCEIROS.txt', 'setup\setup.ps1') { Assert (Test-Path "$folder\$file") $file }

# Cada janela abre de verdade, com a página, e termina inteira. Sem perfil salvo, só mostram a primeira tela
Remove-Item $settings
# Procura pelo título: o MainWindowHandle do PowerShell devolve uma janela interna do Tauri, sem título
Add-Type -Namespace Workmode -Name Native -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string type, string title);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
'@
function Open-Window([string]$Argument, [string]$Title) {
    $script:window = Start-Process "$folder\workmode-bandeja.exe" $Argument -PassThru
    $script:handle = [IntPtr]::Zero
    for ($i = 0; $i -lt 300 -and -not [Workmode.Native]::IsWindowVisible($handle); $i++) {
        Start-Sleep -Milliseconds 200
        $script:handle = [Workmode.Native]::FindWindow([NullString]::Value, $Title)
    }
    Assert ([Workmode.Native]::IsWindowVisible($handle)) "a janela $Title abre (programa encerrado: $($window.HasExited))"
}
# WM_SYSCOMMAND com SC_CLOSE, o mesmo do X, do Alt+F4 e da barra de tarefas. Insiste, como faria quem tem pressa
function Close-Window([string]$What) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    do {
        [void][Workmode.Native]::PostMessage($handle, 0x112, [IntPtr]0xF060, [IntPtr]::Zero)
        $ended = $window.WaitForExit(500)
    } until ($ended -or $clock.Elapsed.TotalSeconds -gt 60)
    Assert $ended "$What ($($clock.ElapsedMilliseconds) ms)"
}
$windows = @(
    @('--preparar', 'preparar', 'Preparar este computador'),
    @('--projetos', 'projetos', "Workmode $([char]0x2014) Projetos"),
    @('--detalhes', 'detalhes', "Workmode $([char]0x2014) Detalhes"),
    @('--configuracoes', 'configuracoes', "Workmode $([char]0x2014) Configurações")
)
foreach ($item in $windows) {
    $argument, $name, $title = $item
    # A primeira vez é a mais lenta. Fecha assim que a janela aparece, com a página ainda carregando
    Open-Window $argument $title
    Close-Window "${name}: fechar antes de a página carregar encerra o programa"
    Open-Window $argument $title
    Start-Sleep 5
    $page = @(Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object CommandLine -match "dev\.workmode\.$name")
    Assert ($page.Count -gt 0) "${name}: a página carrega"
    Assert (Test-Path "$env:LOCALAPPDATA\dev.workmode.$name") "${name}: a pasta da página é a que a desinstalação apaga"
    Close-Window "${name}: fechar a janela encerra o programa"
    for ($i = 0; $i -lt 40 -and @($page | Where-Object { Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue }); $i++) { Start-Sleep -Milliseconds 500 }
    Assert (-not @($page | Where-Object { Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue })) "${name}: nenhum processo da página fica"
}
./tests/janelas-no-windows.ps1 "$folder\workmode-bandeja.exe"
Assert (-not (Get-Process workmode-bandeja -ErrorAction SilentlyContinue)) 'sem perfil, não sobra bandeja aberta'

# Atualizar pelas telas, como a pessoa faz: avança com o que já vem marcado, "Desinstalar antes de instalar"
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class Wizard {
    delegate bool Each(IntPtr window, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, Each each, IntPtr data);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr window);
    [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr window, int id);
    [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr window, int index);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder name, int size);
    [DllImport("user32.dll")] static extern IntPtr SendMessageTimeout(IntPtr window, uint message, IntPtr w, IntPtr l, uint flags, uint wait, out IntPtr result);
    static string ClassOf(IntPtr window) { var name = new StringBuilder(64); GetClassName(window, name, 64); return name.ToString(); }
    static void Send(IntPtr window, uint message, int w) { IntPtr result; SendMessageTimeout(window, message, (IntPtr)w, IntPtr.Zero, 0, 3000, out result); }
    // Deixa as caixas da página como pedido e aperta o botão principal (o de número 1). Falso se ainda não dá
    public static bool Next(int process, bool check) {
        var found = IntPtr.Zero;
        EnumWindows((window, _) => {
            uint owner; GetWindowThreadProcessId(window, out owner);
            if (owner == process && IsWindowVisible(window) && ClassOf(window) == "#32770") found = window;
            return true;
        }, IntPtr.Zero);
        var button = found == IntPtr.Zero ? found : GetDlgItem(found, 1);
        if (button == IntPtr.Zero || !IsWindowEnabled(button)) return false;
        var boxes = new List<IntPtr>();
        EnumChildWindows(found, (child, _) => {
            // BS_AUTOCHECKBOX
            if (ClassOf(child) == "Button" && IsWindowVisible(child) && (GetWindowLong(child, -16) & 0xF) == 3) boxes.Add(child);
            return true;
        }, IntPtr.Zero);
        foreach (var box in boxes) Send(box, 0xF1, check ? 1 : 0);
        Send(found, 0x111, 1);
        return true;
    }
}
'@
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
function Get-AtLogin { (Get-Item $run).GetValue('Workmode') }
function Update-ByWindow([string]$What) {
    New-Item -ItemType Directory -Force (Split-Path $settings) | Out-Null
    Set-Content $settings '{"profile":"C:\\perfil.json"}'
    Set-ItemProperty $uninstallKey DisplayVersion '0.0.1'
    Wait-Free $What
    $installer = Start-Process $Setup -PassThru
    $removed = $false
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while (-not $installer.HasExited) {
        if ($clock.Elapsed.TotalSeconds -gt 120) { Stop-Process $installer; throw "FALHOU: ${What}: o instalador não terminou" }
        # A da desinstalação apaga os dados; a do fim não abre o programa
        foreach ($old in @(Get-Process uninstall -ErrorAction SilentlyContinue)) { if ([Wizard]::Next($old.Id, $true)) { $removed = $true } }
        [void][Wizard]::Next($installer.Id, $false)
        Start-Sleep -Milliseconds 300
    }
    Assert $removed "${What}: desinstala antes de instalar"
    Assert (-not (Test-Path $settings)) "${What}: os dados do programa são apagados"
    Assert ((Get-ItemPropertyValue $uninstallKey DisplayVersion) -eq $Version) "${What}: a versão nova fica instalada"
}
if (-not (Test-Path $run)) { New-Item $run | Out-Null }
Update-ByWindow 'atualiza sem início automático'
Assert ($null -eq (Get-AtLogin)) 'o início automático desativado continua desativado'
Set-ItemProperty $run Workmode "`"$program`" --ao-entrar"
Update-ByWindow 'atualiza com início automático'
Assert ((Get-AtLogin) -eq "`"$program`" --ao-entrar") "o início automático volta (atual: $(Get-AtLogin))"
New-Item -ItemType Directory -Force (Split-Path $settings) | Out-Null
Set-Content $settings '{"profile":"C:\\perfil.json"}'
./tests/preparacao-no-windows.ps1 "$folder\workmode.exe"
Remove-Item "$folder\simulacao.json"
$runOnce = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\RunOnce'
if (-not (Test-Path $runOnce)) { New-Item $runOnce | Out-Null }
Set-ItemProperty $runOnce WorkmodePreparar 'teste'

Wait-Free 'desinstala'
Assert ((Invoke-Silent "$folder\uninstall.exe") -eq 0) 'desinstala'
for ($i = 0; $i -lt 30 -and (Test-Path $folder); $i++) { Start-Sleep 1 }
Assert (-not (Test-Path $folder)) 'a pasta do programa some'
Assert (-not (Test-Path $uninstallKey)) 'some de Aplicativos instalados'
Assert-Path $original 'PATH volta ao que era'
Assert ($null -eq (Get-AtLogin)) 'desinstalar de vez tira o início automático'
Assert ($null -eq (Get-Item $runOnce).GetValue('WorkmodePreparar')) 'a continuação agendada some'
Assert (-not (Test-Path "$env:LOCALAPPDATA\dev.workmode.*")) 'os arquivos das janelas somem'
Assert (Test-Path "$env:USERPROFILE\.workmode\perfil.json") 'o perfil criado fica'
Assert (Test-Path $settings) 'a preferência fica, porque ninguém pediu para apagar'
