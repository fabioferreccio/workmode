# Modelos do perfil. Depende de: ollama. Administrador: não.
function Get-OllamaTags {
    try { (Invoke-RestMethod -Uri "http://127.0.0.1:$($script:P.ollama.port)/api/tags" -TimeoutSec 5).models } catch { $null }
}
Register-Component -Name 'ollama-models' -Scope User -Check {
    $tags = Get-OllamaTags
    if ($null -eq $tags) { return New-State ausente "o Ollama não responde na porta $($script:P.ollama.port); abra-o pelo Menu Iniciar" }
    $absent = @(); $changed = @()
    foreach ($m in $script:P.ollama.models) {
        $found = @($tags | Where-Object { $_.name -eq $m.name })
        if (-not $found) { $absent += $m.name } elseif ($m.digest -and $found[0].digest -ne $m.digest) { $changed += $m.name }
    }
    if ($absent) { return New-State ausente "faltam: $($absent -join ', ')" }
    New-State ok $(if ($changed) { "conteúdo diferente do testado: $($changed -join ', ')" } else { "$($script:P.ollama.models.Count) modelos, iguais aos testados" })
} -Apply {
    $tags = Get-OllamaTags
    if ($script:P.mode -eq 'secondary') { Write-Line '    A pasta é só leitura nesta conta: peça à conta principal para baixar os modelos'; return }
    if ($null -eq $tags -and $script:Mode -eq 'Apply') { return }
    foreach ($m in $script:P.ollama.models) {
        if (@($tags | Where-Object { $_ -and $_.name -eq $m.name })) { continue }
        Invoke-Change "baixar o modelo $($m.name)" {
            $env:OLLAMA_HOST = "127.0.0.1:$($script:P.ollama.port)"
            Invoke-Checked (Join-Path $env:LOCALAPPDATA 'Programs\Ollama\ollama.exe') @('pull', $m.name)
        }
    }
}
