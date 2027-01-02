# Usar a bandeja

Um ícone ao lado do relógio para preparar o computador, ligar, pausar e desligar o ambiente e abrir seus projetos. Faz o mesmo que a
[CLI](usar-a-cli.md), com as mesmas proteções.

> **Ainda não foi provada em uso real.** Nunca abriu em um Windows real ([Fase 3](../planos/fase-3-bandeja.md#provas-na-vm)) nem em um
> GNOME real ([Fase 5](../planos/fase-5-linux.md#provas-na-vm)). Até as provas passarem, use em uma máquina de teste.

## 1. Instalar ou gerar os arquivos
O caminho mais simples é o instalador: [baixar e conferir](baixar-e-conferir.md). Ele já põe tudo no lugar; siga para o passo 2.

Para gerar você mesmo, no Ubuntu, na pasta do projeto:

```bash
mkdir -p target/saida
docker build -t workmode-rust-test -f tests/rust/Dockerfile .
docker run --rm -v "$PWD:/repo:ro" -v "$PWD/target/saida:/saida" workmode-rust-test sh -ec '
  mkdir /tmp/copia && cd /repo && cp -r Cargo.* VERSION schema config core platform cli app /tmp/copia && cd /tmp/copia
  cargo build --locked --release --target x86_64-pc-windows-gnu -p workmode-bandeja
  cd "$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/release" && cp workmode-bandeja.exe WebView2Loader.dll /saida/'
```

Copie para uma pasta fixa do Windows, por exemplo `%LOCALAPPDATA%\Programs\Workmode`:

- `workmode-bandeja.exe`
- `WebView2Loader.dll`, **na mesma pasta**. Sem ele, a bandeja não abre.
- o seu perfil, o mesmo do setup.

Caminhos com `%`, como esse, podem ser colados direto na barra de endereço do Explorador de Arquivos. Se a pasta ainda não
existir, crie-a antes.

## 2. Abrir pela primeira vez
1. Abra o **Workmode** pelo Menu Iniciar ou, se gerou os arquivos à mão, o `workmode-bandeja.exe` pelo Explorador de Arquivos. Nunca de
   dentro do Ubuntu.
2. O Windows pode avisar que o aplicativo não é reconhecido, porque ele não tem assinatura. Se você baixou e
   [conferiu](baixar-e-conferir.md) o arquivo, ou o gerou, escolha **Mais informações → Executar assim mesmo**.
3. Na janela que se abre, o que na primeira vez pode levar alguns segundos, crie o perfil ou escolha o que você já tem. A bandeja lembra só o caminho dele.

Não viu o ícone? Procure na setinha **^** ao lado do relógio e arraste-o para fora.

## 3. Preparar o computador
A janela abre sozinha no primeiro uso. Depois, está em **Preparar este computador…**, no menu do ícone. Ela não pede comando nem edição
de arquivo:

1. **Seu perfil.** Algumas perguntas, quase todas já respondidas. O arquivo fica em `%USERPROFILE%\.workmode\perfil.json`.
2. **O que foi encontrado.** O que está certo fica como está; o que falta será instalado. O que existe diferente do perfil só muda se
   você marcar.
3. **Permissão de administrador.** O Windows a pede só para a parte da máquina. Se nada aparecer, clique no escudo que pisca na barra
   de tarefas.
4. **Reiniciar**, se for a primeira vez do WSL. Faça isso pelo Menu Iniciar, quando puder. Ao entrar na mesma conta, a janela volta e
   mostra de novo o que falta. Não quer continuar? Clique em **Não continuar depois**.
5. **Senhas.** O usuário do Ubuntu e a senha da chave SSH são criados em uma janela de terminal, nunca na página.
6. **Tudo pronto.** O ambiente termina ligado.

Fechar a janela em qualquer ponto cancela: nada fica agendado. Um instalador que já começou termina sozinho na janela dele, e o que foi
instalado continua. Abrir de novo é seguro.

O mesmo pelo terminal: [`workmode setup`](instalar.md#o-caminho-curto).

## 4. No dia a dia
Clique no ícone. A primeira linha traz o estado e a memória, atualizados a cada minuto.

| Item | O que faz |
|---|---|
| Ligar ambiente | Liga a distro e sobe os serviços do perfil. Aparece com o ambiente desligado ou pausado |
| Pausar | Para os contêineres e descarrega os modelos do Ollama. Aparece com ele ligado |
| Desligar ambiente… | Mostra o que será fechado, **pergunta** e encerra a distro. Aparece com ele ligado ou pausado |
| Abrir terminal nos projetos | Abre o seu terminal na pasta `~/projetos` ou, sem ela, na sua pasta pessoal. No Windows, só com o ambiente ligado: nunca o liga |
| Projetos… | Abre a [janela de projetos](#a-janela-de-projetos): o lazygit na pasta certa em um clique |
| Ver detalhes… | Abre a [janela de detalhes](#a-janela-de-detalhes) |
| Configurações… | Abre a [janela de configurações](#as-configurações) |
| Preparar este computador… | Abre a [preparação](#3-preparar-o-computador) |
| Sair | Fecha só o ícone. **O ambiente continua como está** |

O ícone mostra o estado pela cor e pelo desenho: verde, ligado; âmbar, com duas barras, pausado; cinza e vazado, desligado; com um ponto
vermelho, algo deu errado, e o motivo está no menu.

**Antes de confirmar o desligamento**, salve o que estiver aberto no Ubuntu, inclusive o que for pessoal. Volumes, imagens,
contêineres e arquivos salvos ficam.

### A janela de detalhes
![Janela de detalhes com o ambiente ligado, no Linux](../design/capturas/detalhes.png)

O topo fica sempre à vista: o estado, o [perfil em uso](#as-configurações), a hora da consulta e três medidores: a memória da VM, a memória
livre no computador e a memória de vídeo da placa NVIDIA. Sem essa placa, o terceiro diz "Indisponível", e o resto funciona igual.

| Aba | O que traz |
|---|---|
| Visão geral | Sessões abertas, resumo dos contêineres e modelos, os 3 maiores consumos e o tamanho do disco do WSL |
| Memória & Processos | Os 5 que mais ocupam no ambiente e os 5 do resto do computador, só com o nome, **Encerrar** e **Liberar memória** |
| Contêineres & Modelos | **Parar** um contêiner, **Descarregar** um modelo ou ligar e parar o servidor do Ollama, sem mexer no resto |
| Disco & Manutenção | Diminuir o disco virtual do WSL |

- **Atualiza sozinha** a cada poucos segundos, enquanto está aberta e à vista. Espera você responder a uma pergunta ou terminar uma ação. O
  que mais ocupa memória e o disco são vistos a cada meio minuto; **Atualizar** vê tudo na hora. Se o ambiente foi ligado por fora, as listas só
  mudam com **Atualizar**, para a janela não impedir que ele pare sozinho.
- **Liberar memória** não fecha nada e, por isso, não pergunta. Descarrega os modelos do Ollama, libera o cache do Linux e enxuga os
  aplicativos da sua conta do Windows. Os dois primeiros devolvem memória de fato; as páginas paradas dos aplicativos voltam quando você
  os usa, o que pode deixá-los lentos por um instante ([o que cada etapa faz](../referencia/cli.md#o-que-o-reclaim-faz)).
- **Encerrar** aparece só no que pode ser encerrado: programas da sua conta, nunca uma parte do sistema, um terminal ou o Docker. Pergunta
  antes, na própria linha, com **Cancelar** já selecionado. No Windows, um programa com janela recebe o pedido de fechar e pode perguntar se
  você quer salvar ([o que pode ser encerrado](../referencia/cli.md#o-que-o-end-pode-encerrar)).
- **Compactar o disco** devolve ao Windows o espaço do que você já apagou no Ubuntu, sem remover nenhum arquivo. Só funciona com o ambiente
  **desligado**, e a aba oferece desligá-lo. Pode levar minutos: não abra o Ubuntu nem desligue o computador até terminar.
- **Trocar de perfil** no topo muda só qual perfil o Workmode usa: nada é ligado nem desligado. Com o ambiente ligado, a janela pergunta
  antes e diz o que muda.
- **As barras** ficam verdes abaixo de 70%, âmbar a partir daí e vermelhas a partir de 90%. A da memória livre é azul e cresce com o que sobra.
- **Ambiente pela metade:** o aviso traz o botão **Ligar o que falta**.
- **Desligar** mostra a mesma lista e faz a mesma pergunta do menu. Enter, Esc e fechar não desligam.
- Fechar no meio de uma ação não a interrompe: ela termina, e a janela encerra sem ficar na memória. A bandeja continua aberta.
- No Linux, não lista sessões, porque o "Desligar" não as encerra, e a aba do disco só explica que não há disco virtual.

### A janela de projetos
![Janela de projetos com a lista de repositórios por área, no Linux](../design/capturas/projetos.png)

Lista os repositórios Git de `~/projetos`, até três pastas abaixo dela, separados pela primeira pasta: a área. Em cada linha: a branch, o que
mudou e os botões **lazygit** e **>_ Terminal**, que abrem direto naquela pasta.

| Sinal | O que quer dizer |
|---|---|
| `~3` | 3 arquivos alterados |
| `+1` | 1 arquivo preparado para o commit |
| `?2` | 2 arquivos novos, que o Git ainda não acompanha |
| Conflito (2) | 2 arquivos em conflito. Vem sempre primeiro na área |
| commit solto | O projeto não está em uma branch |

- **Só olha:** não muda nada nos projetos nem usa a rede. Por isso não diz se há commits para enviar ou receber.
- **Quando lê:** ao abrir, em **Atualizar** (ou F5) e ao voltar para a janela depois de abrir algo por ela. Não se atualiza sozinha.
- **Com o ambiente desligado**, não o liga: oferece **Ligar ambiente**.
- **Encontrar:** digite parte do nome, da área ou da branch. `/` leva à busca, Esc a limpa e, sem nada digitado, fecha a janela.
- **Um projeto que não pôde ser lido** aparece com o motivo, e o terminal dele continua disponível.
- Sem o lazygit no ambiente, só o botão dele fica desativado.
- **Ainda sem prova em uso real:** abrir o lazygit de verdade, no Windows 11 ou em um GNOME.

O mesmo pelo terminal: [`workmode projects`](../referencia/cli.md#os-projetos).

### As configurações
![Janela de configurações, no Linux](../design/capturas/configuracoes.png)

| Aba | Opção | O que faz |
|---|---|---|
| Geral | Abrir com o Windows | Abre a bandeja quando você entra na conta. Vem desativado e vale só para a sua conta |
| Geral | Ao iniciar o computador | **Começar desligado**, o padrão, ou **Ligar sozinho**: liga o ambiente logo ao entrar, sem perguntar. Só vale com a opção acima ativada |
| Geral | Ollama | **Iniciar com o Windows**, como o Ollama vem, ou **Controlado pelo Workmode**: liga e desliga com o ambiente e não inicia mais com o sistema |
| Geral | O que mudou na sua versão | As mudanças da versão instalada, mesmo sem internet |
| Geral | Verificar atualizações | Consulta o GitHub na hora e mostra a versão mais nova, o que mudou nela e um botão para a página. Não baixa nem instala ([detalhes](../referencia/cli.md#verificar-atualizações)) |
| Geral | Incluir pré-lançamentos | Conta também as versões que ainda esperam provas em uso real. Desativado, a resposta só avisa que elas existem |
| Automação | Por falta de uso | Depois de 15, 30, 60 ou 120 minutos sem ninguém no teclado e com o ambiente parado |
| Automação | Em um horário | De segunda a sexta ou todos os dias |
| Automação | Permitir desligar mesmo com sessões abertas | Aparece quando você escolhe desligar. Fecha terminais, editores e agentes, e o que não foi salvo se perde |
| Perfis | Ativar | Passa a usar o perfil na hora |
| Perfis | Escolher arquivo de perfil… | Usa um arquivo que está em outra pasta |
| Perfis | + Criar novo perfil | Abre a preparação direto nas perguntas. O perfil novo passa a ser o ativo |

**A automação vem desligada.** Ao ativar, ela só pausa: para os contêineres e descarrega os modelos, sem fechar nada. Mesmo que você escolha
desligar, com sessão aberta ela só pausa, a menos que você permita. Só funciona com a bandeja aberta
([como ela decide](../referencia/cli.md#agir-sozinho)).

**O Ollama fica como está** até você escolher. Se uma atualização dele recriar o início automático, esta janela avisa e oferece
desativar de novo. Antes de remover o Workmode, volte o Ollama para **Iniciar com o Windows** (**Iniciar com o sistema**, no Linux) se quiser o
início automático de volta ([detalhes, inclusive no Linux](../referencia/cli.md#o-servidor-do-ollama)).

Em **Geral** e **Automação**, nada muda até **Salvar alterações**. Abrir a bandeja à mão, pelo Menu Iniciar ou pelo menu de aplicativos, nunca liga o ambiente sozinho.
Se o ambiente não conseguir ligar ao entrar na conta, um aviso mostra o motivo, uma vez.

## No Linux nativo
[Baixe e confira o `.deb`](baixar-e-conferir.md). Para gerar você mesmo, em um Ubuntu 24.04 com o Rust, `python3`, `dpkg-dev`, `libwebkit2gtk-4.1-dev` e
`libayatana-appindicator3-dev`:

```bash
packaging/deb.sh target/saida
sudo apt install ./target/saida/workmode_*_amd64.deb
```

Vêm a bandeja, a CLI e o atalho **Workmode** no menu de aplicativos. **Não foi provada em um GNOME real.** Não instale dentro do WSL:
ali ela só explica que quem controla é o Windows.

- **Preparar este computador…** cria o perfil, em `~/.config/workmode/perfil.json`, e confere Docker, Ollama e a extensão de ícones.
  **Não instala nada** nem pede senha. Sem o ícone, abra-a pelo botão direito no atalho **Workmode**.
- **Ligar ambiente** espera o Docker, sobe os contêineres do perfil e liga os serviços da conta, se houver: não há distro.
- **Pausar** para só os contêineres do perfil e descarrega os modelos. Não mexe nos serviços da conta.
- **Liberar memória**, na janela de detalhes, descarrega os modelos. O cache só é liberado se a sua conta puder usar o `sudo` sem senha, e não
  faz falta: o Linux já o conta como memória disponível.
- **Desligar ambiente…** faz o mesmo que "Pausar" e para também os [serviços da conta](../referencia/cli.md#no-linux-nativo). Terminais, editores,
  agentes, o Docker e o computador continuam ligados.
- **Abrir ao entrar na conta** faz o papel do "Abrir com o Windows", em **Configurações…**.
- **O ícone não aparece?** A bandeja explica e mostra o estado em uma janela. No GNOME, ative a extensão de ícones
  ("Ubuntu AppIndicators") e abra de novo. Enquanto isso, a [CLI](usar-a-cli.md) faz tudo.

Para remover, desative **Abrir ao entrar na conta** em **Configurações…**, saia e rode `sudo apt remove workmode`. Ficam os contêineres, os volumes, os
modelos, o perfil e a preferência da bandeja, em `~/.config/dev.workmode.bandeja`. O `apt` não mexe na sua pasta, nem com `purge`.

## Se algo falhar

| Situação | O que fazer |
|---|---|
| "Escolha um perfil" no menu | O arquivo foi movido, apagado ou está inválido. Coloque-o de volta ou escolha outro em **Configurações… → Perfis** |
| "Não foi possível consultar" | O WSL, no Windows, ou o Docker, no Linux, não respondeu; o motivo está na linha de baixo do menu. A bandeja tenta de novo a cada minuto |
| "outra operação do Workmode está em andamento" | Espere a CLI ou a outra janela terminar |
| "O ambiente mudou" | Algo abriu ou fechou enquanto você lia a pergunta. Nada foi feito: peça de novo |
| As janelas não abrem | Falta o WebView2, que vem com o Windows 11. Em um terminal, a [CLI](usar-a-cli.md) faz o mesmo |
| A preparação parou | Leia o motivo na janela, resolva e clique em **Tentar de novo**. O que já foi feito não é refeito |
| O menu está todo cinza | Não travou: há uma operação em andamento, e a primeira linha mostra a etapa. Espere terminar; até lá, o **Sair** também fica desabilitado |
| Mudou os arquivos de pasta | Em **Configurações…**, desative e ative de novo **Abrir com o Windows**, salvando a cada vez |

Outros erros: [guia da CLI](usar-a-cli.md#se-algo-falhar).

## Remover
Em **Configurações… → Geral**, desative **Abrir com o Windows** e, se o Workmode controlava o Ollama, volte-o para **Iniciar com o Windows**. Clique em
**Sair**. Se usou o instalador, remova pelas Configurações do Windows, como em [baixar e conferir](baixar-e-conferir.md#atualizar-e-remover-no-windows).
Se copiou os arquivos à mão, apague-os junto com a pasta `%APPDATA%\dev.workmode.bandeja`.
