# 0021: parar, descarregar ou encerrar uma coisa só

- **Situação:** aceita
- **Data:** 2027-01-01
- **Quem decidiu:** o responsável pelo projeto (DEM-024); os detalhes técnicos são da implementação

## Contexto
Desde a [decisão 0020](0020-liberar-memoria-sem-fechar-nada.md) a pessoa vê quem ocupa a memória, mas só podia agir em tudo de uma vez.
Faltava parar um contêiner, descarregar um modelo ou encerrar um programa que ficou pesado.

## Decisão
- **Três ações, sempre com um alvo escolhido pela pessoa:** `workmode stop`, `unload` e `end`, e os mesmos botões em Detalhes. O Workmode
  nunca escolhe nem encerra um programa sozinho.
- **Parar e encerrar perguntam antes,** com o foco em "Cancelar". Descarregar um modelo não pergunta: ele volta no próximo uso.
- **Usam a mesma trava** das outras operações. Com ela na mão, o alvo é conferido de novo.
- **Só pode ser encerrado o que é da própria conta.** No Windows, também só o que está na mesma sessão e não é crítico para o sistema.
  Nunca: partes do Windows ou do Linux, Docker, WSL, Ollama, terminais, `ssh`, `tmux`, a sessão que mantém a distro ligada, serviços do
  perfil (quem os para é o `off`) e o próprio Workmode, com o navegador embutido que desenha as janelas dele. Com a distro entrando como
  `root`, nada dela pode ser encerrado.
- **Nunca força um programa com janela:** ele recebe o mesmo pedido do X e pode perguntar se é para salvar. Só no Windows, e só sem
  nenhuma janela à vista, o programa é encerrado direto, porque não há pedido que ele entenda. No Linux vai o sinal comum de terminar.
- **Espera 10 s** e diz quantos processos continuam abertos.
- **O alvo é o nome,** o mesmo do ranking, com todos os processos dele. Número de processo muda e não diz nada a quem lê.
- **`unsafe` continua em um arquivo só,** agora `platform/src/apps.rs`, que enxuga e encerra.

## Alternativas descartadas
- `taskkill`: escolhe pelo nome sem conferir se é da conta, da sessão ou crítico.
- Oferecer "forçar" quando o programa não fecha: é onde se perde trabalho, e o Gerenciador de Tarefas já faz isso.
- Aceitar o número do processo: ele pode passar a outro programa entre a pergunta e a resposta.

## Consequências
- Um navegador que continua em segundo plano, ou um programa com uma pergunta na tela, aparece como "continua aberto".
- Nome de programa novo do sistema que a lista não conhece pode aparecer com o botão. A conta, a sessão, a marca de crítico e a
  confirmação continuam protegendo.
