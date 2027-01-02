# Distribuição do perfil no WSL desta conta. Depende de: wsl. Administrador: não.
function Test-Distro {
    $r = Invoke-Native 'wsl.exe' @('--list', '--quiet')
    $r.Code -eq 0 -and @($r.Output -split '\r?\n' | ForEach-Object { $_.Trim() }) -contains $script:P.wsl.distro
}
Register-Component -Name 'distro' -Scope User -Check {
    if (Test-Distro) { New-State ok $script:P.wsl.distro } else { New-State ausente "falta a distribuição $($script:P.wsl.distro) nesta conta" }
} -Apply {
    Invoke-Change "instalar $($script:P.wsl.distro) no WSL desta conta" { Invoke-Checked 'wsl.exe' @('--install', '-d', $script:P.wsl.distro, '--no-launch') }
    Write-Line "    Abra '$($script:P.wsl.distro)' no Menu Iniciar, crie seu usuário do Linux e rode o setup de novo" 'Yellow'
}
