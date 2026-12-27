# Laço principal: check -> apply -> check de novo.

function Confirm-Overwrite {
    param([string]$Name, [string[]]$Allowed)
    if ($Allowed -contains $Name) { return $true }
    if ($script:Mode -ne 'Apply' -or [Console]::IsInputRedirected) { return $false }
    (Read-Host '    Trocar a configuração atual (com backup)? [s/N]') -eq 's'
}

function Invoke-Setup {
    param([string]$Mode, [string[]]$Only, [string[]]$Overwrite)
    $script:Mode = $Mode
    # Com "powershell -File", "a,b" chega como um texto só
    $Only = @($Only | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
    $Overwrite = @($Overwrite | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
    $names = @($script:Components | ForEach-Object { $_.Name })
    # Nomes que não são do Windows seguem para o components/linux/setup.sh, que os valida
    $script:LinuxOnly = @($Only | Where-Object { $names -notcontains $_ })
    $script:LinuxOverwrite = @($Overwrite | Where-Object { $names -notcontains $_ })
    foreach ($n in $script:LinuxOnly + $script:LinuxOverwrite) { if ($n -notmatch '^[a-z][a-z-]*$') { throw "Componente desconhecido: $n" } }

    $admin = Test-Admin
    $secondary = $script:P.mode -eq 'secondary'
    if ($script:P.windowsUser -ne $env:USERNAME) {
        $text = "O perfil é da conta '$($script:P.windowsUser)', mas você está em '$env:USERNAME'."
        if ($Mode -eq 'Apply') { throw "$text Nada foi alterado." }
        Write-Line "Aviso: $text O modo -Apply vai recusar." 'Yellow'
    }
    if ($secondary -and $admin -and $Mode -eq 'Apply') { throw 'Conta secundária: rode sem administrador. Este modo nunca altera a máquina.' }
    if ($Mode -eq 'Apply') {
        $base = Join-Path $env:LOCALAPPDATA 'setup-dev-ia'
        $stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
        [void](New-Item -ItemType Directory -Path (Join-Path $base 'logs') -Force)
        $script:LogFile = Join-Path $base "logs\$stamp.log"
        $script:BackupDir = Join-Path $base "backups\$stamp"
    }

    $changed = 0; $pending = 0; $failed = 0; $needAdmin = @()
    Write-Line "Windows | perfil $($script:P.mode) | modo $Mode | $(if ($admin) { 'administrador' } else { 'usuário' })" 'Cyan'
    foreach ($c in $script:Components) {
        if ($Only -and $Only -notcontains $c.Name -and -not ($c.Name -eq 'linux' -and $script:LinuxOnly)) { continue }
        # Janela de administrador só cuida da máquina: a conta elevada pode ser outra
        if ($admin -and $c.Scope -eq 'User') { continue }
        try {
            $s = & $c.Check
            $color = switch ($s.State) { 'ok' { 'Green' } 'ausente' { 'Yellow' } default { 'Magenta' } }
            Write-Line ('{0,-13} {1,-14} {2}' -f "[$($s.State)]", $c.Name, $s.Detail) $color
            if ($s.State -eq 'ok') { continue }
            if ($c.Scope -eq 'Machine' -and -not $admin) {
                $needAdmin += $c.Name; $pending++
                if ($Mode -eq 'DryRun' -and -not $secondary) { & $c.Apply }
                continue
            }
            if ($Mode -eq 'Verify') { $pending++; continue }
            if ($s.State -eq 'divergente' -and -not (Confirm-Overwrite $c.Name $Overwrite)) {
                Write-Line "    Mantido como está. Para trocar: -Overwrite $($c.Name)"; $pending++; continue
            }
            & $c.Apply
            if ($Mode -eq 'DryRun') { $pending++; continue }
            $s = & $c.Check
            if ($s.State -eq 'ok') { Write-Line "    Conferido: $($s.Detail)" 'Green'; $changed++ }
            else { Write-Line "    Pendente: $($s.Detail)" 'Yellow'; $pending++ }
        } catch {
            Write-Line "    ERRO em $($c.Name): $($_.Exception.Message)" 'Red'; $failed++
        }
    }
    if ($needAdmin) {
        $who = if ($secondary) { 'Peça à conta principal, com o perfil dela, em' } else { 'Rode você mesmo em' }
        Write-Line "$who um PowerShell de administrador:" 'Yellow'
        Write-Line "  powershell -NoProfile -ExecutionPolicy Bypass -File .\setup.ps1 -ProfilePath <perfil-principal.json> -Apply -Only $($needAdmin -join ',')"
    }
    Write-Line "Resumo: $changed alterado(s), $pending pendente(s), $failed com erro" 'Cyan'
    if ($script:LogFile) { Write-Line "Log: $script:LogFile" }
    if ($failed) { return 1 }
    if ($pending) { return 2 }
    0
}
