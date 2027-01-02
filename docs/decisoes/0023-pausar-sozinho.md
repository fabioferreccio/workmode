# 0023: pausar sozinho, e desligar só com permissão

- **Situação:** aceita
- **Data:** 2027-01-01
- **Quem decidiu:** o responsável pelo projeto (DEM-024); os detalhes técnicos são da implementação

## Contexto
O ambiente esquecido ligado ocupa memória a noite toda. A [decisão 0020](0020-liberar-memoria-sem-fechar-nada.md) descartou agir sem
ninguém pedir. Aqui a pessoa pede antes: escolhe a regra, e ela vale até ser desligada.

## Decisão
- **Duas regras, desligadas até a pessoa ligar:** depois de um tempo sem uso (30 minutos, se ela não mudar) e em um horário (19:00, de
  segunda a sexta).
- **Por padrão, só pausa:** para os contêineres e descarrega os modelos. Terminais, editores e agentes continuam abertos.
- **Desligar sozinho só sem nenhuma sessão aberta.** Com sessão, a ação vira pausa. Só uma opção à parte, desmarcada, permite fechar as
  sessões. A lista é conferida de novo com a trava na mão: um terminal aberto no último instante cancela o desligamento.
- **"Sem uso" exige as duas coisas pelo tempo todo:** ninguém no teclado nem no mouse e o ambiente usando menos de um quarto de um núcleo.
  Uma compilação ou um agente trabalhando conta como uso. Medir não entra na distro. No Linux nativo conta o computador inteiro, e o tempo
  sem teclado só existe no GNOME.
- **Uma vez por ausência.** Se a pessoa não voltou a usar o computador, não repete.
- **O horário só vale se a bandeja estava aberta quando ele passou,** com até 15 minutos de atraso. Ligar o computador às 22 h não pausa
  nada.
- **Quem age é a bandeja,** pelo mesmo ciclo dos botões e com a mesma trava. Com ela fechada, nada acontece.
- **Sempre avisa** o que fez e por quê.
- **A preferência fica com as outras,** em `bandeja.json`. Um valor que não dá para usar desliga a automação.

## Alternativas descartadas
- Agendador de Tarefas ou `cron`: agiria com a bandeja fechada, mas deixaria uma tarefa esquecida no computador.
- Olhar só o teclado: pausaria no meio de uma compilação longa.
- Perguntar antes de agir: sem ninguém no computador, a pergunta ficaria sem resposta.

## Consequências
- Um agente que só espera resposta da internet usa pouco processador: a pausa pode parar o contêiner que ele ia usar. Ele continua aberto.
- No horário, a pausa acontece mesmo com a pessoa usando o computador.
