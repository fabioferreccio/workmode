# Baixar e conferir

> **Ainda não há versão com executável para baixar.** A `v0.1.0` traz só o código do setup. Este guia vale a partir da primeira
> versão com arquivos.

## 1. Baixar
Na página de [versões](https://github.com/fabioferreccio/workmode/releases), baixe para a mesma pasta o arquivo do seu sistema
e o `SHA256SUMS`. Use só essa página: não aceite o arquivo por mensagem ou por outro site.

| Arquivo | Para |
|---|---|
| `workmode-X.Y.Z-windows-x64-setup.exe` | Windows 11: instala a bandeja e a CLI na sua conta, sem administrador |
| `workmode-X.Y.Z-windows-x64.zip` | Windows 11: só a CLI, sem instalar |

## 2. Conferir se o arquivo está inteiro
No PowerShell, na pasta do download. Na primeira linha, ponha o nome exato do arquivo que você baixou: troque `X.Y.Z` pela versão e,
se for o instalador, `.zip` por `-setup.exe`:

```powershell
$arquivo = 'workmode-X.Y.Z-windows-x64.zip'
$certo = (Select-String -Path SHA256SUMS -Pattern $arquivo -SimpleMatch).Line.Split(' ')[0]
(Get-FileHash $arquivo).Hash -eq $certo
```

`True`: pode seguir. `False`: apague e baixe de novo.

## 3. Conferir de onde ele veio
Com a [CLI do GitHub](https://cli.github.com) instalada e conectada à sua conta:

```powershell
gh attestation verify $arquivo --repo fabioferreccio/workmode
```

Mostra que o arquivo foi gerado por este repositório, no GitHub, e não na máquina de alguém. **Não** diz que o programa é livre de
defeitos.

## 4. Abrir no Windows
O Workmode não tem assinatura paga, então o Windows avisa que não reconhece o aplicativo. Se as duas conferências acima passaram,
escolha **Mais informações → Executar assim mesmo**. Se alguma falhou, não abra.

Depois, veja [usar a bandeja](usar-a-bandeja.md) ou [usar a CLI](usar-a-cli.md). O instalador já deixa o comando `workmode`
pronto em um terminal novo.

## Atualizar e remover
- **Atualizar:** rode o instalador novo por cima. O perfil continua no lugar e o ambiente ligado não é desligado.
- Se o instalador oferecer **desinstalar antes de instalar** e você aceitar, marque de novo o **Abrir com o Windows** depois.
- **Remover:** **Configurações → Aplicativos → Workmode → Desinstalar**. Ficam a distro, os volumes, os modelos e o seu perfil. Se o
  ambiente estiver ligado, ele continua ligado: desligue antes, se quiser a memória de volta.
- A opção de **apagar os dados do aplicativo** remove só as preferências da bandeja, nunca o perfil nem a distro.
- Se aparecer que o Workmode está ligando, pausando ou desligando, espere terminar e escolha **Repetir**.
