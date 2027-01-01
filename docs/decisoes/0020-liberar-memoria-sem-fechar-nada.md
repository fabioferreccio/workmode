# 0020: liberar memória sem fechar nada

- **Situação:** aceita
- **Data:** 2027-01-01
- **Quem decidiu:** o responsável pelo projeto (DEM-022); os detalhes técnicos são da implementação

## Contexto
Desligar o ambiente devolve quase tudo, mas fecha o trabalho. Com ele ligado, a memória também se perde em cache do Linux, em modelos
parados do Ollama e em aplicativos do Windows esquecidos abertos. Faltava ver quem ocupa a memória e recuperar o que dá sem fechar nada.

## Decisão
- **Ranking sob demanda:** os 5 maiores do ambiente e os 5 do resto do computador, somados por nome, na janela de detalhes e no `status`.
  Sai só o nome e o tamanho: nunca argumento, pasta, usuário ou título de janela.
- **"Liberar memória" nunca fecha** terminal, editor, agente, contêiner ou aplicativo, e por isso não pergunta. São três etapas, e uma não
  depende da outra: descarregar os modelos do Ollama, liberar o cache do Linux e enxugar os aplicativos do Windows.
- **Usa a mesma trava** de ligar, pausar e desligar, e nunca liga uma distro parada.
- **Cache no Windows:** dentro da distro já ligada, como root por `wsl.exe -u root`. É um acesso que o WSL dá à conta dona da distro, sem
  senha. Só `vm.drop_caches` e `vm.compact_memory` são escritos.
- **Cache no Linux nativo:** só com `sudo -n`, que nunca pergunta. Sem a permissão, a etapa fica de fora e diz por quê. Lá o cache já conta
  como memória disponível, então liberá-lo quase não muda o número.
- **Aplicativos do Windows:** `EmptyWorkingSet` nos processos da própria conta e sessão. Ficam de fora os que o Windows marca como
  críticos, as partes do sistema, o WSL, o Ollama e o próprio Workmode. Não pede administrador.
- **Texto honesto:** a CLI e a janela dizem que enxugar leva as páginas para a espera ou para o arquivo de paginação, de onde elas voltam
  quando o aplicativo as usa. Só o cache do Linux e os modelos voltam a ser memória livre de fato.
- **`unsafe` só em `platform/src/trim.rs`:** chamar a API do Windows exige. Os outros pacotes continuam com `forbid`.

## Alternativas descartadas
- Compilar C# dentro do PowerShell para chamar a mesma API: dispensaria o `unsafe`, mas é lento, falha em Windows com PowerShell restrito e
  imita o que antivírus bloqueiam.
- Enxugar sozinho, de tempos em tempos: deixaria o computador mais lento sem ninguém ter pedido.
- Somar a memória inteira de cada processo no ranking: conta várias vezes o que os processos de um navegador compartilham.
- Fechar ou sugerir fechar aplicativos: a decisão é da pessoa, que agora vê quem ocupa a memória.

## Consequências
- Um modelo que estiver respondendo termina antes de sair, e o próximo pedido a ele demora mais, porque ele é carregado de novo.
- Logo depois de liberar, ler arquivos no Linux e voltar a um aplicativo do Windows pode ser um pouco mais lento.
- O ranking deixa o `status` e a janela de detalhes alguns segundos mais lentos.
