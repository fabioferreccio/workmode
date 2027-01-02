# Instalar

Leia também os [passos manuais](passos-manuais.md), com o que nenhum script consegue fazer por você. Para editar o
perfil, veja [perfil e componentes](../referencia/perfil-e-componentes.md).

## O caminho curto
Pelo ícone do Workmode, sem usar comandos no terminal: [Preparar este computador…](usar-a-bandeja.md#3-preparar-o-computador).

Pelo terminal, com o Workmode [instalado](baixar-e-conferir.md), abra um terminal novo, **sem** ser de administrador:

```powershell
workmode init              # cria o perfil, por perguntas
workmode setup --dry-run   # só mostra o que falta
workmode setup             # mostra o que falta, pergunta, instala e liga. Sem perfil, começa pelas perguntas
```

1. **Responda às perguntas.** Enter aceita o que está entre colchetes. O perfil fica em `%USERPROFILE%\.workmode\perfil.json`.
2. **Confira a lista.** O que já está certo fica como está. O que existe diferente só muda se você disser sim.
3. **Autorize a etapa de administrador** quando o Windows pedir. Se nada aparecer, clique no escudo que pisca na barra de tarefas.
4. **Reinicie pelo Menu Iniciar**, se a preparação pedir. Ao entrar de novo na mesma conta, ela continua: confirme outra vez.
5. **Crie o seu usuário do Ubuntu** na janela que se abre e feche-a. Depois, digite as senhas que forem pedidas.

No fim, o ambiente está ligado. Se parar no meio, leia o motivo, resolva e rode de novo: o que já foi feito não é refeito, e nada fica
agendado. Detalhes e opções: [referência](../referencia/cli.md#preparar-o-computador).

No Linux nativo, os mesmos comandos criam o perfil e conferem Docker, Ollama e a extensão do GNOME, **sem instalar nada**.

> **Ainda sem prova em uso real.** Instalar de verdade no Windows, a etapa de administrador, o reinício com retomada e criar o
> usuário do Ubuntu só foram testados com simulações. Até as [provas](../planos/fase-4-lancamentos-e-instalador-windows.md#provas-na-vm), use em uma máquina de teste.

As seções abaixo são o mesmo processo à mão, pelo `setup.ps1`.

## Modos

| Modo | O que faz |
|---|---|
| `-Verify` (padrão) | Mostra o estado de cada componente |
| `-DryRun` | Mostra também o que seria feito, sem alterar nada |
| `-Apply` | Aplica o que falta e confere de novo |

| Estado | O que o `-Apply` faz |
|---|---|
| `ok` | Nada |
| `ausente` | Instala ou configura |
| `divergente` | Pergunta antes. Sem terminal, só troca com `-Overwrite <componente>` |

Use `-Only a,b` para escolher componentes. Saída: `0` tudo certo, `1` erro, `2` há pendências.

## Usuário principal

Em um PowerShell na pasta do projeto:

```powershell
copy config\primary.example.json config\primary.json
notepad config\primary.json      # windowsUser, git, workspace, machine.secondaryUsers

# 1. Simular
powershell -NoProfile -ExecutionPolicy Bypass -File .\setup.ps1 -ProfilePath config\primary.json -DryRun
# 2. Máquina: em um PowerShell de ADMINISTRADOR, com a sua conta
powershell -NoProfile -ExecutionPolicy Bypass -File .\setup.ps1 -ProfilePath config\primary.json -Apply
# 3. Sua conta e o WSL: em um PowerShell normal
powershell -NoProfile -ExecutionPolicy Bypass -File .\setup.ps1 -ProfilePath config\primary.json -Apply
```

Se o WSL acabou de ser ativado, reinicie o Windows entre os passos 2 e 3. Quando o setup pedir uma ação sua
(criar o usuário do Ubuntu, abrir o Ollama), faça-a e repita o passo 3 até o resumo mostrar 0 pendentes.

## Usuário secundário (empresa, na mesma máquina)

Antes de começar, a conta principal precisa ter concluído o setup da máquina (incluindo a conta secundária em
`machine.secondaryUsers`) e baixado os modelos do Ollama, pois a pasta de modelos é só leitura aqui.

Entre na conta secundária, com uma cópia própria do projeto (ela não lê a sua pasta), e use um PowerShell normal:

```powershell
copy config\secondary.example.json config\secondary.json
notepad config\secondary.json    # windowsUser, git, workspace
powershell -NoProfile -ExecutionPolicy Bypass -File .\setup.ps1 -ProfilePath config\secondary.json -DryRun
powershell -NoProfile -ExecutionPolicy Bypass -File .\setup.ps1 -ProfilePath config\secondary.json -Apply
```

Este modo nunca altera a máquina: se faltar algo, mostra o comando para a conta principal rodar. Quando o setup pedir
uma ação sua (criar o usuário do Ubuntu, abrir o Ollama), faça-a e repita o `-Apply` até o resumo mostrar 0 pendentes.

| Compartilhado | Separado por conta |
|---|---|
| WSL (o componente), VC++, Maestri, políticas do Edge, GPU | Ubuntu, Docker, projetos, chaves, logins, índices do `rag-local` |
| Arquivos dos modelos (a conta secundária só lê) | Ollama: programa, processo, log e porta (principal 11434, secundária 11435) |

Use contas **padrão** para os secundários: um administrador consegue ler e alterar tudo na máquina.
As portas também não são uma barreira de segurança: outra conta aberta na mesma máquina alcança a `11434` e a `11435`.

## Logs e backups

Só o `-Apply` grava arquivos. Os logs não contêm nome, e-mail nem a saída dos instaladores.

- Windows: `%LOCALAPPDATA%\setup-dev-ia\logs` e `backups`
- WSL: `~/.local/state/setup-dev-ia/logs` e `backups`

## Limites conhecidos

- Aplicar o setup no Windows (`-Apply`) só foi testado com simulações. O `-DryRun` já passou com o PowerShell 5.1 em um Windows descartável do
  GitHub. A prova completa, em um Windows 11 em uso, está na [Fase 0](../planos/fase-0-checklist.md).
- No contêiner de teste, o Ollama é um servidor simulado e não há GPU nem `systemd`.
