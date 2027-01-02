# Pester 5, em contêiner Linux (tests/run.sh): todo acesso ao Windows é simulado.
BeforeDiscovery {
    $root = (Resolve-Path "$PSScriptRoot/../..").Path
    $json = [IO.File]::ReadAllText("$root/tests/perfil-casos.json") | ConvertFrom-Json
    $profileCases = @($json | ForEach-Object { @{ name = $_.name; valid = $_.valid; case = $_ } })
    $files = @(Get-ChildItem $root -Recurse -Filter *.ps1 | Where-Object { $_.FullName -notmatch 'tests' } | ForEach-Object { @{ File = $_.FullName; Name = $_.Name } })
}
BeforeAll {
    $script:RepoRoot = (Resolve-Path "$PSScriptRoot/../..").Path
    $env:USERPROFILE = Join-Path $TestDrive 'user'; $env:LOCALAPPDATA = Join-Path $TestDrive 'local'; $env:USERNAME = 'ana'
    [void](New-Item -ItemType Directory $env:USERPROFILE, $env:LOCALAPPDATA -Force)
    # Comandos que só existem no Windows
    function Get-LocalUser { param($Name) } ; function New-LocalUser { param($Name, $Password) }
    function Add-LocalGroupMember { param($SID, $Member) } ; function Get-LocalGroupMember { param($SID) }
    function Get-CimInstance { param($ClassName, $Filter) }
    # Na mesma ordem do setup.ps1
    foreach ($m in [regex]::Matches([IO.File]::ReadAllText("$RepoRoot/setup.ps1"), 'foreach \(\$name in ([^)]+)\).*windows\\(\w+)')) {
        foreach ($n in $m.Groups[1].Value -replace "[' ]" -split ',') { . "$RepoRoot/components/windows/$($m.Groups[2].Value)/$n.ps1" }
    }

    function New-TestProfile {
        param([string]$Kind, [scriptblock]$Edit = {})
        $p = Read-Json "$RepoRoot/config/$Kind.example.json"; $p.windowsUser = 'ana'; & $Edit $p
        $file = Join-Path $TestDrive "$Kind-$([guid]::NewGuid()).json"; $p | ConvertTo-Json -Depth 10 | Set-Content $file; $file
    }
    # Um caso de tests/perfil-casos.json: o que tirar e o que pôr no perfil de exemplo, pelo caminho com pontos
    function Get-Place {
        param($Root, [string]$Path)
        $keys = @($Path.Split('.'))
        for ($i = 0; $i -lt $keys.Count - 1; $i++) { $Root = if ($Root -is [array]) { $Root[[int]$keys[$i]] } else { $Root.($keys[$i]) } }
        $Root, $keys[-1]
    }
    function Edit-Case {
        param($Root, $Case)
        if ($Case.PSObject.Properties['remove']) {
            foreach ($path in $Case.remove) { $at, $key = Get-Place $Root $path; $at.PSObject.Properties.Remove($key) }
        }
        if ($Case.PSObject.Properties['set']) {
            foreach ($item in $Case.set.PSObject.Properties) {
                $at, $key = Get-Place $Root $item.Name
                $at | Add-Member -NotePropertyName $key -NotePropertyValue $item.Value -Force
            }
        }
    }
    function Start-Run {
        param([string]$Kind, [string]$Mode, [string[]]$Only = @(), [string[]]$Overwrite = @(), [scriptblock]$Edit = {})
        $script:P = Read-SetupProfile (New-TestProfile $Kind $Edit) "$RepoRoot/schema/profile.schema.json"
        $script:Root = 'C:\setup'; $script:ProfileFile = 'C:\p.json'; $script:LogFile = $null; $script:Out = @(); $script:Mutations = @()
        Invoke-Setup -Mode $Mode -Only $Only -Overwrite $Overwrite
    }
}
Describe 'Arquivo <Name>' -ForEach $files {
    It 'tem BOM e sintaxe válida' {
        [IO.File]::ReadAllBytes($File)[0..2] | Should -Be 0xEF, 0xBB, 0xBF
        $errors = $null; [void][Management.Automation.Language.Parser]::ParseFile($File, [ref]$null, [ref]$errors); $errors | Should -BeNullOrEmpty
    }
    It 'só altera o sistema dentro de Invoke-Change' {
        if ($File -notmatch 'windows[/\\](machine|user)') { return }
        $ast = [Management.Automation.Language.Parser]::ParseFile($File, [ref]$null, [ref]$null)
        $mutating = '^(Set-EnvVar|Install-Package|Write-TextFile|Backup-File|Invoke-Checked|New-Item|New-ItemProperty|Set-ItemProperty|Remove-Item|Move-Item|Copy-Item|Set-Content|Add-Content|Out-File|New-LocalUser|Add-LocalGroupMember|Stop-Process|Set-Acl|Start-Process)$'
        $bad = $ast.FindAll({ param($n) $n -is [Management.Automation.Language.CommandAst] -and $n.GetCommandName() -match $mutating }, $true) | Where-Object {
            $p = $_.Parent; while ($p -and -not ($p -is [Management.Automation.Language.CommandAst] -and $p.GetCommandName() -eq 'Invoke-Change')) { $p = $p.Parent }; -not $p
        }
        $bad | ForEach-Object { $_.Extent.Text } | Should -BeNullOrEmpty
    }
}
Describe 'Execução' {
    It 'todos os arquivos de componente são carregados' {
        $script:Components.Count | Should -Be @(Get-ChildItem "$RepoRoot/components/windows/machine", "$RepoRoot/components/windows/user" -Filter *.ps1).Count
    }
    BeforeEach {
        $script:Admin = $false; $script:UserEnv = @{}; $script:MachineEnv = @{}; $script:Tags = @(); $script:Apps = ''; $script:HasDistro = $false
        $script:Writers = @('S-1-5-11'); $script:LinuxCode = 2; $script:LinuxText = ''; $script:Registry = @{}; $script:Vmp = $false
        Mock Write-Host { $script:Out += "$Object" }
        Mock Test-Admin { $script:Admin }
        Mock Test-VirtualMachinePlatform { $script:Vmp }
        Mock Get-EnvVar { if ($Target -eq 'User') { $script:UserEnv[$Name] } else { $script:MachineEnv[$Name] } }
        Mock Get-EnvNames { @($script:UserEnv.Keys) }
        Mock Get-AppVersion { $script:Apps }
        Mock Get-RegistryValue { $script:Registry[$Name] }
        Mock Get-OllamaTags { $script:Tags }
        Mock Test-Distro { $script:HasDistro }
        Mock Get-ModelWriters { $script:Writers }
        Mock Get-AccountSid { 'S-1-5-21-1' }
        Mock Get-LocalUser { }
        Mock Invoke-LinuxSetup { if ($Flag -eq '--apply') { $script:Mutations += 'linux' }; [pscustomobject]@{ Code = $script:LinuxCode; Output = $script:LinuxText } }
        Mock Invoke-Native { if ("$Arguments" -notmatch '^(--version|--list)') { $script:Mutations += "$File $Arguments" }; [pscustomobject]@{ Code = 1; Output = '' } }
        Mock Invoke-Checked { $script:Mutations += "$File $Arguments" }
        Mock Set-EnvVar { $script:Mutations += "env $Target $Name=$Value"; if ($Target -eq 'User') { $script:UserEnv[$Name] = $Value } else { $script:MachineEnv[$Name] = $Value } }
        Mock New-ItemProperty { $script:Mutations += "reg $Name"; $script:Registry[$Name] = $Value }
        Mock New-LocalUser { $script:Mutations += 'conta' }
    }
    It '<Mode> em máquina vazia (<Kind>, admin=<IsAdmin>): zero alterações' -ForEach @(
        foreach ($m in 'Verify', 'DryRun') { foreach ($k in 'primary', 'secondary') { foreach ($a in $true, $false) { @{ Mode = $m; Kind = $k; IsAdmin = $a } } } }
    ) {
        $script:Admin = $IsAdmin
        $before = @(Get-ChildItem $env:USERPROFILE, $env:LOCALAPPDATA -Recurse -Force).Count
        Start-Run $Kind $Mode -Edit { param($p) if ($p.mode -eq 'primary') { $p.machine.secondaryUsers = @('Zig') } } | Should -Be 2
        $script:Mutations | Should -BeNullOrEmpty
        @(Get-ChildItem $env:USERPROFILE, $env:LOCALAPPDATA -Recurse -Force).Count | Should -Be $before
        if ($Mode -eq 'DryRun' -and $Kind -eq 'primary') { $script:Out -match 'simulação' | Should -Not -BeNullOrEmpty }
    }
    It 'secundário nunca altera a máquina e diz o que o admin deve rodar' {
        Start-Run 'secondary' 'Apply' -Only 'wsl,maestri,ollama-dir,ollama-env' | Should -Be 2
        $script:Mutations | Should -Be 'env User OLLAMA_KEEP_ALIVE=1m', 'env User OLLAMA_HOST=127.0.0.1:11435', 'env User OLLAMA_NOPRUNE=1'
        ($script:Out -join "`n") | Should -Match 'Peça à conta principal(.|\n)*-Only wsl,maestri,ollama-dir'
    }
    It 'secundário como administrador é recusado' { $script:Admin = $true; { Start-Run 'secondary' 'Apply' } | Should -Throw '*sem administrador*' }
    It 'perfil de outra conta é recusado' {
        { Start-Run 'primary' 'Apply' -Edit { param($p) $p.windowsUser = 'Zig' } } | Should -Throw '*Nada foi alterado*'; $script:Mutations | Should -BeNullOrEmpty
    }
    It 'OLLAMA_* divergente só muda com -Overwrite; variável fora do perfil fica' {
        $script:UserEnv = @{ OLLAMA_KEEP_ALIVE = '30m'; OLLAMA_NUM_GPU = '99' }
        Mock Confirm-Overwrite { $Allowed -contains $Name }
        Start-Run 'primary' 'Apply' -Only 'ollama-env' | Should -Be 2; $script:UserEnv.OLLAMA_KEEP_ALIVE | Should -Be '30m'
        Start-Run 'primary' 'Apply' -Only 'ollama-env' -Overwrite 'ollama-env' | Should -Be 0
        $script:UserEnv.OLLAMA_KEEP_ALIVE | Should -Be '1m'; $script:UserEnv.OLLAMA_NUM_GPU | Should -Be '99'
        Start-Run 'primary' 'Apply' -Only 'ollama-env' | Should -Be 0; $script:Mutations | Should -BeNullOrEmpty
    }
    It 'secundário não baixa modelos' { Start-Run 'secondary' 'Apply' -Only 'ollama-models' | Should -Be 2; $script:Mutations | Should -BeNullOrEmpty }
    It 'administrador só cuida da máquina' {
        $script:Admin = $true; [void](Start-Run 'primary' 'Verify'); ($script:Out -join "`n") | Should -Not -Match '\] +(wslconfig|ollama-env|linux) '
    }
    It 'pasta de modelos: secundário só leitura, herança cortada' {
        $script:Admin = $true; $script:MachineEnv.OLLAMA_MODELS = 'C:\OllamaModels'
        Mock Test-Path { $LiteralPath -eq 'C:\OllamaModels' }; Mock Get-ChildItem { 'blobs' }
        Start-Run 'primary' 'Apply' -Only 'ollama-dir' -Overwrite 'ollama-dir' | Out-Null
        $all = $script:Mutations -join "`n"
        $all | Should -Match 'icacls.exe C:\\OllamaModels /inheritance:r .*\*S-1-5-21-1:\(OI\)\(CI\)M \*S-1-5-32-545:\(OI\)\(CI\)RX'
        $all | Should -Match '/remove:g \*S-1-5-11'; $all | Should -Match '/reset /T'; $all | Should -Not -Match '545:\(OI\)\(CI\)(F|M)'
    }
    It 'Edge: segunda execução sem mudanças' {
        $script:Admin = $true; Mock Test-Path { $true }
        Start-Run 'primary' 'Apply' -Only 'edge' | Should -Be 0; $script:Mutations.Count | Should -Be 6
        Start-Run 'primary' 'Apply' -Only 'edge' | Should -Be 0; $script:Mutations | Should -BeNullOrEmpty
    }
    It 'componente do WSL em -Only é repassado' {
        $script:HasDistro = $true; $script:LinuxCode = 0
        Start-Run 'primary' 'Verify' -Only 'docker,git' | Should -Be 0; $script:LinuxOnly | Should -Be 'docker', 'git'
    }
    It 'pendências do Ubuntu aparecem com nome e motivo (<Mode>)' -ForEach @{ Mode = 'Verify' }, @{ Mode = 'DryRun' } {
        $script:HasDistro = $true
        $script:LinuxText = "WSL | perfil primary | modo verify`r`n[ok]        node          versão 24`r`n[ausente]   skills        `r`n" +
            "[divergente] git          diferente do perfil: user.name `r`n[ausente]   ollama-link   faltam modelos: bge-m3 `r`nResumo: 0 alterado(s), 3 pendente(s), 0 com erro"
        Start-Run 'primary' $Mode -Only 'linux' | Should -Be 2
        $line = @($script:Out -match '^\[ausente\] +linux ')
        $line | Should -Be '[ausente]     linux          3 pendências no Ubuntu: skills; git (diferente do perfil: user.name); ollama-link (faltam modelos: bge-m3)'
    }
    It 'Ubuntu <Why>: <Text>' -ForEach @(
        @{ Why = 'certo'; Distro = $true; Code = 0; Text = '[ok] linux todos os componentes do WSL'; Exit = 0 }
        @{ Why = 'ausente'; Distro = $false; Code = 2; Text = '[ausente] linux depende da distribuição'; Exit = 2 }
        @{ Why = 'com erro'; Distro = $true; Code = 1; Text = 'ERRO em linux: a verificação no WSL falhou'; Exit = 1 }
        @{ Why = 'com pendência sem detalhe'; Distro = $true; Code = 2; Text = 'rode com -Verify -Only linux para ver quais'; Exit = 2 }
    ) {
        $script:HasDistro = $Distro; $script:LinuxCode = $Code
        Start-Run 'primary' 'Verify' -Only 'linux' | Should -Be $Exit
        ($script:Out -join "`n") -replace ' +', ' ' | Should -Match ([regex]::Escape($Text))
    }
    It 'erro num componente não esconde os outros e sai com 1' {
        Mock Get-EnvNames { throw 'boom' }; Start-Run 'primary' 'Verify' -Only 'ollama-env,vscode' | Should -Be 1
        ($script:Out -join "`n") | Should -Match 'ERRO em ollama-env(.|\n)*vscode'
    }
    It 'WSL instalado sem VirtualMachinePlatform fica ausente e ativa o recurso no Apply' {
        $script:Admin = $true
        Mock Invoke-Native { [pscustomobject]@{ Code = 0; Output = 'Versão do WSL: 2.6.0.0' } }
        Start-Run 'primary' 'Verify' -Only 'wsl' | Should -Be 2
        ($script:Out -join "`n") | Should -Match 'VirtualMachinePlatform'
        Start-Run 'primary' 'Apply' -Only 'wsl' | Out-Null
        ($script:Mutations -join "`n") | Should -Match 'dism\.exe /online /enable-feature /featurename:VirtualMachinePlatform'
    }
}
Describe '.wslconfig' {
    It 'aceita as chaves de rede na seção antiga e troca no lugar' {
        $t = "[wsl2]`r`nmemory=12GB`r`n# meu`r`n`r`n[experimental]`r`nnetworkingMode=nat`r`n"
        Get-IniValue $t @('wsl2', 'experimental') 'networkingMode' | Should -Be 'nat'
        Set-IniValue $t @('wsl2', 'experimental') 'networkingMode' 'mirrored' | Should -Be $t.Replace('nat', 'mirrored')
    }
    It 'cria seção e chave que faltam e preserva o resto' {
        Set-IniValue '' @('wsl2') 'memory' '8GB' | Should -Be "[wsl2]`r`nmemory=8GB`r`n"
        Set-IniValue "[a]`r`nx=1`r`n" @('wsl2') 'memory' '8GB' | Should -Be "[a]`r`nx=1`r`n`r`n[wsl2]`r`nmemory=8GB`r`n"
    }
}
Describe 'Perfil' {
    It 'os dois exemplos são válidos' { foreach ($k in 'primary', 'secondary') { { Read-SetupProfile "$RepoRoot/config/$k.example.json" "$RepoRoot/schema/profile.schema.json" } | Should -Not -Throw } }
    It 'mesmos casos dos outros validadores: <name>' -ForEach $profileCases {
        $f = New-TestProfile 'primary' { param($p) Edit-Case $p $case }
        $run = { Read-SetupProfile $f "$RepoRoot/schema/profile.schema.json" }
        if ($valid) { $run | Should -Not -Throw } else { $run | Should -Throw '*Perfil inválido*' }
    }
    It 'campo com outra caixa: aceita e avisa onde está; o setup do Linux e a CLI o recusam' {
        $script:LogFile = $null
        $f = New-TestProfile 'primary' { param($p)
            $p.git.PSObject.Properties.Remove('email'); $p.git | Add-Member Email 'ana@example.com'
            $area = $p.workspace.areas[0]; $name = $area.name; $area.PSObject.Properties.Remove('name'); $area | Add-Member Name $name
        }
        $out = @(Read-SetupProfile $f "$RepoRoot/schema/profile.schema.json" 6>&1)
        $out[-1].git.email | Should -Be 'ana@example.com'
        $text = @($out | Select-Object -SkipLast 1) -join "`n"
        $text | Should -Match 'perfil\.git\.Email: escreva email'; $text | Should -Match 'perfil\.workspace\.areas\[0\]\.Name: escreva name'
        @($out).Count | Should -Be 3; $text | Should -Not -Match 'ana@'
    }
    It 'perfil com os nomes certos não gera aviso' {
        @(Read-SetupProfile (New-TestProfile 'primary' { }) "$RepoRoot/schema/profile.schema.json" 6>&1).Count | Should -Be 1
    }
    It 'recusa: <Why>' -ForEach @(
        @{ Why = 'sem a seção wsl, que só o Linux dispensa'; Edit = { param($p) $p.PSObject.Properties.Remove('wsl') } }
    ) { $f = New-TestProfile 'primary' $Edit; { Read-SetupProfile $f "$RepoRoot/schema/profile.schema.json" } | Should -Throw '*Perfil inválido*' }
}
Describe 'Saída do setup do Ubuntu' {
    BeforeAll {
        # No lugar do programa do Windows
        function wsl.exe { '[ausente]   gh            ' + 'x' * 300; '[ok]        git           '; $global:LASTEXITCODE = 2 }
        $script:P = [pscustomobject]@{ wsl = [pscustomobject]@{ distro = 'Ubuntu' } }; $script:Root = 'C:\s'; $script:ProfileFile = 'C:\p.json'
        $script:LinuxOnly = @(); $script:LinuxOverwrite = @()
        Mock ConvertTo-LinuxPath { '/x' }
        Mock Write-Host { $script:Shown += @("$Object") }
    }
    BeforeEach { $script:Shown = @() }
    It '<Flag> mostrando=<Show>: guarda a lista e não quebra linha longa' -ForEach @(
        @{ Flag = '--verify'; Show = $false; Count = 0 }, @{ Flag = '--verify'; Show = $true; Count = 2 }, @{ Flag = '--dry-run'; Show = $true; Count = 2 }
    ) {
        $r = Invoke-LinuxSetup $Flag -Show:$Show
        $r.Code | Should -Be 2; $r.Output | Should -Match 'x{300}'; $script:Shown.Count | Should -Be $Count
        Get-LinuxPending $r.Output | Should -Match '^1 pendência no Ubuntu: gh \(x{300}\)$'
    }
}
