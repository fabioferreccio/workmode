Register-Component -Name 'wsl' -Scope Machine -Check {
    $r = Invoke-Native 'wsl.exe' @('--version')
    $line = @($r.Output -split '\r?\n' | Where-Object { $_ -match '\d' })
    Get-VersionState 'wsl' $(if ($r.Code -eq 0 -and $line) { [regex]::Match($line[0], '\d+(\.\d+)+').Value } else { '' })
} -Apply {
    Invoke-Change 'ativar ou atualizar o WSL, sem instalar distribuição' {
        if ((Invoke-Native 'wsl.exe' @('--version')).Code -eq 0) { Invoke-Checked 'wsl.exe' @('--update') }
        else { Invoke-Checked 'wsl.exe' @('--install', '--no-distribution') }
    }
    Write-Line '    Se for a primeira instalação, REINICIE o Windows e rode o setup de novo.' 'Yellow'
}
