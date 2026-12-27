# automacao-setup-dev-ia

Prepara o ambiente Dev+IA no Windows 11: WSL2, Docker com GPU, Ollama, Maestri, agentes de IA, Git e `rag-local`.
Pode rodar quantas vezes quiser: só mexe no que falta.

Leia também [docs/manual-steps.md](docs/manual-steps.md), com o que nenhum script consegue fazer por você.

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

## Perfil

O formato está em `config/schema.json`, e campos desconhecidos são recusados. Os perfis reais ficam fora do Git.
**Nunca ponha senha ou token no perfil.**

- `versions`: `tested` é a versão instalada quando falta; abaixo de `min` é `divergente`. Uma versão mais nova é
  aceita e mostrada, e nada é atualizado sozinho.
- `workspace`: nome da empresa, responsável pelo painel e pastas. Um `AGENTS.md` existente nunca é trocado.
- `workspace.areas[].gitName/gitEmail`: identidade do Git só para aquela pasta.
- `linux.codexDangerFullAccess`: `true` remove o sandbox do Codex. Ligue só se precisar do Maestri dentro dele.
- `machine.edgePolicies`: vale para todas as contas, e o Edge passa a mostrar "gerenciado pela sua organização".

Exceções às versões testadas: o `agy` só oferece a versão atual, e o apt usa a atual quando a testada saiu do
repositório (com aviso).

## Componentes

- **Máquina** (administrador): `wsl` `vcredist` `maestri` `ollama-dir` `edge` `accounts`
- **Conta do Windows**: `wslconfig` `ollama-env` `ollama` `ollama-models` `vscode` `distro` `linux`
- **WSL**: `packages` `wsl-conf` `docker` `nvidia` `node` `shell` `claude` `codex` `codex-config` `agy` `gh` `glab`
  `lazygit` `lazydocker` `git` `ssh` `workspace` `rag-local` `skills` `ollama-link`

Dentro do Ubuntu, dá para rodar só a parte do WSL: `wsl/setup.sh --profile config/primary.json --dry-run`.

## Logs e backups

Só o `-Apply` grava arquivos. Os logs não contêm nome, e-mail nem a saída dos instaladores.

- Windows: `%LOCALAPPDATA%\setup-dev-ia\logs` e `backups`
- WSL: `~/.local/state/setup-dev-ia/logs` e `backups`

## `rag-local`

Usa a porta de `RAG_OLLAMA_PORT` (padrão `11434`), gravada no `~/.bashrc` quando o perfil usa outra. Ele só aceita os
escopos `back-gov`, `pessoal`, `sandbox` e `trabalho/<projeto>`: áreas com outros nomes são criadas, mas não indexadas.

## Testes

```bash
tests/run.sh            # rápidos: shellcheck, bats e Pester, em contêineres
tests/container/run.sh  # instalação real, duas vezes, em um Ubuntu descartável
```

Nenhum dos dois altera a máquina, fora as imagens do Docker. Limites da suíte automatizada:

- A parte Windows é testada com simulações em PowerShell 7 no Linux; a prova real em Windows 11 com PowerShell 5.1 exige
  uma VM ou uma máquina nova.
- No contêiner de teste, o Ollama é um servidor simulado e não há GPU nem `systemd`.
