# Fase 0: VM temporária, do início à remoção

**Situação:** scripts testados só com simulação. Nenhum rodou ainda em um Hyper-V real; por isso, veja sempre a simulação
antes do `-Apply`.

| Passo | Onde | Muda o seu computador? |
|---|---|---|
| 1. Ativar o Hyper-V | Windows real, administrador | **Sim, e exige reinício** |
| 2. Criar a VM | Windows real, administrador | Sim: `C:\workmode-f0` e uma VM |
| 3. Fazer as provas | Dentro da VM | Não |
| 4. Remover tudo | Windows real, administrador | Sim: apaga o que o passo 2 criou e a ISO |

Precisa de 120 GB livres no `C:` e cerca de 9 GB de RAM livres com a VM ligada. Reserve um dia.

## Passo 1. Ativar o Hyper-V
**Combine o horário:** o reinício fecha tudo, inclusive o WSL, os contêineres e os agentes. Salve o trabalho antes.

Em um PowerShell de administrador:

```powershell
Enable-WindowsOptionalFeature -Online -FeatureName Microsoft-Hyper-V-All -All -NoRestart
```

Depois reinicie o Windows pelo Menu Iniciar.

## Passo 2. Criar a VM
**2.1 Copiar o roteiro para o Windows.** No terminal do WSL, na pasta do projeto:

```bash
mkdir -p /mnt/c/workmode-f0-roteiro/workmode
git archive main | tar -x -C /mnt/c/workmode-f0-roteiro/workmode
```

**2.2 Baixar a ISO.** Em <https://www.microsoft.com/software-download/windows11>, vá até a imagem de disco (ISO) para
dispositivos x64, escolha *Windows 11 (multi-edition)* e o idioma. É preciso ter licença do Windows para a VM. Alternativa para
testes: a [avaliação do Windows 11 Enterprise](https://www.microsoft.com/evalcenter/evaluate-windows-11-enterprise).

**2.3 Criar.** Em um PowerShell de administrador, troque o caminho da ISO:

```powershell
cd C:\workmode-f0-roteiro\workmode\tests\fase-0
$iso = 'C:\Users\voce\Downloads\Win11.iso'
powershell -NoProfile -ExecutionPolicy Bypass -File .\criar-vm.ps1 -IsoPath $iso          # só mostra
powershell -NoProfile -ExecutionPolicy Bypass -File .\criar-vm.ps1 -IsoPath $iso -Apply   # cria
```

Compare o SHA-256 mostrado com o da página de download.

**2.4 Instalar o Windows.**

```powershell
vmconnect localhost workmode-f0
```

1. Clique em *Iniciar* e aperte uma tecla quando a tela pedir, para iniciar pela ISO.
2. Escolha **Windows 11 Pro** (ou Enterprise). A edição Home não serve.
3. Crie uma conta **local com senha**: *Configurar para trabalho ou escola* > *Opções de entrada* > *Ingressar no domínio*.
   Os nomes podem mudar conforme a versão. Não use a sua conta Microsoft.
4. Instale as atualizações do Windows e desligue a VM pelo Menu Iniciar dela.

**2.5 Criar o ponto `limpa`**, com a VM desligada:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\criar-ponto.ps1 -Ponto limpa -Apply
```

**2.6 Levar o projeto para a VM.** Ligue a VM, entre na conta e, no PowerShell de administrador do Windows real, informe o
usuário e a senha **da VM**:

```powershell
$s = New-PSSession -VMName workmode-f0 -Credential (Get-Credential)
Invoke-Command -Session $s { New-Item -ItemType Directory C:\fase0 }
Copy-Item C:\workmode-f0-roteiro\workmode C:\fase0 -Recurse -ToSession $s
Remove-PSSession $s
```

## Passo 3. Fazer as provas, dentro da VM
Os critérios estão no [checklist](../planos/fase-0-checklist.md). As evidências ficam em `C:\fase0\evidencias`.

> `provas.ps1` se recusa a carregar fora de uma VM do Hyper-V, porque várias provas desligam o WSL. Os comandos `wsl` digitados
> à mão não têm essa proteção: confira se você está na janela da VM.

Em **cada** janela nova do PowerShell, comece por:

```powershell
Set-ExecutionPolicy -Scope Process Bypass -Force
cd C:\fase0\workmode\tests\fase-0
. .\provas.ps1
```

### Instalação
```powershell
Save-Ambiente
$perfil = New-PerfilVm primary                      # sem GPU, WSL com 4 GB, conta secundária "secundaria"
# I6: um .wslconfig com uma linha que não é do perfil
Set-Content "$env:USERPROFILE\.wslconfig" "[wsl2]`r`nmemory=2GB`r`n[experimental]`r`nhostAddressLoopback=true"
# I1: conferir e simular não mudam nada
Invoke-SetupDaVm Verify $perfil I1
Invoke-SetupDaVm DryRun $perfil I1
```

**I2.** Em um PowerShell de **administrador** da VM, depois das três linhas iniciais:

```powershell
Invoke-SetupDaVm Apply C:\fase0\workmode\config\primary.json I2
```

Reinicie a VM. Em um PowerShell **normal**, depois das três linhas iniciais:

```powershell
$perfil = 'C:\fase0\workmode\config\primary.json'
Invoke-SetupDaVm Apply $perfil I3     # repita, fazendo o que ele pedir, até 0 pendências
Invoke-SetupDaVm Apply $perfil I4     # deve mostrar "0 alterado(s)"
# I6: a linha extra continua e há backup
Get-Content "$env:USERPROFILE\.wslconfig"; Get-ChildItem "$env:LOCALAPPDATA\setup-dev-ia\backups" -Recurse -Filter .wslconfig
# I7: não deve mostrar nada
Select-String -Path "$env:LOCALAPPDATA\setup-dev-ia\logs\*" -SimpleMatch 'Pessoa Ficticia', 'ficticia@example.com'
Copy-Item "$env:LOCALAPPDATA\setup-dev-ia\logs" C:\fase0\evidencias\logs-principal -Recurse
```

**I5.** Entre na conta `secundaria`, com as três linhas iniciais:

```powershell
$perfil = New-PerfilVm secondary
Invoke-SetupDaVm Apply $perfil I5
[Environment]::GetEnvironmentVariable('OLLAMA_HOST', 'User')     # esperado: 127.0.0.1:11435
```

Anote cada resultado, por exemplo: `Save-Prova I4 passou '0 alterados'`. Os valores são `passou`, `falhou` e `registrada`.

Desligue a VM e, **no Windows real**, crie o segundo ponto:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\criar-ponto.ps1 -Ponto instalada -Apply
```

### Ciclo
Na conta principal da VM. Antes de tudo: `wsl --install Debian --name outra --no-launch`.

| # | Comandos | Depois |
|---|---|---|
| P1 | `wsl --shutdown; Wait-VmParada; 1..5 \| % { Save-Medida P1; wsl --list --verbose }` | Passa se `VmResidenteMB` ficar em 0 |
| P2 | `Invoke-Carga Ubuntu subir`; feche os outros terminais; `0..5 \| % { Save-Medida P2; Start-Sleep 60 }` | Veja em `Distros` quando a `Ubuntu` some |
| P2b | `Start-Process wsl -WindowStyle Hidden -ArgumentList '-d Ubuntu --exec sleep infinity'` e repita P2; depois `wsl -d Ubuntu --exec docker ps` | Passa se o contêiner seguir ativo |
| P3 | Repita o `Start-Process` de P2b, também com `-d outra`; `wsl --terminate Ubuntu; Start-Sleep 90; Save-Medida P3` | Passa se `Distros` mostrar só `outra` e a VM seguir ligada |
| P4 | `wsl --terminate outra; Wait-VmParada` | Anote os segundos |
| P5 | `Invoke-Carga Ubuntu subir; Invoke-Carga Ubuntu gravar; Invoke-Carga Ubuntu parar; wsl --terminate Ubuntu; Wait-VmParada; Invoke-Carga Ubuntu conferir` | Passa com `integridade=ok recuperacao=0` e `linhas` igual ou maior |
| P6 | `Invoke-Carga Ubuntu gravar; wsl --terminate Ubuntu; Wait-VmParada; Invoke-Carga Ubuntu conferir` | Anote o resultado |
| P7 | Ligue o WSL nas duas contas (*Trocar usuário*); na principal, `wsl --terminate Ubuntu; Start-Sleep 90; Get-Process vmmemWSL` | Anote quantos processos restam |
| P8 | Abra um terminal e um editor na `Ubuntu`, com texto não salvo; `wsl --terminate Ubuntu` | Anote o que fechou e o que se perdeu |

Registre cada uma com `Save-Prova`. Ao terminar, encerre a sessão da conta secundária.

### Meta de RAM
Com a VM do Windows sem outros programas abertos:

```powershell
wsl --shutdown
Save-Variacao                  # cerca de 15 min
Invoke-Ciclos Ubuntu 10        # de 1 h a 1 h 30
Get-ResultadoCiclos            # passa se todos tiverem Passou = True
```

## Passo 4. Guardar as evidências e remover tudo
**4.1 Copiar as evidências**, com a VM ligada, em um PowerShell de administrador do Windows real:

```powershell
$s = New-PSSession -VMName workmode-f0 -Credential (Get-Credential)
Copy-Item C:\fase0\evidencias C:\workmode-f0-roteiro -Recurse -FromSession $s
Remove-PSSession $s
Get-ChildItem C:\workmode-f0-roteiro\evidencias
```

**4.2 Remover.** Veja a lista antes; o `-Apply` pede que você digite o nome da VM:

```powershell
cd C:\workmode-f0-roteiro\workmode\tests\fase-0
powershell -NoProfile -ExecutionPolicy Bypass -File .\remover-vm.ps1          # só mostra
powershell -NoProfile -ExecutionPolicy Bypass -File .\remover-vm.ps1 -Apply   # apaga, sem volta
```

| O script apaga | Só se |
|---|---|
| A VM `workmode-f0` e seus pontos | Tiver a marca gravada na criação e nenhum disco fora de `C:\workmode-f0\discos` |
| `C:\workmode-f0\discos\workmode-f0.vhdx` | For esse caminho exato |
| A ISO | For o mesmo arquivo da criação, conferido por SHA-256. Para ficar com ela: `-ManterIso` |
| `C:\workmode-f0` | Estiver vazia. Arquivo desconhecido é listado, nunca apagado |

Se algo não bater, ele para e explica. Se parar no meio, rode de novo. O espaço antes e depois fica em
`C:\workmode-f0-roteiro\evidencias\espaco-c.txt`.

**4.3 Terminar.** Leve as evidências para o projeto, em `docs/planos/fase-0-resultados.md`, sem nomes nem e-mails. Depois apague
`C:\workmode-f0-roteiro` pelo Explorador de Arquivos.

**4.4 Desativar o Hyper-V, se quiser.** Também exige reinício. O WSL não depende deste recurso, e sim da *Plataforma de Máquina
Virtual*, que **não** deve ser desativada:

```powershell
Disable-WindowsOptionalFeature -Online -FeatureName Microsoft-Hyper-V-All -NoRestart
Get-WindowsOptionalFeature -Online -FeatureName VirtualMachinePlatform   # deve continuar Enabled
```

**O que fica:** o TPM virtual pode deixar um certificado local do Hyper-V no Windows. Ele não ocupa espaço relevante, e o script
não mexe nele, porque outras VMs podem usá-lo.
