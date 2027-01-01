# O que o instalador faz fora do NSIS. O registro de verdade só é testado no Windows, por packaging/testar-instalador.ps1.
BeforeAll { . "$PSScriptRoot/../../app/instalador/instalacao.ps1" }

Describe 'PATH da conta' {
    It 'inclui no fim, uma vez só, e preserva o resto sem expandir' {
        $before = '%USERPROFILE%\bin;C:\Outro Programa'
        $once = Get-NewPath $before 'C:\W' $true
        $once | Should -Be "$before;C:\W"
        Get-NewPath $once 'c:\w\' $true | Should -Be "$before;c:\w\"
    }
    It 'tira só a pasta do Workmode' {
        Get-NewPath 'C:\W2;C:\W\;D:\W' 'C:\W' $false | Should -Be 'C:\W2;D:\W'
        Get-NewPath 'C:\W' 'C:\W' $false | Should -Be ''
        Get-NewPath '' 'C:\W' $true | Should -Be 'C:\W'
        Get-NewPath 'C:\A;' 'C:\W' $true | Should -Be 'C:\A;C:\W' -Because 'o PATH padrão termina em ponto e vírgula'
    }
    It 'não corta um PATH longo' {
        $long = (1..400 | ForEach-Object { "C:\Programas\Pasta$_" }) -join ';'
        Get-NewPath $long 'C:\W' $true | Should -Be "$long;C:\W"
    }
}

Describe 'operação em andamento' {
    It 'livre sem o arquivo ou com ele solto; ocupado enquanto outro programa o prende' {
        $lock = Join-Path $TestDrive 'operacao.lock'
        Test-Busy $lock | Should -BeFalse
        New-Item $lock | Out-Null
        Test-Busy $lock | Should -BeFalse
        $ready = Join-Path $TestDrive 'preso'
        $other = Start-Process (Get-Process -Id $PID).Path -PassThru -ArgumentList '-NoProfile', '-Command',
            "`$f=[IO.File]::Open('$lock','Open','ReadWrite','ReadWrite'); `$f.Lock(0,1); New-Item '$ready'; Start-Sleep 60"
        try {
            for ($i = 0; $i -lt 300 -and -not (Test-Path $ready); $i++) { Start-Sleep -Milliseconds 100 }
            Test-Path $ready | Should -BeTrue
            Test-Busy $lock | Should -BeTrue
        }
        finally { $other.Kill(); $other.WaitForExit() }
        Test-Busy $lock | Should -BeFalse
    }
}
