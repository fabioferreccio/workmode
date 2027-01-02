# WSL 2 e o recurso do Windows de que ele precisa. Depende de: nada. Administrador: sim.
function Test-VirtualMachinePlatform {
    $f = Get-CimInstance Win32_OptionalFeature -Filter "Name='VirtualMachinePlatform'" -ErrorAction SilentlyContinue
    [bool]($f -and $f.InstallState -eq 1)
}
Register-Component -Name 'wsl' -Scope Machine -Check {
    $r = Invoke-Native 'wsl.exe' @('--version')
    $line = @($r.Output -split '\r?\n' | Where-Object { $_ -match '\d' })
    $ver = if ($r.Code -eq 0 -and $line) { [regex]::Match($line[0], '\d+(\.\d+)+').Value } else { '' }
    $st = Get-VersionState 'wsl' $ver
    if ($st.State -eq 'ok' -and -not (Test-VirtualMachinePlatform)) { return New-State ausente 'falta ativar o recurso VirtualMachinePlatform' }
    $st
} -Apply {
    if (-not (Test-VirtualMachinePlatform)) {
        Invoke-Change 'ativar o recurso VirtualMachinePlatform' {
            Invoke-Checked 'dism.exe' @('/online', '/enable-feature', '/featurename:VirtualMachinePlatform', '/all', '/norestart')
        }
    }
    Invoke-Change 'ativar ou atualizar o WSL, sem instalar distribuição' {
        if ((Invoke-Native 'wsl.exe' @('--version')).Code -eq 0) { Invoke-Checked 'wsl.exe' @('--update') }
        else { Invoke-Checked 'wsl.exe' @('--install', '--no-distribution') }
    }
    Write-Line '    Se for a primeira instalação, REINICIE o Windows e rode o setup de novo.' 'Yellow'
}
