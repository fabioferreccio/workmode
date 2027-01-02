# Ollama nesta conta. Depende de: ollama-env. Administrador: não.
Register-Component -Name 'ollama' -Scope User -Check {
    Get-VersionState 'ollama' (Get-AppVersion '^Ollama\b')
} -Apply {
    # A porta precisa valer antes da primeira abertura, que o instalador faz sozinho
    foreach ($k in (Get-OllamaWanted).Keys) { Set-Item "Env:$k" (Get-OllamaWanted)[$k] }
    $v = $script:P.versions.ollama.tested
    Invoke-Change "instalar Ollama $v nesta conta" { Install-Package 'Ollama.Ollama' $v }
}
