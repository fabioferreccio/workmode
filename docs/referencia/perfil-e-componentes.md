# Perfil e componentes

## Perfil

O formato está em [`schema/profile.schema.json`](../../schema/profile.schema.json), e campos desconhecidos são
recusados. Maiúsculas contam: o setup do Windows aceita `Email` no lugar de `email` e avisa; o do Linux e o Workmode recusam. Os perfis reais ficam fora do Git.
**Nunca ponha senha ou token no perfil.**

- `versions`: `tested` é a versão instalada quando falta; abaixo de `min` é `divergente`. Uma versão mais nova é
  aceita e mostrada, e nada é atualizado sozinho.
- `workspace`: nome da empresa, responsável pelo painel e pastas. Um `AGENTS.md` existente nunca é trocado.
- `workspace.areas[].gitName/gitEmail`: identidade do Git só para aquela pasta.
- `linux.codexDangerFullAccess`: `true` remove o sandbox do Codex. Ligue só se precisar do Maestri dentro dele.
- `wsl`: obrigatória no Windows. No Linux nativo é opcional e ignorada ([decisão 0015](../decisoes/0015-perfil-e-desligar-no-linux.md)).
- `lifecycle`: opcional, usado pela [CLI](cli.md) e pela bandeja.
  - `composeFiles`: arquivos `.yml`/`.yaml` do Docker Compose que o `on` sobe, com o caminho completo no Linux (no Windows, o de dentro
    da distro). No Linux nativo, definem também o que o `pause` e o `off` param. Padrão: nenhum.
  - `userServices`: só no Linux nativo; o Windows ignora. Serviços `systemd` da própria conta, como `api.service`, que o `on` liga e o
    `off` para. O `pause` não mexe neles. Eles precisam já existir: `systemctl --user list-unit-files --type=service` mostra quais.
    Não liste serviço da sessão gráfica: o `off` a derrubaria. Padrão: nenhum.
  - `stopTimeoutSeconds`: prazo para cada contêiner parar, de 1 a 600. Padrão: 30. Quem passa do prazo não é morto; o comando
    para e avisa.
- `machine.edgePolicies`: vale para todas as contas, e o Edge passa a mostrar "gerenciado pela sua organização".

Exceções às versões testadas: o `agy` só oferece a versão atual, e o apt usa a atual quando a testada saiu do
repositório (com aviso).

## Componentes

- **Máquina** (administrador): `wsl` `vcredist` `maestri` `ollama-dir` `edge` `accounts`
- **Conta do Windows**: `wslconfig` `ollama-env` `ollama` `ollama-models` `vscode` `distro` `linux`
- **WSL**: `packages` `wsl-conf` `docker` `nvidia` `node` `shell` `claude` `codex` `codex-config` `agy` `gh` `glab`
  `lazygit` `lazydocker` `git` `ssh` `workspace` `rag-local` `skills` `ollama-link`

Dentro do Ubuntu, dá para rodar só a parte do WSL: `components/linux/setup.sh --profile config/primary.json --dry-run`.

## `rag-local`

Usa a porta de `RAG_OLLAMA_PORT` (padrão `11434`), gravada no `~/.bashrc` quando o perfil usa outra. Ele só aceita os
escopos `back-gov`, `pessoal`, `sandbox` e `trabalho/<projeto>`: áreas com outros nomes são criadas, mas não indexadas.
