# Texto INI, como o do .wslconfig: lê e troca uma chave sem mexer no resto.

function Get-IniValue {
    param([string]$Text, [string[]]$Sections, [string]$Key)
    $current = ''
    foreach ($line in $Text -split '\r?\n') {
        if ($line -match '^\s*\[([^\]]+)\]') { $current = $Matches[1].Trim() }
        elseif ($Sections -contains $current -and $line -match "^\s*$([regex]::Escape($Key))\s*=\s*(.*?)\s*$") { return $Matches[1] }
    }
}
# Troca a chave onde ela estiver (em qualquer das seções aceitas) ou a cria na primeira.
function Set-IniValue {
    param([string]$Text, [string[]]$Sections, [string]$Key, [string]$Value)
    $lines = New-Object System.Collections.Generic.List[string]
    if ($Text.Trim()) { foreach ($l in $Text.TrimEnd() -split '\r?\n') { $lines.Add($l) } }
    $current = ''; $insert = -1
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i] -match '^\s*\[([^\]]+)\]') { $current = $Matches[1].Trim(); if ($current -eq $Sections[0] -and $insert -lt 0) { $insert = $i + 1 } }
        elseif ($Sections -contains $current -and $lines[$i] -match "^\s*$([regex]::Escape($Key))\s*=") {
            $lines[$i] = "$Key=$Value"; return ($lines -join "`r`n") + "`r`n"
        }
    }
    if ($insert -lt 0) { if ($lines.Count) { $lines.Add('') }; $lines.Add("[$($Sections[0])]"); $insert = $lines.Count }
    $lines.Insert($insert, "$Key=$Value")
    ($lines -join "`r`n") + "`r`n"
}
