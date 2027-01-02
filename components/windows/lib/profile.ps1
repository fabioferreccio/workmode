# O perfil: leitura e conferência pelo esquema.

function Get-Prop { param($Object, [string]$Name) $p = $Object.PSObject.Properties[$Name]; if ($p) { , $p.Value } }

# Subconjunto de JSON Schema usado em schema/profile.schema.json (o mesmo de components/linux/lib/profile.py).
function Test-Schema {
    param($Value, $Schema, [string]$Path = 'perfil')
    $isObject = $Value -is [Management.Automation.PSCustomObject]
    $isArray = $Value -is [array]
    $isInt = $Value -is [int] -or $Value -is [long]
    $kind = Get-Prop $Schema 'type'
    $valid = switch ($kind) {
        'object' { $isObject } 'array' { $isArray } 'string' { $Value -is [string] -or $Value -is [datetime] }
        'boolean' { $Value -is [bool] } 'integer' { $isInt } default { $true }
    }
    if (-not $valid) { return "${Path}: esperado $kind" }
    $enum = Get-Prop $Schema 'enum'
    if ($enum -and $enum -cnotcontains $Value) { "${Path}: use um destes valores: $($enum -join ', ')" }
    $pattern = Get-Prop $Schema 'pattern'
    if ($pattern -and $Value -cnotmatch ($pattern -replace '\$$', '\z')) { "${Path}: formato inválido" }
    if ($isInt) {
        $min = Get-Prop $Schema 'minimum'; $max = Get-Prop $Schema 'maximum'
        if (($null -ne $min -and $Value -lt $min) -or ($null -ne $max -and $Value -gt $max)) { "${Path}: fora do intervalo permitido" }
    }
    if ($isObject) {
        $props = Get-Prop $Schema 'properties'; $extra = Get-Prop $Schema 'additionalProperties'
        foreach ($k in (Get-Prop $Schema 'required')) { if (-not $Value.PSObject.Properties[$k]) { "$Path.${k}: campo obrigatório ausente" } }
        $names = Get-Prop $Schema 'propertyNames'
        foreach ($p in $Value.PSObject.Properties) {
            if ($names -and $p.Name -cnotmatch $names.pattern) { "$Path.$($p.Name): nome não permitido" }
            $sub = if ($props) { Get-Prop $props $p.Name }
            if ($sub) { Test-Schema $p.Value $sub "$Path.$($p.Name)" }
            elseif ($extra -is [bool] -and -not $extra) { "$Path.$($p.Name): campo desconhecido" }
            elseif ($extra -is [Management.Automation.PSCustomObject]) { Test-Schema $p.Value $extra "$Path.$($p.Name)" }
        }
    }
    if ($isArray) {
        $minItems = Get-Prop $Schema 'minItems'
        if ($minItems -and $Value.Count -lt $minItems) { "${Path}: lista vazia" }
        $items = Get-Prop $Schema 'items'
        for ($i = 0; $i -lt $Value.Count; $i++) { Test-Schema $Value[$i] $items "$Path[$i]" }
    }
}
# O PowerShell não diferencia maiúsculas no nome de um campo; o setup do Linux e o Workmode diferenciam.
function Get-CaseWarning {
    param($Value, $Schema, [string]$Path = 'perfil')
    if ($Value -is [Management.Automation.PSCustomObject]) {
        $props = Get-Prop $Schema 'properties'
        foreach ($p in $Value.PSObject.Properties) {
            $known = if ($props) { $props.PSObject.Properties[$p.Name] }
            if (-not $known) { continue }
            if ($known.Name -cne $p.Name) { "$Path.$($p.Name): escreva $($known.Name)" }
            Get-CaseWarning $p.Value $known.Value "$Path.$($p.Name)"
        }
    }
    if ($Value -is [array]) { for ($i = 0; $i -lt $Value.Count; $i++) { Get-CaseWarning $Value[$i] (Get-Prop $Schema 'items') "$Path[$i]" } }
}
function Read-Json { param([string]$Path) [IO.File]::ReadAllText($Path) | ConvertFrom-Json }
function Read-SetupProfile {
    param([string]$Path, [string]$SchemaPath)
    try { $data = Read-Json $Path } catch { throw "Perfil ilegível: $Path ($($_.Exception.Message))" }
    $schema = Read-Json $SchemaPath
    $errors = @(Test-Schema $data $schema)
    # O formato aceita um perfil sem ela para o Linux nativo; este setup é do Windows
    if (-not $errors -and -not $data.PSObject.Properties['wsl']) { $errors = @('perfil.wsl: campo obrigatório no Windows') }
    if (-not $errors -and $data.mode -eq 'secondary' -and $data.ollama.port -eq 11434) {
        $errors = @('perfil.ollama.port: a conta secundária não pode usar a 11434, que é da principal')
    }
    if ($errors) { throw "Perfil inválido:`n$($errors -join "`n")" }
    foreach ($text in Get-CaseWarning $data $schema) { Write-Line "Aviso: $text. Aqui funciona, mas o setup do Linux e o Workmode recusam este perfil." 'Yellow' }
    $data
}
