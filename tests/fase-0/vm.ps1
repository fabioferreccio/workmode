# Funções da VM temporária da Fase 0. Rodam no Windows real, por criar-vm.ps1, criar-ponto.ps1 e remover-vm.ps1.
# Nome e pastas são fixos: a remoção nunca recebe de fora o que apagar. Toda alteração passa por Invoke-Passo.

$script:Nome = 'workmode-f0'
$script:Raiz = 'C:\workmode-f0'
$script:Aplicar = $false

function Get-Pasta { param([string]$Filho) [IO.Path]::Combine($script:Raiz, $Filho) }
function Get-DiscoBase { [IO.Path]::Combine((Get-Pasta 'discos'), "$($script:Nome).vhdx") }
function Get-LivreBytes { (New-Object IO.DriveInfo 'C').AvailableFreeSpace }
function Get-MemoriaLivreGB { [math]::Round((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory / 1MB, 1) }
function Format-GB { param($Bytes) '{0:N1} GB' -f ($Bytes / 1GB) }
function Test-Administrador { ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(544) }
function Test-Atalho { param([string]$Caminho) [bool]((Get-Item -LiteralPath $Caminho -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) }
function Test-CaminhoLocal { param([string]$Caminho) $Caminho -match '^[A-Za-z]:\\[^*?"<>|]+$' }

# Única porta para alterações: sem -Apply, só descreve.
function Invoke-Passo {
    param([string]$Texto, [scriptblock]$Acao)
    if (-not $script:Aplicar) { Write-Host "  [simulação] $Texto"; return }
    Write-Host "  -> $Texto"
    & $Acao
}

function Assert-Ambiente {
    if (-not (Test-Administrador)) { throw 'Abra o PowerShell como administrador.' }
    if (-not (Get-Command Get-VM -ErrorAction SilentlyContinue)) { throw 'O Hyper-V não está ativo. Faça antes o passo 1 do guia.' }
}
function Get-VmDaFase { Get-VM -Name $script:Nome -ErrorAction SilentlyContinue }

# --- Manifesto: prova de que a pasta e a VM foram criadas por este roteiro ----

function Get-CaminhoManifesto { Get-Pasta 'manifesto.json' }
function Save-Manifesto {
    param($Dados)
    [IO.File]::WriteAllText((Get-CaminhoManifesto), ($Dados | ConvertTo-Json), (New-Object Text.UTF8Encoding $false))
}
function Read-Manifesto {
    if (-not (Test-Path -LiteralPath $script:Raiz)) { return }
    foreach ($pasta in $script:Raiz, (Get-Pasta 'vm'), (Get-Pasta 'discos')) {
        if ((Test-Path -LiteralPath $pasta) -and (Test-Atalho $pasta)) { throw "$pasta é um atalho para outro lugar. Nada foi alterado." }
    }
    if (-not (Test-Path -LiteralPath (Get-CaminhoManifesto))) { throw "$($script:Raiz) existe, mas não tem manifesto: não foi criada por este roteiro. Nada foi alterado." }
    $m = [IO.File]::ReadAllText((Get-CaminhoManifesto)) | ConvertFrom-Json
    if ("$($m.marca)" -cnotmatch '^workmode-fase-0:[0-9a-f-]{36}$') { throw 'Manifesto inválido. Nada foi alterado.' }
    $m
}
# A VM só é considerada nossa com a marca do manifesto e todos os discos na pasta do roteiro.
function Assert-VmDaFase {
    param($Vm, $Manifesto)
    if (-not $Manifesto -or "$($Vm.Notes)".Trim() -cne $Manifesto.marca) { throw "A VM '$($script:Nome)' não tem a marca deste roteiro. Nada foi alterado." }
    $pasta = [IO.Path]::GetFullPath((Get-Pasta 'discos'))
    $discos = @(Get-VMHardDiskDrive -VM $Vm) + @(Get-VMSnapshot -VM $Vm | ForEach-Object { Get-VMHardDiskDrive -VMSnapshot $_ })
    foreach ($d in $discos) {
        $caminho = [IO.Path]::GetFullPath($d.Path)
        if ([IO.Path]::GetDirectoryName($caminho) -ne $pasta -or $caminho -notmatch '\.a?vhdx$') { throw "A VM usa um disco fora do roteiro: $caminho. Nada foi alterado." }
    }
}

# --- Criar ----------------------------------------------------------------------

function Get-RedePadrao {
    param([string]$SwitchName)
    if ($SwitchName) {
        $rede = Get-VMSwitch -Name $SwitchName -ErrorAction SilentlyContinue | Select-Object -First 1
        if (-not $rede) { throw "Comutador virtual '$SwitchName' não encontrado no Hyper-V." }
        return $rede
    }
    # Rede com NAT que o Hyper-V do Windows 11 cria sozinho; o Id é igual em todos os idiomas
    $rede = Get-VMSwitch -Id 'c08cb7b8-9b3c-408e-8e30-5e16a3aeb444' -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $rede) { $rede = Get-VMSwitch -Name 'Default Switch' -ErrorAction SilentlyContinue | Select-Object -First 1 }
    if (-not $rede) { throw 'A rede padrão do Hyper-V (Default Switch) não existe. Reinicie o Windows depois de ativar o Hyper-V ou informe -SwitchName.' }
    $rede
}

function New-VmDaFase {
    param([string]$IsoPath, [string]$SwitchName)
    if (Get-VmDaFase) { throw "Já existe uma VM chamada '$($script:Nome)'. Nada foi alterado." }
    if (Test-Path -LiteralPath $script:Raiz) { throw "$($script:Raiz) já existe. Rode remover-vm.ps1 ou confira a pasta. Nada foi alterado." }
    if (-not (Test-CaminhoLocal $IsoPath) -or $IsoPath -notmatch '\.iso$') { throw 'Informe o caminho completo da ISO, em um disco local. Ex.: C:\Users\voce\Downloads\Win11.iso' }
    if (-not (Test-Path -LiteralPath $IsoPath -PathType Leaf) -or (Test-Atalho $IsoPath)) { throw "ISO não encontrada: $IsoPath" }
    $rede = Get-RedePadrao $SwitchName
    $livre = Get-LivreBytes
    if ($livre -lt 120GB) { throw "Espaço insuficiente no C: há $(Format-GB $livre), são necessários 120 GB." }
    $memoria = Get-MemoriaLivreGB
    if ($memoria -lt 9) { Write-Host "Atenção: só $memoria GB de RAM livres. A VM precisa de 8 GB para ligar; feche programas antes." -ForegroundColor Yellow }

    Write-Host "VM $($script:Nome): 8 GB de RAM fixa, 4 processadores, disco dinâmico de até 100 GB em $($script:Raiz)"
    $marca = "workmode-fase-0:$([guid]::NewGuid())"
    Invoke-Passo "criar $($script:Raiz) e registrar a ISO ($IsoPath) para a remoção; calcular o SHA-256 leva alguns minutos" {
        foreach ($pasta in $script:Raiz, (Get-Pasta 'vm'), (Get-Pasta 'discos')) { [void](New-Item -ItemType Directory -Path $pasta) }
        $sha = (Get-FileHash -LiteralPath $IsoPath -Algorithm SHA256).Hash
        Save-Manifesto ([ordered]@{ marca = $marca; criadoEm = (Get-Date -Format s); livreAntesBytes = $livre; isoCaminho = $IsoPath; isoSha256 = $sha })
        Write-Host "     SHA-256 da ISO, para comparar com o da página de download: $sha"
    }
    Invoke-Passo 'criar a VM de geração 2, desligada' {
        $vm = New-VM -Name $script:Nome -Generation 2 -MemoryStartupBytes 8GB -Path (Get-Pasta 'vm') -NewVHDPath (Get-DiscoBase) -NewVHDSizeBytes 100GB -SwitchName $rede.Name
        Set-VM -VM $vm -Notes $marca -StaticMemory -AutomaticCheckpointsEnabled $false -AutomaticStartAction Nothing
    }
    Invoke-Passo 'usar 4 processadores, com virtualização aninhada' {
        Set-VMProcessor -VMName $script:Nome -Count 4 -ExposeVirtualizationExtensions $true
    }
    Invoke-Passo 'ativar o TPM virtual, exigido pelo Windows 11' {
        Set-VMKeyProtector -VMName $script:Nome -NewLocalKeyProtector
        Enable-VMTPM -VMName $script:Nome
    }
    Invoke-Passo 'conectar a ISO e iniciar por ela' {
        Add-VMDvdDrive -VMName $script:Nome -Path $IsoPath
        Set-VMFirmware -VMName $script:Nome -FirstBootDevice (Get-VMDvdDrive -VMName $script:Nome)
    }
}

# --- Ponto de verificação -------------------------------------------------------

function New-PontoDaFase {
    param([string]$Ponto)
    $vm = Get-VmDaFase
    if (-not $vm) { throw "A VM '$($script:Nome)' não existe." }
    Assert-VmDaFase $vm (Read-Manifesto)
    if ("$($vm.State)" -ne 'Off') { throw 'Desligue a VM por dentro do Windows dela antes de criar o ponto.' }
    if (@(Get-VMSnapshot -VM $vm | Where-Object { $_.Name -eq $Ponto }).Count) { throw "O ponto '$Ponto' já existe." }
    Invoke-Passo 'retirar a ISO da VM' { Get-VMDvdDrive -VMName $script:Nome | Set-VMDvdDrive -Path $null }
    Invoke-Passo "criar o ponto de verificação '$Ponto'" { Checkpoint-VM -Name $script:Nome -SnapshotName $Ponto }
}

# --- Remover --------------------------------------------------------------------

function Wait-Fusao {
    param([int]$Segundos = 1800, [int]$Intervalo = 5)
    $limite = (Get-Date).AddSeconds($Segundos)
    while (@(Get-ChildItem -LiteralPath (Get-Pasta 'discos') -Filter '*.avhdx' -ErrorAction SilentlyContinue).Count) {
        if ((Get-Date) -ge $limite) { throw 'O Hyper-V ainda está juntando os pontos ao disco. Espere e rode de novo; o disco não foi apagado.' }
        Start-Sleep -Seconds $Intervalo
    }
}
function Remove-Arquivo {
    param([string]$Caminho, [int]$Espera = 3)
    for ($i = 1; ; $i++) {
        try { Remove-Item -LiteralPath $Caminho -Force -ErrorAction Stop; return }
        catch { if ($i -ge 5) { throw "Não foi possível apagar ${Caminho}: $($_.Exception.Message)" }; Start-Sleep -Seconds $Espera }
    }
}
# Só pastas vazias: Directory.Delete sem recursão falha se houver qualquer arquivo.
function Remove-PastasVazias {
    param([string]$Pasta)
    if (-not (Test-Path -LiteralPath $Pasta)) { return }
    foreach ($filha in @(Get-ChildItem -LiteralPath $Pasta -Directory -Force)) { if (-not (Test-Atalho $filha.FullName)) { Remove-PastasVazias $filha.FullName } }
    if (-not @(Get-ChildItem -LiteralPath $Pasta -Force).Count) { [IO.Directory]::Delete($Pasta, $false) }
}

function Remove-VmDaFase {
    param([switch]$ManterIso, [string]$Evidencias)
    $m = Read-Manifesto
    $vm = Get-VmDaFase
    if (-not $m -and -not $vm) { Write-Host 'Nada a remover.'; return }
    if ($vm) { Assert-VmDaFase $vm $m }
    $disco = Get-DiscoBase
    $antes = Get-LivreBytes

    $iso = $null
    if (-not $ManterIso -and (Test-CaminhoLocal $m.isoCaminho) -and $m.isoCaminho -match '\.iso$' -and (Test-Path -LiteralPath $m.isoCaminho -PathType Leaf)) {
        Write-Host 'Conferindo a ISO...'
        if (-not (Test-Atalho $m.isoCaminho) -and (Get-FileHash -LiteralPath $m.isoCaminho -Algorithm SHA256).Hash -eq $m.isoSha256) { $iso = $m.isoCaminho }
        else { Write-Host "Atenção: $($m.isoCaminho) não é mais a ISO usada na criação e será mantida." -ForegroundColor Yellow }
    }

    Write-Host 'Será apagado, sem volta:'
    if ($vm) { Write-Host "  - VM $($script:Nome) ($($vm.State)) e seus pontos: $((@(Get-VMSnapshot -VM $vm) | ForEach-Object { $_.Name }) -join ', ')" }
    foreach ($arquivo in $disco, $iso) { if ($arquivo -and (Test-Path -LiteralPath $arquivo)) { Write-Host "  - $arquivo ($(Format-GB (Get-Item -LiteralPath $arquivo).Length))" } }
    Write-Host "  - $($script:Raiz), só se ficar vazia"
    Write-Host "Livre no C: agora: $(Format-GB $antes)"
    if (-not @(Get-ChildItem -LiteralPath $Evidencias -Recurse -File -ErrorAction SilentlyContinue).Count) {
        Write-Host "Atenção: não há evidências em $Evidencias. Copie-as da VM antes; depois não dá mais." -ForegroundColor Yellow
    }
    if ($script:Aplicar -and (Read-Host "Para confirmar, digite $($script:Nome)") -cne $script:Nome) { Write-Host 'Cancelado. Nada foi alterado.'; return }

    if ($vm) {
        if ("$($vm.State)" -ne 'Off') { Invoke-Passo 'desligar a VM' { Stop-VM -VM $vm -TurnOff -Force } }
        Invoke-Passo 'remover os pontos e esperar o Hyper-V juntá-los ao disco (pode demorar)' {
            foreach ($ponto in @(Get-VMSnapshot -VM $vm)) { Remove-VMSnapshot -VMSnapshot $ponto -Confirm:$false }
        }
    }
    # Fora do bloco acima para valer também quando uma remoção anterior parou no meio
    Invoke-Passo 'conferir se os pontos já foram juntados' { Wait-Fusao }
    if ($vm) { Invoke-Passo 'remover a VM do Hyper-V' { Remove-VM -VM $vm -Force } }
    foreach ($arquivo in $disco, $iso) {
        if ($arquivo -and (Test-Path -LiteralPath $arquivo)) { Invoke-Passo "apagar $arquivo" { Remove-Arquivo $arquivo } }
    }
    Invoke-Passo "apagar as pastas vazias de $($script:Raiz)" {
        Remove-PastasVazias (Get-Pasta 'vm'); Remove-PastasVazias (Get-Pasta 'discos')
        $sobra = @(Get-ChildItem -LiteralPath $script:Raiz -Recurse -File -Force | Where-Object { $_.FullName -ne (Get-CaminhoManifesto) })
        if ($sobra.Count) { throw "Sobraram arquivos que o roteiro não criou; confira e apague à mão: $(($sobra | ForEach-Object { $_.FullName }) -join ', ')" }
        Remove-Arquivo (Get-CaminhoManifesto)
        Remove-PastasVazias $script:Raiz
    }
    Invoke-Passo "registrar o espaço em $Evidencias" {
        $depois = Get-LivreBytes
        [void](New-Item -ItemType Directory -Path $Evidencias -Force)
        $linhas = "Antes de criar a VM: $(Format-GB $m.livreAntesBytes)", "Antes de remover: $(Format-GB $antes)", "Depois de remover: $(Format-GB $depois)", "Liberado: $(Format-GB ($depois - $antes))"
        [IO.File]::WriteAllLines([IO.Path]::Combine($Evidencias, 'espaco-c.txt'), [string[]]$linhas)
        $linhas | ForEach-Object { Write-Host "     $_" }
    }
}
