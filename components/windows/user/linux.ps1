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
    if (-not $Show) { return (Invoke-Native 'wsl.exe' $list).Code }
    # Sem redirecionar: senha do sudo e perguntas precisam do terminal
    $ErrorActionPreference = 'Continue'
    & wsl.exe @list | Out-Host
    $LASTEXITCODE
}
Register-Component -Name 'linux' -Scope User -Check {
    if (-not (Test-Distro)) { return New-State ausente 'depende da distribuição' }
    switch (Invoke-LinuxSetup '--verify' -Show:($script:Mode -eq 'Verify')) {
        0 { New-State ok 'todos os componentes do WSL' }
        2 { New-State ausente 'há pendências no WSL' }
        default { throw 'a verificação no WSL falhou; rode com -Verify -Only linux para ver o motivo' }
    }
} -Apply {
    if (-not (Test-Distro)) { Write-Line '    Aguardando a distribuição'; return }
    if ($script:Mode -eq 'Apply') {
        Invoke-Change 'rodar components/linux/setup.sh --apply' { if ((Invoke-LinuxSetup '--apply' -Show) -eq 1) { throw 'houve erro no WSL; veja acima' } }
    } else { [void](Invoke-LinuxSetup '--dry-run' -Show) }
}
