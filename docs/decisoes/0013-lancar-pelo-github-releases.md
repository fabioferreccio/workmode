# 0013: lançar pelo GitHub Releases, sem assinatura paga

- **Situação:** proposta
- **Data:** 2026-12-27
- **Quem decidiu:** pendente; cabe ao responsável pelo projeto

## Contexto
A [0005](0005-uso-interno.md) manda rever a falta de assinatura antes da Fase 4 ou de entregar a alguém de fora da equipe. Com o
código público ([0012](0012-codigo-publico-com-licenca-mit.md)), qualquer pessoa poderá baixar o que for lançado.

## Decisão
- Toda versão lançada tem tag anotada `vX.Y.Z` e um **GitHub Release** com notas, arquivos e `SHA256SUMS`.
- Os arquivos são gerados por **GitHub Actions a partir da tag**, nunca na máquina de alguém, e levam **atestado de origem**.
- O Actions deixa o lançamento em **rascunho**; uma pessoa confere e publica. Lançamento publicado é **imutável**.
- **Continua sem certificado pago.** O guia explica o aviso do SmartScreen e como conferir o arquivo.

## Alternativas descartadas
- Gerar os arquivos na própria máquina: mais simples, mas ninguém consegue conferir a origem, e o executável pode levar o nome
  do usuário nos caminhos gravados nele.
- Publicar sozinho ao criar a tag: menos um passo, porém sem chance de testar o instalador antes de todos o baixarem.
- Comprar certificado agora: custo anual e validação de identidade, sem eliminar o aviso no começo.

## Consequências
- O atestado e o SHA-256 provam de onde o arquivo veio. Não tiram o aviso do SmartScreen nem provam que ele é seguro.
- Erro descoberto depois de publicar se corrige com outra versão, como já manda a [0010](0010-fluxo-git-e-versionamento.md).
- Rever a assinatura se o aviso impedir pessoas da equipe de instalar, ou se houver divulgação para o público.
