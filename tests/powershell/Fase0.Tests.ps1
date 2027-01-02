# Scripts da VM da Fase 0. O Hyper-V é simulado; os arquivos são reais, em pasta temporária do contêiner.
BeforeDiscovery {
    $scripts = @(Get-ChildItem "$PSScriptRoot/../fase-0" -Filter *.ps1 | ForEach-Object { @{ File = $_.FullName; Name = $_.Name } })
}
BeforeAll {
    $script:RepoRoot = (Resolve-Path "$PSScriptRoot/../..").Path
    # Comandos que só existem no Windows
    function Get-VM { param($Name) } ; function Get-VMSwitch { param($Id, $Name) } ; function Get-VMSnapshot { param($VM) }
    function Get-VMHardDiskDrive { param($VM, $VMSnapshot) } ; function Get-VMDvdDrive { param($VMName) }
    function New-VM { param($Name, $Generation, $MemoryStartupBytes, $Path, $NewVHDPath, $NewVHDSizeBytes, $SwitchName) }
    function Set-VM { param($VM, $Notes, [switch]$StaticMemory, $AutomaticCheckpointsEnabled, $AutomaticStartAction) }
    function Set-VMProcessor { param($VMName, $Count, $ExposeVirtualizationExtensions) }
    function Set-VMKeyProtector { param($VMName, [switch]$NewLocalKeyProtector) } ; function Enable-VMTPM { param($VMName) }
    function Add-VMDvdDrive { param($VMName, $Path) } ; function Set-VMFirmware { param($VMName, $FirstBootDevice) }
    function Set-VMDvdDrive { param([Parameter(ValueFromPipeline = $true)]$Drive, $Path) process { } }
    function Checkpoint-VM { param($Name, $SnapshotName) } ; function Stop-VM { param($VM, [switch]$TurnOff, [switch]$Force) }
    function Remove-VMSnapshot { param($VMSnapshot, [switch]$Confirm) } ; function Remove-VM { param($VM, [switch]$Force) }
    . "$RepoRoot/tests/fase-0/vm.ps1"
}
Describe 'Fase 0: <Name>' -ForEach $scripts {
    BeforeAll { $script:SyntaxErrors = $null; $ast = [Management.Automation.Language.Parser]::ParseFile($File, [ref]$null, [ref]$script:SyntaxErrors) }
    It 'tem BOM e sintaxe válida' {
        [IO.File]::ReadAllBytes($File)[0..2] | Should -Be 0xEF, 0xBB, 0xBF
        $script:SyntaxErrors | Should -BeNullOrEmpty
    }
    It 'não apaga em bloco' {
        [IO.File]::ReadAllText($File) | Should -Not -Match 'Remove-Item[^\r\n]*(-Recurse|\*)|Delete\([^)]*\$true|prune|--unregister|--shutdown'
    }
    It 'só altera a máquina dentro de Invoke-Passo' {
        if ($Name -eq 'provas.ps1') { return } # roda na VM e não apaga nada
        $mutating = '^(New-VM|Set-VM\w*|Enable-VMTPM|Add-VM\w*|Checkpoint-VM|Stop-VM|Remove-VM|Remove-VMSnapshot|Remove-Arquivo|Remove-PastasVazias|New-Item|Save-Manifesto|Enable-WindowsOptionalFeature|Restart-Computer)$'
        $bad = $ast.FindAll({ param($n) $n -is [Management.Automation.Language.CommandAst] -and $n.GetCommandName() -match $mutating }, $true) | Where-Object {
            $p = $_.Parent
            while ($p -and -not ($p -is [Management.Automation.Language.CommandAst] -and $p.GetCommandName() -eq 'Invoke-Passo') -and
                -not ($p -is [Management.Automation.Language.FunctionDefinitionAst] -and $p.Name -eq 'Remove-PastasVazias')) { $p = $p.Parent }
            -not $p
        }
        $bad | ForEach-Object { $_.Extent.Text } | Should -BeNullOrEmpty
    }
}
Describe 'Fase 0: VM temporária' {
    BeforeEach {
        $base = Join-Path $TestDrive ([guid]::NewGuid()); [void](New-Item -ItemType Directory $base)
        $script:Raiz = [IO.Path]::Combine($base, 'workmode-f0'); $script:Evidencias = [IO.Path]::Combine($base, 'evidencias')
        $script:Iso = [IO.Path]::Combine($base, 'Win11.iso'); Set-Content $script:Iso 'iso'
        $script:Vizinho = [IO.Path]::Combine($base, 'pessoal.txt'); Set-Content $script:Vizinho 'meu'
        $script:Aplicar = $true; $script:Calls = @(); $script:Out = @(); $script:TheVm = $null; $script:Snaps = @(); $script:Drives = @(); $script:Free = 500GB; $script:Resposta = 'workmode-f0'
        Mock Write-Host { $script:Out += "$Object" }
        Mock Read-Host { $script:Resposta }
        Mock Start-Sleep { }
        Mock Test-CaminhoLocal { [IO.Path]::IsPathRooted($Caminho) }
        Mock Get-LivreBytes { $script:Free }
        Mock Get-MemoriaLivreGB { 20 }
        Mock Get-VM { $script:TheVm }
        Mock Get-VMSwitch { if ($Id -eq 'c08cb7b8-9b3c-408e-8e30-5e16a3aeb444') { [pscustomobject]@{ Name = 'Default Switch' } } }
        Mock Get-VMSnapshot { $script:Snaps }
        Mock Get-VMHardDiskDrive { $script:Drives | ForEach-Object { [pscustomobject]@{ Path = $_ } } }
        Mock Get-VMDvdDrive { 'dvd' }
        Mock New-VM {
            $script:Calls += "New-VM $MemoryStartupBytes $NewVHDSizeBytes g$Generation"; Set-Content $NewVHDPath 'disco'
            [void](New-Item -ItemType Directory ([IO.Path]::Combine($Path, $Name, 'Virtual Machines')) -Force)
            $script:Drives = @($NewVHDPath); $script:TheVm = [pscustomobject]@{ Name = $Name; Notes = ''; State = 'Off' }; $script:TheVm
        }
        Mock Set-VM { $script:Calls += "Set-VM static=$StaticMemory auto=$AutomaticCheckpointsEnabled"; $script:TheVm.Notes = $Notes }
        Mock Set-VMProcessor { $script:Calls += "cpu $Count $ExposeVirtualizationExtensions" }
        Mock Set-VMKeyProtector { $script:Calls += 'chave' }
        Mock Enable-VMTPM { $script:Calls += 'tpm' }
        Mock Add-VMDvdDrive { $script:Calls += "dvd $Path" }
        Mock Set-VMFirmware { }
        Mock Set-VMDvdDrive { $script:Calls += 'ejetar' }
        Mock Checkpoint-VM { $script:Calls += "ponto $SnapshotName" }
        Mock Stop-VM { $script:Calls += 'desligar' }
        Mock Remove-VMSnapshot { $script:Calls += 'remover ponto'; Get-ChildItem (Get-Pasta 'discos') -Filter *.avhdx | Remove-Item; $script:Snaps = @() }
        Mock Remove-VM { $script:Calls += 'remover VM'; $script:TheVm = $null }
        function New-Pronta {
            New-VmDaFase $script:Iso
            $script:Snaps = @([pscustomobject]@{ Name = 'limpa' })
            $avhdx = [IO.Path]::Combine((Get-Pasta 'discos'), 'workmode-f0_A1.avhdx'); Set-Content $avhdx 'x'; $script:Drives += $avhdx
            $script:Calls = @()
        }
        function Get-Tudo { @(Get-ChildItem $base -Recurse -Force | ForEach-Object { $_.FullName } | Sort-Object) -join "`n" }
    }
    It 'cria com 8 GB fixos, 4 processadores, 100 GB, virtualização aninhada e TPM' {
        New-VmDaFase $script:Iso
        $script:Calls | Should -Be "New-VM $(8GB) $(100GB) g2", 'Set-VM static=True auto=False', 'cpu 4 True', 'chave', 'tpm', "dvd $($script:Iso)"
        (Read-Manifesto).isoSha256 | Should -Be (Get-FileHash $script:Iso).Hash
        $script:TheVm.Notes | Should -Be (Read-Manifesto).marca
    }
    It 'simular criação e remoção não altera nada nem pergunta' {
        $script:Aplicar = $false; $antes = Get-Tudo
        New-VmDaFase $script:Iso
        Get-Tudo | Should -Be $antes; $script:Calls | Should -BeNullOrEmpty
        $script:Aplicar = $true; New-Pronta; $script:Aplicar = $false; $antes = Get-Tudo
        Remove-VmDaFase -Evidencias $script:Evidencias
        Get-Tudo | Should -Be $antes; $script:Calls | Should -BeNullOrEmpty
        Should -Invoke Read-Host -Times 0 -Exactly
        ($script:Out -join "`n") | Should -Match 'simulação\] remover a VM'
    }
    It 'recusa criar: <Why>' -ForEach @(
        @{ Why = 'VM com o mesmo nome'; Prepare = { $script:TheVm = [pscustomobject]@{ Name = 'workmode-f0'; Notes = '' } } }
        @{ Why = 'pasta já existe'; Prepare = { [void](New-Item -ItemType Directory $script:Raiz) } }
        @{ Why = 'pouco espaço'; Prepare = { $script:Free = 100GB } }
        @{ Why = 'ISO ausente'; Prepare = { Remove-Item $script:Iso } }
        @{ Why = 'arquivo que não é ISO'; Prepare = { $script:Iso = $script:Vizinho } }
        @{ Why = 'sem a rede padrão'; Prepare = { Mock Get-VMSwitch { } } }
    ) {
        . $Prepare; { New-VmDaFase $script:Iso } | Should -Throw; $script:Calls | Should -BeNullOrEmpty
    }
    It 'resolve a rede padrão por fallback de nome e aceita -SwitchName' {
        Mock Get-VMSwitch { if ($Name -eq 'Default Switch') { [pscustomobject]@{ Name = 'Default Switch' } } }
        (Get-RedePadrao).Name | Should -Be 'Default Switch'
        Mock Get-VMSwitch { if ($Name -eq 'MinhaRede') { [pscustomobject]@{ Name = 'MinhaRede' } } }
        (Get-RedePadrao 'MinhaRede').Name | Should -Be 'MinhaRede'
        { Get-RedePadrao 'Inexistente' } | Should -Throw '*Inexistente*'
    }
    It 'cria o ponto só com a VM desligada, sem a ISO e sem repetir nome' {
        New-VmDaFase $script:Iso; $script:Calls = @()
        $script:TheVm.State = 'Running'; { New-PontoDaFase 'limpa' } | Should -Throw '*Desligue*'
        $script:TheVm.State = 'Off'; New-PontoDaFase 'limpa'; $script:Calls | Should -Be 'ejetar', 'ponto limpa'
        $script:Snaps = @([pscustomobject]@{ Name = 'limpa' }); { New-PontoDaFase 'limpa' } | Should -Throw '*já existe*'
    }
    It 'remove tudo na ordem segura, mede o espaço e preserva o vizinho' {
        New-Pronta; $script:TheVm.State = 'Running'
        Remove-VmDaFase -Evidencias $script:Evidencias
        $script:Calls | Should -Be 'desligar', 'remover ponto', 'remover VM'
        Test-Path $script:Raiz | Should -BeFalse; Test-Path $script:Iso | Should -BeFalse; Test-Path $script:Vizinho | Should -BeTrue
        (Get-Content ([IO.Path]::Combine($script:Evidencias, 'espaco-c.txt'))) -match '^(Antes de remover|Depois de remover|Liberado):' | Should -HaveCount 3
        $script:Out = @(); Remove-VmDaFase -Evidencias $script:Evidencias; $script:Out | Should -Be 'Nada a remover.'
    }
    It 'nome digitado errado cancela' {
        New-Pronta; $script:Resposta = 's'; $antes = Get-Tudo
        Remove-VmDaFase -Evidencias $script:Evidencias; Get-Tudo | Should -Be $antes; $script:Calls | Should -BeNullOrEmpty
    }
    It 'recusa remover: <Why>' -ForEach @(
        @{ Why = 'VM sem a marca'; Prepare = { $script:TheVm.Notes = 'outra' } }
        @{ Why = 'disco fora da pasta'; Prepare = { $script:Drives += [IO.Path]::Combine($base, 'outro.vhdx') } }
        @{ Why = 'disco com subida de pasta'; Prepare = { $script:Drives += [IO.Path]::Combine((Get-Pasta 'discos'), '..', '..', 'outro.vhdx') } }
        @{ Why = 'manifesto ausente'; Prepare = { Remove-Item (Get-CaminhoManifesto) } }
        @{ Why = 'manifesto adulterado'; Prepare = { Set-Content (Get-CaminhoManifesto) '{"marca":"x"}' } }
        @{ Why = 'pasta de discos é um atalho'; Prepare = { $fora = [IO.Path]::Combine($base, 'fora'); Move-Item (Get-Pasta 'discos') $fora; [void](New-Item -ItemType SymbolicLink -Path (Get-Pasta 'discos') -Target $fora) } }
    ) {
        New-Pronta; . $Prepare; $antes = Get-Tudo
        { Remove-VmDaFase -Evidencias $script:Evidencias } | Should -Throw '*Nada foi alterado*'
        Get-Tudo | Should -Be $antes; $script:Calls | Should -BeNullOrEmpty
    }
    It 'mantém a ISO com -ManterIso ou se o arquivo mudou' {
        New-Pronta; Remove-VmDaFase -ManterIso -Evidencias $script:Evidencias; Test-Path $script:Iso | Should -BeTrue
        New-Pronta; Set-Content $script:Iso 'outro conteúdo'; Remove-VmDaFase -Evidencias $script:Evidencias
        Test-Path $script:Iso | Should -BeTrue; Test-Path $script:Raiz | Should -BeFalse
    }
    It 'arquivo desconhecido não é apagado e dá para terminar depois' {
        New-Pronta; $extra = Get-Pasta 'anotacoes.txt'; Set-Content $extra 'x'
        { Remove-VmDaFase -Evidencias $script:Evidencias } | Should -Throw '*anotacoes.txt*'; Test-Path $extra | Should -BeTrue
        Remove-Item $extra; Remove-VmDaFase -Evidencias $script:Evidencias; Test-Path $script:Raiz | Should -BeFalse
    }
    It 'fusão que não termina: não apaga a VM nem o disco' {
        New-Pronta; Mock Remove-VMSnapshot { }; Mock Wait-Fusao { throw 'ainda está juntando' }
        { Remove-VmDaFase -Evidencias $script:Evidencias } | Should -Throw '*juntando*'
        Test-Path (Get-DiscoBase) | Should -BeTrue; $script:TheVm | Should -Not -BeNullOrEmpty
    }
    It 'a espera da fusão desiste no prazo' { New-Pronta; { Wait-Fusao -Segundos 0 } | Should -Throw '*não foi apagado*' }
}
Describe 'Fase 0: provas' {
    BeforeAll { function Get-CimInstance { param($ClassName) } }
    It 'não carrega fora de uma VM do Hyper-V' {
        Mock Get-CimInstance { [pscustomobject]@{ Manufacturer = 'LENOVO'; Model = '21XX' } }
        { . "$RepoRoot/tests/fase-0/provas.ps1" } | Should -Throw '*não é uma VM*'
    }
    Context 'dentro da VM' {
        BeforeAll {
            $env:USERNAME = 'ana'
            Mock Get-CimInstance { [pscustomobject]@{ Manufacturer = 'Microsoft Corporation'; Model = 'Virtual Machine'; FreePhysicalMemory = 4MB } }
            Mock New-Item { }
            . "$RepoRoot/tests/fase-0/provas.ps1"
            . "$RepoRoot/components/windows/lib/profile.ps1"
        }
        BeforeEach {
            $script:Evidencias = Join-Path $TestDrive ([guid]::NewGuid()); [void][IO.Directory]::CreateDirectory($script:Evidencias)
            Mock Write-Host { }; Mock Start-Sleep { }; Mock Test-VmLigada { $false }; Mock Get-DistrosLigadas { '' }; Mock Invoke-Carga { }; Mock Out-Null { }
            function wsl.exe { }
        }
        It 'gera perfis válidos, sem GPU e com 4 GB' {
            $script:Projeto = Join-Path $TestDrive ([guid]::NewGuid()); [void][IO.Directory]::CreateDirectory("$($script:Projeto)/config")
            Copy-Item "$RepoRoot/config/*.example.json" "$($script:Projeto)/config"
            foreach ($tipo in 'primary', 'secondary') {
                $p = Read-SetupProfile (New-PerfilVm $tipo) "$RepoRoot/schema/profile.schema.json"
                $p.wsl.memory | Should -Be '4GB'; $p.linux.gpu | Should -BeFalse; $p.windowsUser | Should -Be 'ana'; @($p.ollama.models).Count | Should -Be 1
            }
        }
        It 'os ciclos registram três medidas cada e aplicam a meta de 95%' {
            $script:Free = 0; Mock Get-Medida { $script:Free++; [pscustomobject]@{ Momento = $Momento; Hora = ''; DisponivelMB = @{ base = 4000; ligado = 1000; desligado = $(if ($script:Free -le 3) { 3800 } else { 3799 }) }[$Momento]; VmResidenteMB = 0; VmPrivadaMB = 0 } }
            $r = @(Invoke-Ciclos -Quantidade 2 | Where-Object { $_.PSObject.Properties['Passou'] })
            $r[0].Passou | Should -BeTrue; $r[0].Porcento | Should -Be 95
            @(Import-Csv "$($script:Evidencias)/medidas.csv").Count | Should -Be 6
        }
        It 'VM que não para vira erro com o motivo' {
            Mock Test-VmLigada { $true }; Mock Get-DistrosLigadas { 'outra' }
            { Wait-VmParada -Segundos 0 } | Should -Throw '*outra*'
        }
    }
}
