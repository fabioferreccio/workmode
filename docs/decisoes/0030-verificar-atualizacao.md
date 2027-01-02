# 0030: verificar atualização só quando a pessoa pede
- **Situação:** aceita
- **Data:** 2027-01-02
- **Quem decidiu:** o responsável pelo projeto pediu a função e os limites dela (D11 e D12) na DEM-025; aceitou os detalhes na revisão (D13)

## Contexto
Sem atualização automática, a pessoa só descobre uma versão nova indo ao GitHub. Até aqui o Workmode nunca acessou a internet por conta
própria: só fala com o Ollama deste computador.

## Decisão
- **É o primeiro acesso do Workmode à internet, e só com um clique ou um comando.** Nada ao abrir a janela, nada em segundo plano.
- **Só avisa.** Mostra o número, as mudanças e a página da versão. Não baixa nem instala: isso continua como na
  [0013](0013-lancar-pelo-github-releases.md).
- **Uma consulta à lista pública de versões do GitHub**, sem conta. Nada do perfil, do uso ou do computador vai no pedido. O GitHub vê o
  endereço IP, como qualquer site, e a tela diz isso.
- **O curl do sistema faz a consulta**, sem ler o arquivo de configuração da pessoa, só por HTTPS, sem seguir redirecionamento, com prazo de 15 s e
  tamanho máximo. Sem ele, o Workmode explica e mostra o endereço.
- **Nunca oferece versão igual ou menor que a instalada.** Compara número por número e ignora rascunho e tag fora do formato.
- **"Incluir pré-lançamentos" começa desligada.** Mesmo assim, a resposta avisa quando há um pré-lançamento mais novo: enquanto só ele existe, dizer
  que não há nada novo enganaria.
- **O texto que vem de fora é só texto:** sem formatação, sem caracteres de controle e cortado. O endereço da página é montado com o número já
  conferido, nunca copiado da resposta.
- **As mudanças da versão instalada vão dentro do programa**, tiradas do `CHANGELOG.md`, e aparecem sem internet.
- **No código,** é um contexto novo do núcleo, `updates`, com uma porta própria, `Releases` (segue a [0026](0026-contextos-e-portas-no-nucleo.md)).

## Alternativas descartadas
- Uma biblioteca de HTTP e TLS: dependência grande para uma consulta rara.
- Consultar pela página da janela: abriria a política de conteúdo, que hoje não permite rede nenhuma.
- O endereço "latest" do GitHub: esconde os pré-lançamentos, e hoje responderia com a 0.1.0.
- Consultar ao abrir ou de tempos em tempos: contaria ao GitHub quando a pessoa usa o computador, sem ela pedir.
- Baixar e instalar: pede assinatura, permissão e volta à versão anterior. Fica para outra decisão.

## Consequências
- Um Ubuntu recém-instalado pode não ter o curl. O `.deb` o recomenda: o `apt` o instala junto por padrão, sem ser obrigatório. Quem o recusar usa
  todo o resto.
- O GitHub limita as consultas sem conta por endereço de rede. Passou do limite, a tela pede para tentar mais tarde.
- Se o repositório mudar de nome, a consulta deixa de funcionar nas versões já instaladas, com uma mensagem clara.
