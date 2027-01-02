# 0029: projetos Git, só para ver e abrir
- **Situação:** proposta; vale quando for integrada
- **Data:** 2027-01-01
- **Quem decidiu:** o responsável pelo projeto escolheu o alcance (D4) e a janela própria (D5) na DEM-025; os detalhes esperam a revisão dele

## Contexto
Para abrir o lazygit é preciso entrar antes na pasta certa, e saber quais projetos têm trabalho pendente exige olhar um por um.

## Decisão
- **Ver e abrir, nada mais:** branch, arquivos alterados e conflitos de cada projeto, e abrir nele o lazygit ou um terminal. Nenhuma ação do Git
  dentro do Workmode e nenhum acesso à rede. À frente ou atrás do remoto não aparece: sem rede, o número pode estar velho.
- **Onde:** repositórios até três pastas abaixo de `~/projetos`. A primeira é a área, e as áreas nunca se misturam. Não procura dentro de um
  repositório, em pasta escondida, em `node_modules` nem por link.
- **Não liga a distro.** Com ela desligada, recusa e explica. Com ela ligada, entra uma vez para ler todos.
- **A janela não lê em laço:** lê ao abrir, a pedido e ao voltar de algo que ela abriu. De tempos em tempos, seguraria a distro ligada.
- **Um projeto não derruba os outros:** cada um tem 5 s. O que não der para ler aparece com o motivo, e o terminal continua disponível nele.
- **A leitura não altera o repositório,** não disputa o índice com quem trabalha nele e desliga o `core.fsmonitor`. Os nomes dos arquivos não
  saem do ambiente, só as contagens.
- **O nome do projeto é dado, nunca comando:** só se abre o que está na lista lida, e a pasta é conferida de novo ao abrir.

## Alternativas descartadas
- Ler o `.git` sem chamar o Git: seria refazer o índice, os filtros e as exclusões, e errar em silêncio.
- Uma biblioteca de Git: dependência grande, e o Git já está no ambiente.
- Desligar os filtros do repositório (como o do Git LFS): arquivos sem mudança apareceriam como alterados.

## Consequências
- Um **filtro configurado no repositório roda**, como em qualquer `git status`. Foi testado: gancho e `fsmonitor` não rodam; filtro, sim. Quem
  não confia em um repositório não deve tê-lo em `~/projetos`.
- Mudança dentro de um submódulo não conta; estar em outro commit, sim.
- Nomes de projetos aparecem na tela e na saída da CLI. Em testes, capturas e exemplos, só nomes inventados.
