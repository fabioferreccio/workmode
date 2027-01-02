# Baixar e conferir

> Vale a partir da `v0.2.0`, a primeira com programas: a `v0.1.0` traz só o código do setup. Da `v0.2.0` à `v0.7.0`, todas são **pré-lançamentos**, ainda
> [sem prova em uso real](../decisoes/0017-pre-lancamento-antes-das-provas.md). Até lá, use em uma máquina de teste.

## 1. Baixar
Na página de [versões](https://github.com/fabioferreccio/workmode/releases), baixe para a mesma pasta o arquivo do seu sistema
e o `SHA256SUMS`. Use só essa página: não aceite o arquivo por mensagem ou por outro site.

| Arquivo | Para |
|---|---|
| `workmode-X.Y.Z-windows-x64-setup.exe` | Windows 11: instala a bandeja e a CLI na sua conta, sem administrador |
| `workmode-X.Y.Z-windows-x64.zip` | Windows 11: só a CLI e o setup, sem instalar. Extraia a pasta inteira |
| `workmode_X.Y.Z_amd64.deb` | Ubuntu 24.04 ou 26.04 de 64 bits, instalado direto na máquina: bandeja e CLI. Dentro do WSL, use o do Windows |

## 2. Conferir se o arquivo está inteiro
**No Windows**, no PowerShell, na pasta do download. Na primeira linha, ponha o nome exato do arquivo que você baixou: troque `X.Y.Z` pela versão e,
se for o instalador, `.zip` por `-setup.exe`:

```powershell
$arquivo = 'workmode-X.Y.Z-windows-x64.zip'
$certo = (Select-String -Path SHA256SUMS -Pattern $arquivo -SimpleMatch).Line.Split(' ')[0]
(Get-FileHash $arquivo).Hash -eq $certo
```

`True`: pode seguir. `False`: apague e baixe de novo.

**No Ubuntu**, em um terminal, na pasta do download:

```bash
sha256sum --check --ignore-missing SHA256SUMS
```

`SUCESSO` ou `OK` ao lado do nome do arquivo: pode seguir. Qualquer outra resposta: apague e baixe de novo.

## 3. Conferir de onde ele veio
Com a [CLI do GitHub](https://cli.github.com) instalada e conectada à sua conta:

```powershell
gh attestation verify $arquivo --repo fabioferreccio/workmode
```

No Ubuntu:

```bash
gh attestation verify workmode_X.Y.Z_amd64.deb --repo fabioferreccio/workmode
```

Mostra que o arquivo foi gerado por este repositório, no GitHub, e não na máquina de alguém. **Não** diz que o programa é livre de
defeitos.

## 4. Abrir no Windows
O Workmode não tem assinatura paga, então o Windows avisa que não reconhece o aplicativo. Se as duas conferências acima passaram,
escolha **Mais informações → Executar assim mesmo**. Se alguma falhou, não abra.

Depois, veja [usar a bandeja](usar-a-bandeja.md) ou [usar a CLI](usar-a-cli.md). O instalador já deixa o comando `workmode`
pronto em um terminal novo.

## 5. Instalar no Ubuntu
Na pasta do download, com o nome exato do arquivo:

```bash
sudo apt install ./workmode_X.Y.Z_amd64.deb
```

O `./` é necessário: sem ele, o `apt` procura na internet. O aviso de que o download foi feito "sem isolamento" (*unsandboxed*) é
normal para um arquivo local. Depois, abra o **Workmode** no menu de aplicativos ou use `workmode` em um terminal. Veja
[usar a bandeja](usar-a-bandeja.md#no-linux-nativo), inclusive se o ícone não aparecer, ou [usar a CLI](usar-a-cli.md).

O pacote não instala o Docker nem o Ollama e não dá à sua conta acesso ao Docker. Se faltar algo, o `workmode` diz o quê.
O `apt` instala junto o `curl`, usado só para [verificar atualizações](../referencia/cli.md#verificar-atualizações); sem ele, o resto funciona igual.

## Saber se há versão nova
Em **Configurações… → Geral → Verificar atualizações**, ou com `workmode check-update`, o Workmode consulta o GitHub na hora e diz se há uma versão mais nova
e o que mudou nela. Ele só avisa: baixar, conferir e instalar continuam com você. O GitHub vê o endereço IP de quem consulta, como qualquer site
([detalhes](../referencia/cli.md#verificar-atualizações)). Enquanto as versões forem pré-lançamentos, ative **Incluir pré-lançamentos**.

## Atualizar e remover no Ubuntu
- **Atualizar:** saia da bandeja, instale o `.deb` novo do mesmo jeito e abra de novo. O que está ligado continua ligado. Não há
  atualização automática: veja [se há versão nova](#saber-se-há-versão-nova).
- **Remover:** em **Configurações… → Geral**, desative **Abrir ao entrar na conta** e, se o Workmode controlava o Ollama, volte-o para **Iniciar com
  o sistema**. Saia da bandeja e rode `sudo apt remove workmode`. Ficam os contêineres, os volumes, os modelos, o perfil e a preferência da
  bandeja, em `~/.config/dev.workmode.bandeja`. Se o ambiente estiver ligado, ele continua ligado: desligue antes, se quiser a memória de volta.

## Atualizar e remover no Windows
- **Atualizar:** rode o instalador novo por cima. O perfil continua no lugar e o ambiente ligado não é desligado.
  Não há atualização automática: veja [se há versão nova](#saber-se-há-versão-nova).
- Se o instalador oferecer **desinstalar antes de instalar**, tanto faz aceitar: o **Abrir com o Windows** continua como estava. Até a 0.6.0, a
  atualização podia desativá-lo; se foi o seu caso, ative-o uma vez em **Configurações… → Geral**.
- **Remover:** se o Workmode controlava o Ollama, volte-o antes para **Iniciar com o Windows**, em **Configurações… → Geral**. Depois, no Windows, vá em
  **Configurações → Aplicativos → Workmode → Desinstalar**. Ficam a distro, os volumes, os modelos e o seu perfil. Se o
  ambiente estiver ligado, ele continua ligado: desligue antes, se quiser a memória de volta.
- A opção de **apagar os dados do aplicativo** remove só as preferências da bandeja, nunca o perfil nem a distro.
- Se aparecer que o Workmode está ligando, pausando ou desligando, espere terminar e escolha **Repetir**.
