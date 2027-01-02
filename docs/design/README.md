# Identidade Visual e Direção de Design — Workmode

Proposta de identidade visual, sistema de design, iconografia de bandeja e especificação de telas para o **Workmode** (Windows 11 e Ubuntu GNOME).

> **Ligue seu ambiente de dev e IA com 1 clique. Desligue e recupere seu PC.**

## Princípios de Design

1. **Clareza imediata em 16×16 e em janela inteira** — o usuário bate o olho na bandeja e sabe na hora se o ambiente está ligado, pausado ou desligado, sem abrir nada.
2. **Dupla audiência sem ruído** — linguagem direta e ações seguras para quem só quer ligar/desligar o trabalho; métricas objetivas (RAM, contêineres, sessões, modelos) com precisão para desenvolvedores.
3. **Nativo, leve e offline** — sem fontes remotas, sem animações pesadas e sem janelas residentes em memória. Respeita o tema do sistema (modo escuro principal com paridade em modo claro) e `prefers-reduced-motion`.
4. **Ações destrutivas sempre explícitas** — desligar o ambiente nunca é o botão padrão silencioso; cores semânticas separam claramente o que é estado informativo do que encerra processos.

## Conceito da Marca — "O Interruptor de Precisão"

A marca traduz a proposta central do Workmode em um símbolo geométrico único: um **interruptor horizontal (toggle)** em cápsula, com um micro-sinal de terminal (`>`) gravado na trilha escura e um ponto luminoso em **verde-esmeralda (`#10B981`)** quando ativo.

- **Em tamanhos grandes** (instalador, janela, README): vive dentro de um *squircle* escuro de obsidiana (`#151B28 → #0E131D`) com borda sutil (`#2A3344`).
- **Na bandeja (16×16 / 32×32)**: perde a moldura externa e mantém apenas a silhueta geométrica da cápsula, alternando posição e cor conforme o estado (`Ligado`, `Pausado`, `Desligado`, `Erro`).

## Índice de Entregáveis

| Documento / Asset | Conteúdo |
|---|---|
| [Sistema de Design](design-system.md) | Paleta de cores (escuro + claro), tokens CSS prontos, tipografia nativa, espaçamento, raios e componentes |
| [Janelas da v0.6.0](janelas-v06.md) | Abas, medidores e as telas de **Detalhes** e **Configurações** em vigor |
| [Janela Projetos](janela-projetos-v07.md) | A lista de repositórios Git, os filtros e os estados da janela **Projetos** |
| [Logo e Ícones da Bandeja](icones-bandeja.md) | Anatomia da marca, matriz de estados 16×16 / 32×32 e especificações vetoriais |
| [Especificação das 3 Janelas](janelas.md) | Direção de layout, wireframes, estados e interações para **Detalhes**, **Configurações** e **Preparar este computador**. As duas primeiras foram substituídas pelas da v0.6.0 |
| [`assets/logo.svg`](assets/logo.svg) | Logo completa, em vetor |
| [`assets/logo-pequena.svg`](assets/logo-pequena.svg) | Logo simplificada, para 24 e 32 pixels |
| [`assets/tray-*.svg`](assets/) | Matrizes vetoriais 16×16 (`ligado`, `pausado`, `desligado`, `erro`) para rasterização nítida em `.ico` e `.png` |

## Como ficou
Capturas do programa em execução no Linux, em tela virtual, com dados de exemplo. No Windows, a de detalhes mostra a memória da VM com o
limite do perfil e as sessões abertas.

| Detalhes | Configurações | Preparar este computador |
|---|---|---|
| ![Janela de detalhes com o ambiente ligado](capturas/detalhes.png) | ![Janela de configurações](capturas/configuracoes.png) | ![Perguntas de um perfil novo](capturas/preparar.png) |
