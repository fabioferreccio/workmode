# Variáveis OLLAMA_* desta conta. Depende de: nada. Administrador: não.
function Get-OllamaWanted {
    $want = [ordered]@{}
    foreach ($p in $script:P.ollama.env.PSObject.Properties) { $want[$p.Name] = $p.Value }
    if ($script:P.ollama.port -ne 11434) { $want['OLLAMA_HOST'] = "127.0.0.1:$($script:P.ollama.port)" }
    # Sem isto, o Ollama tenta limpar a pasta de modelos ao abrir e falha, porque aqui ela é só leitura
    if ($script:P.mode -eq 'secondary') { $want['OLLAMA_NOPRUNE'] = '1' }
    $want
}
Register-Component -Name 'ollama-env' -Scope User -Check {
    $absent = @(); $other = @(); $want = Get-OllamaWanted
    foreach ($k in $want.Keys) {
        $now = Get-EnvVar $k 'User'
        if (-not $now) { $absent += $k } elseif ($now -ne $want[$k]) { $other += "$k=$now (perfil: $($want[$k]))" }
    }
    $extra = @(Get-EnvNames 'User' | Where-Object { $_ -like 'OLLAMA_*' -and -not $want.Contains($_) } | Sort-Object)
    $note = if ($extra) { "fora do perfil, mantidas: $($extra -join ', ')" } else { '' }
    if ($other) { return New-State divergente ($other -join ', ') }
    if ($absent) { return New-State ausente "faltam: $($absent -join ', ')" }
    New-State ok $note
} -Apply {
    $want = Get-OllamaWanted
    foreach ($k in $want.Keys) {
        if ((Get-EnvVar $k 'User') -ne $want[$k]) { Invoke-Change "definir $k=$($want[$k]) nesta conta" { Set-EnvVar $k $want[$k] 'User' } }
    }
    Write-Line '    Para valer: saia do Ollama pela bandeja e abra-o de novo' 'Yellow'
}
