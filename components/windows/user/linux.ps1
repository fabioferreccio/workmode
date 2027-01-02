# Tudo o que fica dentro do Ubuntu, pelo components/linux/setup.sh. Depende de: distro. Administrador: não.
# Caminho do Windows visto de dentro da distribuição.
function ConvertTo-LinuxPath {
    param([string]$Path)
    if ($Path -match '^\\\\wsl(\.localhost|\$)\\([^\\]+)(\\.*)$') {
        if ($Matches[2] -ne $script:P.wsl.distro) { throw "O projeto está dentro da distribuição $($Matches[2]), não da $($script:P.wsl.distro)" }
        return $Matches[3].Replace('\', '/')
    }
    if ($Path.StartsWith('\\')) { throw 'Copie o projeto para uma pasta local; caminhos de rede não funcionam no WSL.' }
    $r = Invoke-Native 'wsl.exe' @('-d', $script:P.wsl.distro, '--', 'wslpath', '-a', $Path.Replace('\', '/'))
    if ($r.Code -ne 0 -or -not $r.Output.Trim()) { throw "O WSL não encontrou $Path" }
    $r.Output.Trim()
}
function Invoke-LinuxSetup {
    param([string]$Flag, [switch]$Show)
    $list = @('-d', $script:P.wsl.distro, '--', 'bash', "$(ConvertTo-LinuxPath $script:Root)/components/linux/setup.sh", '--profile', (ConvertTo-LinuxPath $script:ProfileFile), $Flag)
    if ($script:LinuxOnly) { $list += '--only', ($script:LinuxOnly -join ',') }
    if ($script:LinuxOverwrite) { $list += '--overwrite', ($script:LinuxOverwrite -join ',') }
    if (-not $Show) { return Invoke-Native 'wsl.exe' $list }
    $ErrorActionPreference = 'Continue'
    if ($Flag -eq '--apply') {
        # Sem guardar a saída: senha do sudo e perguntas precisam do terminal
        & wsl.exe @list | Out-Host
        return [pscustomobject]@{ Code = $LASTEXITCODE; Output = '' }
    }
    # Write-Host, e não Out-Host, que quebra a linha longa na largura da janela
    $lines = & wsl.exe @list | ForEach-Object { Write-Host $_; $_ }
    [pscustomobject]@{ Code = $LASTEXITCODE; Output = $lines -join "`n" }
}
# O que falta ou difere dentro do Ubuntu, com o motivo que o setup.sh deu. Ele nunca escreve nome nem e-mail.
function Get-LinuxPending {
    param([string]$Text)
    $items = @([regex]::Matches($Text, '(?m)^\[(?:ausente|divergente)\] +(\S+)[ \t]*([^\r\n]*)') | ForEach-Object {
        $reason = $_.Groups[2].Value.Trim()
        if ($reason) { "$($_.Groups[1].Value) ($reason)" } else { $_.Groups[1].Value }
    })
    if (-not $items) { return 'há pendências no Ubuntu; rode com -Verify -Only linux para ver quais' }
    "$($items.Count) $(if ($items.Count -eq 1) { 'pendência' } else { 'pendências' }) no Ubuntu: $($items -join '; ')"
}
Register-Component -Name 'linux' -Scope User -Check {
    if (-not (Test-Distro)) { return New-State ausente 'depende da distribuição' }
    $r = Invoke-LinuxSetup '--verify' -Show:($script:Mode -eq 'Verify')
    switch ($r.Code) {
        0 { New-State ok 'todos os componentes do WSL' }
        2 { New-State ausente (Get-LinuxPending $r.Output) }
        default { throw 'a verificação no WSL falhou; rode com -Verify -Only linux para ver o motivo' }
    }
} -Apply {
    if (-not (Test-Distro)) { Write-Line '    Aguardando a distribuição'; return }
    if ($script:Mode -eq 'Apply') {
        Invoke-Change 'rodar components/linux/setup.sh --apply' { if ((Invoke-LinuxSetup '--apply' -Show).Code -eq 1) { throw 'houve erro no WSL; veja acima' } }
    } else { [void](Invoke-LinuxSetup '--dry-run' -Show) }
}
