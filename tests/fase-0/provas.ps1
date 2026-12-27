# Funções das provas da Fase 0. Use DENTRO da VM:  . .\provas.ps1
# Várias desligam o WSL; por isso o arquivo se recusa a carregar fora de uma VM do Hyper-V.

$script:Evidencias = 'C:\fase0\evidencias'
$script:Projeto = [IO.Path]::GetFullPath([IO.Path]::Combine($PSScriptRoot, '..', '..'))

function Test-DentroDaVm {
    $pc = Get-CimInstance Win32_ComputerSystem
    $pc.Manufacturer -eq 'Microsoft Corporation' -and $pc.Model -eq 'Virtual Machine'
}
if (-not (Test-DentroDaVm)) { throw 'Este computador não é uma VM do Hyper-V. Nada foi carregado: estas provas desligam o WSL.' }
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$env:WSL_UTF8 = '1'
[void](New-Item -ItemType Directory -Path $script:Evidencias -Force)

function Add-Linha { param([string]$Arquivo, $Objeto) $Objeto | Export-Csv -LiteralPath ([IO.Path]::Combine($script:Evidencias, $Arquivo)) -Append -NoTypeInformation -Encoding UTF8 }
function Get-DistrosLigadas { @(& wsl.exe --list --running --quiet 2>$null | ForEach-Object { "$_".Trim() } | Where-Object { $_ -and $_ -notmatch ' ' }) -join '+' }
function Test-VmLigada { [bool](Get-Process vmmemWSL -ErrorAction SilentlyContinue) }

function Get-Medida {
    param([string]$Momento)
    $so = Get-CimInstance Win32_OperatingSystem
    $vm = Get-Process vmmemWSL -ErrorAction SilentlyContinue
    [pscustomobject]@{
        Momento       = $Momento
        Hora          = Get-Date -Format 'HH:mm:ss'
        DisponivelMB  = [int]($so.FreePhysicalMemory / 1KB)
        VmResidenteMB = if ($vm) { [int]($vm.WorkingSet64 / 1MB) } else { 0 }
        VmPrivadaMB   = if ($vm) { [int]($vm.PrivateMemorySize64 / 1MB) } else { 0 }
    }
}
function Save-Medida {
    param([string]$Momento, [int]$Ciclo = 0)
    $m = Get-Medida $Momento | Select-Object @{ n = 'Ciclo'; e = { $Ciclo } }, *, @{ n = 'Distros'; e = { Get-DistrosLigadas } }
    Add-Linha 'medidas.csv' $m
    $m
}
function Save-Prova {
    param([Parameter(Mandatory = $true)][string]$Id, [Parameter(Mandatory = $true)][ValidateSet('passou', 'falhou', 'registrada')][string]$Resultado, [string]$Nota = '')
    Add-Linha 'provas.csv' ([pscustomobject]@{ Hora = Get-Date -Format s; Id = $Id; Resultado = $Resultado; Nota = $Nota })
}
function Save-Ambiente {
    $so = Get-CimInstance Win32_OperatingSystem
    $linhas = @("$($so.Caption) $($so.Version)", "PowerShell $($PSVersionTable.PSVersion)") + @(& wsl.exe --version 2>$null)
    [IO.File]::WriteAllLines([IO.Path]::Combine($script:Evidencias, 'versoes.txt'), [string[]]$linhas)
    $linhas
}

# Perfil próprio da VM: sem GPU, 4 GB para o WSL, um só modelo e identidade fictícia, para procurar nos logs (I7).
function New-PerfilVm {
    param([ValidateSet('primary', 'secondary')][string]$Tipo, [string]$Secundaria = 'secundaria')
    $p = [IO.File]::ReadAllText([IO.Path]::Combine($script:Projeto, 'config', "$Tipo.example.json")) | ConvertFrom-Json
    $p.windowsUser = $env:USERNAME
    $p.wsl.memory = '4GB'; $p.wsl.processors = 4; $p.linux.gpu = $false
    $p.git.name = 'Pessoa Ficticia'; $p.git.email = 'ficticia@example.com'
    $p.ollama.models = @($p.ollama.models | Where-Object { $_.name -like 'bge-m3:*' })
    if ($Tipo -eq 'primary') { $p.machine.secondaryUsers = @($Secundaria) }
    $destino = [IO.Path]::Combine($script:Projeto, 'config', "$Tipo.json")
    [IO.File]::WriteAllText($destino, ($p | ConvertTo-Json -Depth 10), (New-Object Text.UTF8Encoding $false))
    $destino
}

# Retrato do que o setup altera no Windows, para provar que -Verify e -DryRun não mudam nada.
function Get-Retrato {
    $wslconfig = [IO.Path]::Combine($env:USERPROFILE, '.wslconfig')
    $partes = @(
        if (Test-Path -LiteralPath $wslconfig) { (Get-FileHash -LiteralPath $wslconfig).Hash } else { 'sem .wslconfig' }
        "logs=$(Test-Path -LiteralPath ([IO.Path]::Combine($env:LOCALAPPDATA, 'setup-dev-ia')))"
        foreach ($alvo in 'User', 'Machine') {
            $vars = [Environment]::GetEnvironmentVariables($alvo)
            foreach ($nome in $vars.Keys | Sort-Object) { "$alvo $nome=$($vars[$nome])" }
        }
    )
    $partes -join "`n"
}
function Invoke-SetupDaVm {
    param([ValidateSet('Verify', 'DryRun', 'Apply')][string]$Modo, [string]$Perfil, [string]$Id)
    $ErrorActionPreference = 'Continue'
    $lista = '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', [IO.Path]::Combine($script:Projeto, 'setup.ps1'), '-ProfilePath', $Perfil, "-$Modo"
    # O -Apply faz perguntas e pede senha: precisa do terminal, sem redirecionar. O log dele já fica gravado.
    if ($Modo -eq 'Apply') {
        # Sem -Wait: ele esperaria também os programas que o setup abre, como o Ollama
        $processo = Start-Process powershell.exe -ArgumentList $lista -NoNewWindow -PassThru
        [void]$processo.Handle; $processo.WaitForExit()
        $nota = "código $($processo.ExitCode)"
    }
    else {
        $antes = Get-Retrato
        $saida = @(& powershell.exe @lista 2>&1 | ForEach-Object { "$_"; Write-Host "$_" })
        $codigo = $LASTEXITCODE
        [IO.File]::WriteAllLines([IO.Path]::Combine($script:Evidencias, "$Id-$Modo.txt"), [string[]]$saida)
        $nota = "código $codigo, $(if ((Get-Retrato) -ceq $antes) { 'nada mudou' } else { 'ALGO MUDOU' })"
    }
    Save-Prova $Id 'registrada' "$Modo, $nota"
    $nota
}

# --- Ciclo ------------------------------------------------------------------------

function Invoke-Carga {
    param([string]$Distro, [ValidateSet('subir', 'gravar', 'parar', 'conferir')][string]$Acao)
    & wsl.exe -d $Distro --cd $PSScriptRoot --exec bash ./carga.sh $Acao | Out-Host
    if ($LASTEXITCODE -ne 0) { throw "carga.sh $Acao falhou (código $LASTEXITCODE)" }
}
# Devolve em quantos segundos a VM do WSL parou.
function Wait-VmParada {
    param([int]$Segundos = 600)
    $relogio = [Diagnostics.Stopwatch]::StartNew()
    while (Test-VmLigada) {
        if ($relogio.Elapsed.TotalSeconds -ge $Segundos) { throw "A VM do WSL não parou em $Segundos s. Distros ligadas: $(Get-DistrosLigadas)" }
        Start-Sleep -Seconds 2
    }
    [int]$relogio.Elapsed.TotalSeconds
}
function Invoke-Ciclos {
    param([string]$Distro = 'Ubuntu', [int]$Quantidade = 10)
    for ($c = 1; $c -le $Quantidade; $c++) {
        Write-Host "Ciclo $c de $Quantidade" -ForegroundColor Cyan
        [void](Wait-VmParada); Start-Sleep -Seconds 120
        Save-Medida 'base' $c
        Invoke-Carga $Distro 'subir'
        Save-Medida 'ligado' $c
        Invoke-Carga $Distro 'parar'
        & wsl.exe --terminate $Distro | Out-Null
        $tempo = Wait-VmParada; Start-Sleep -Seconds 60
        Save-Medida 'desligado' $c
        Save-Prova 'ciclo' 'registrada' "ciclo ${c}: a VM parou em $tempo s"
    }
    Get-ResultadoCiclos
}
# Quanto a memória varia sozinha, com o WSL parado.
function Save-Variacao {
    [void](Wait-VmParada)
    foreach ($par in 1..3) { Save-Medida 'variacao-a' $par; Start-Sleep -Seconds 300; Save-Medida 'variacao-b' $par }
}
# Meta da decisão 0006: disponível depois de desligar >= 95% da base, em todos os ciclos.
function Get-ResultadoCiclos {
    $linhas = @(Import-Csv -LiteralPath ([IO.Path]::Combine($script:Evidencias, 'medidas.csv')) | Where-Object { [int]$_.Ciclo -gt 0 })
    foreach ($grupo in $linhas | Where-Object { $_.Momento -eq 'base' -or $_.Momento -eq 'desligado' } | Group-Object Ciclo) {
        # A última medida vale, se o ciclo tiver sido repetido
        $base = @($grupo.Group | Where-Object { $_.Momento -eq 'base' })[-1]
        $fim = @($grupo.Group | Where-Object { $_.Momento -eq 'desligado' })
        if (-not $fim.Count) { continue }
        $porcento = [math]::Round(100 * [int]$fim[-1].DisponivelMB / [int]$base.DisponivelMB, 1)
        [pscustomobject]@{ Ciclo = [int]$grupo.Name; Porcento = $porcento; Passou = $porcento -ge 95 }
    }
}
