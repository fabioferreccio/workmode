# 0025: Detalhes se atualiza sozinha enquanto está aberta
- **Situação:** aceita
- **Data:** 2027-01-01
- **Quem decidiu:** o responsável pelo projeto (DEM-024, adendo C)

## Contexto
A [0019](0019-janelas-de-detalhes-e-configuracoes.md) descartou atualizar os detalhes a cada poucos segundos, porque entrar na distro em laço a
impediria de parar sozinha. Na prática, a pessoa deixa a janela aberta para acompanhar a memória, e os números ficavam velhos.

## Decisão
- Com a janela aberta e à vista, uma consulta nova começa **5 s depois da resposta anterior**. Ao fechar, acaba com o processo dela.
- **O motivo da 0019 continua valendo.** Com a distro ligada, mas sem o Workmode a mantendo, a consulta só mede de fora e não entra nela.
- **Só o que é rápido** em todas: estado, contêineres, sessões, modelos, memória e placa de vídeo. Ranking, disco e servidor do Ollama, a cada
  seis, ou antes se os contêineres mudarem.
- **Nunca atrapalha:** espera se houver uma pergunta aberta, uma ação, uma lista aberta, um texto selecionado ou outra operação em andamento. Aba,
  rolagem, foco e o resultado da última ação ficam, e o leitor de tela não repete nada.
- Se uma consulta falhar, a tela anterior fica, com a hora dela. **Atualizar** continua a consultar tudo.

## Alternativas descartadas
- Intervalo fixo: uma consulta mais lenta do que ele faria fila.
- Consultar tudo sempre: o ranking e o disco mudam pouco e custam mais processador.
- Avisos do Docker em vez de perguntas: manteriam um programa ligado dentro da distro.

## Consequências
- Com a janela aberta, o Workmode usa um pouco de processador o tempo todo. Fechada, nada muda.
