# 0019: janelas sob demanda para detalhes e configurações

- **Situação:** aceita
- **Data:** 2027-01-01
- **Quem decidiu:** o responsável pelo projeto (DEM-021)

## Contexto
A [0018](0018-janela-so-para-preparar.md) abriu uma exceção à bandeja sem janela: só para preparar o computador. No uso real, o
"Ver detalhes…" em um diálogo do sistema ficou difícil de ler, e as preferências se acumularam no menu. O responsável aprovou também
uma [identidade visual](../design/README.md) com três janelas.

## Decisão
- **Três janelas, a mesma regra da 0018:** "Preparar este computador", "Detalhes" e "Configurações". Cada uma nasce quando a pessoa a
  abre, roda em um processo só dela e termina inteira ao fechar. Em repouso, continua só o ícone.
- **O menu mostra só o que cabe no estado:** ligado, "Pausar" e "Desligar ambiente…"; pausado, "Ligar ambiente" e "Desligar
  ambiente…"; desligado, "Ligar ambiente". A regra fica no `core/`, e as janelas usam a mesma. Substitui o "as três ações ficam sempre
  disponíveis" da Fase 3.
- **Para saber se está pausado, a bandeja entra na distro uma vez** quando a vê ligada, e guarda o que viu. Se ela continuar ligada,
  confere de novo a cada 10 minutos, para perceber o que mudou por fora. Não é o laço que a 0011 evita: uma distro sem uso para em
  menos de um minuto, e entrar a cada 10 não a impede.
- **Ligado, mas incompleto:** o menu segue a regra do ligado. Quem oferece ligar o que falta é a janela de detalhes, ao lado do aviso.
- **Desligar sempre pergunta**, no menu ou na janela, com a mesma lista e a mesma conferência de que nada mudou. Enter, Esc e fechar
  nunca desligam.
- **"Ao iniciar o computador"** escolhe entre começar desligado, o padrão, e ligar sozinho. Ligar sozinho só vale na abertura
  automática: abrir a bandeja à mão nunca liga nada. Se falhar, avisa uma vez e não insiste.
- **Cor e forma:** cada estado do ícone muda a cor e o desenho, para não depender só da cor.
- Gráficos, histórico e telemetria continuam fora, como na [0011](0011-bandeja-sem-janela.md).

## Alternativas descartadas
- Janelas no processo da bandeja: a página deixava cerca de 80 MB para trás depois de fechada (0018).
- Uma janela só, com abas: as três têm usos diferentes, e a preparação precisa continuar sozinha depois de reiniciar.
- Manter os três itens e desabilitar os que não cabem: o menu fica maior e mostra o que não dá para fazer.
- Atualizar os detalhes sozinho, a cada poucos segundos: entraria na distro em laço.

## Consequências
- Cada janela guarda os próprios arquivos do WebView2, e a primeira abertura de cada uma pode levar alguns segundos.
- A entrada de abertura automática passa a dizer que foi automática. A de versões anteriores é refeita ao salvar as configurações.
- O `platform/` passa a medir a memória total do computador e o tamanho dos modelos carregados.
