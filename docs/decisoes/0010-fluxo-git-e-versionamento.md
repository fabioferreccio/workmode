# 0010: GitHub Flow, Conventional Commits e SemVer

- **Situação:** aceita
- **Data:** 2026-12-27
- **Quem decidiu:** o responsável pelo projeto (DEM-006)

## Contexto
O projeto será mantido por pessoas e agentes. Sem regra única, cada um classifica mudanças e escolhe versões de um jeito, e
o histórico deixa de servir para saber o que mudou e o que quebra.

## Decisão
- **GitHub Flow:** `main` sempre pronta para uso, branches curtas e integração só com testes sem falha.
- **Histórico linear:** `git merge --ff-only` localmente; "Rebase and merge" no GitHub.
- **Conventional Commits 1.0.0**, em português, com a matriz de classificação do [CONTRIBUTING](../../CONTRIBUTING.md).
- **SemVer 2.0.0**, com o número no arquivo `VERSION` e tag anotada `vX.Y.Z`.
- **CHANGELOG** no formato Keep a Changelog, com `[Unreleased]` sempre no topo.
- **Em `0.x`**, quebra de compatibilidade e funcionalidade nova sobem o MINOR; correção sobe o PATCH. O SemVer não define
  regra para `0.x`; esta é uma convenção do projeto.
- **`1.0.0`** só por decisão explícita do responsável.

## Alternativas descartadas
- Git Flow, com `develop` e branches de versão: burocracia demais para uma equipe pequena com uma única versão ativa.
- Trabalho direto na `main`: mais rápido, mas sem ponto de conferência.
- Versão por data: não informa se uma atualização quebra algo.

## Consequências
- `tests/versao.py` cobra a coerência entre `VERSION`, `CHANGELOG.md` e as duas cópias da matriz.
- O teste não confere se o tipo do commit foi bem escolhido nem se a tag existe; isso continua na revisão.
- Os commits anteriores a esta decisão foram feitos direto na `main` e ficam como estão.
- Enquanto não houver repositório remoto, não há PR nem proteção de branch: a regra depende de quem trabalha no projeto.
- A `v0.1.0` foi lançada na mesma branch que criou este fluxo. As próximas usam uma branch de lançamento.
