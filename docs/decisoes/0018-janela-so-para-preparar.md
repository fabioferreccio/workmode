# 0018: janela sob demanda, só para preparar o computador

- **Situação:** aceita; janelas de detalhes e configurações definidas pela [0019](0019-janelas-de-detalhes-e-configuracoes.md)
- **Data:** 2027-01-01
- **Quem decidiu:** o responsável pelo projeto (DEM-018)

## Contexto
A [0011](0011-bandeja-sem-janela.md) deixou a bandeja sem nenhuma janela. Isso serve ao dia a dia, mas não a quem está começando: hoje,
preparar um computador exige editar JSON e rodar comandos no PowerShell. Um formulário e uma lista do que será instalado não cabem
em um menu nem em diálogos do sistema.

## Decisão
- **No dia a dia nada muda:** menu, diálogos do sistema e consumo do momento, sem janela.
- **Uma janela, com uma única função:** "Preparar este computador…". Ela nasce quando a pessoa a abre, ou no primeiro uso, e é
  destruída ao terminar ou fechar. Roda em um processo só dela: fechada, não sobra processo de página web nem memória.
- **Duas portas, um núcleo:** `workmode init` e `workmode setup` fazem o mesmo pelo terminal. Perguntas, validação, ordem das etapas
  e textos ficam no `core/`; o contato com o sistema, no `platform/`.
- **Quem instala continua sendo o `setup.ps1`.** O assistente simula, mostra, pergunta e o chama. Componente que já existe diferente
  do perfil só muda se a pessoa marcar.
- **Administrador só na etapa da máquina**, pedido pelo Windows na hora. Aberto como administrador, o assistente se recusa.
- **Retomada após reiniciar:** uma entrada `RunOnce` da própria conta, criada só quando falta mesmo reiniciar. Abrir o assistente de
  novo, desistir ou falhar em qualquer ponto a apaga.
- **O assistente não reinicia o computador nem encerra o WSL.** Ele pede, e a pessoa escolhe a hora.
- **No Linux nativo, só confere.** Cria o perfil e mostra o que falta do Docker, do Ollama e da extensão do GNOME. Não instala nada nem
  pede senha de administrador.
- Painel, gráficos e histórico continuam fora, como na 0011.

Esta decisão também libera a tarefa 7 da [Fase 4](../planos/fase-4-lancamentos-e-instalador-windows.md) antes da
[Fase 0](../planos/fase-0-checklist.md) aprovada, com o mesmo cuidado da [0017](0017-pre-lancamento-antes-das-provas.md): até as provas,
a versão que a trouxer, `0.3.0`, é pré-lançamento, e os textos dizem isso.

## Alternativas descartadas
- Só a CLI: não atende quem não usa terminal.
- Só diálogos do sistema, um por pergunta: não dá para voltar, revisar nem ver a lista inteira.
- Manter a janela escondida e pronta: abre mais rápido, mas gasta o tempo todo a memória que o Workmode existe para devolver.
- Janela no mesmo processo da bandeja: medida em 01/01/2027, no Linux, deixava um processo de página e cerca de 80 MB para trás depois de
  fechada.
- Reescrever a instalação em Rust: duas versões das mesmas regras.

## Consequências
- A bandeja passa a ter uma página local, sem rede, e um único comando exposto a ela. As permissões do Tauri continuam vazias.
- No Windows, a janela usa o WebView2, que vem com o Windows 11. Se ele faltar, a CLI faz o mesmo.
- As senhas (Ubuntu, chave SSH, conta secundária) são digitadas em uma janela de terminal, nunca na página.
- **Risco aceito:** o setup elevado é lido da pasta do programa, que a própria conta pode alterar. É o mesmo de rodá-lo à mão em um
  PowerShell de administrador.
