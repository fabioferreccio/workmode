# Especificação Visual das 3 Janelas — Workmode

> **Detalhes** e **Configurações** mudaram na v0.6.0: veja [janelas-v06.md](janelas-v06.md). Esta página continua valendo para **Preparar este computador**.

O Workmode continua sendo um utilitário de bandeja sem janela residente em memória. As 3 janelas abaixo abrem **sob demanda** (em processo leve ou janela descartável ao fechar) e compartilham exatamente o mesmo sistema de design definido em [design-system.md](design-system.md).

---

## 1. Tela "Detalhes"

Substitui o diálogo de texto simples atual por um painel limpo, escaneável e acionável.

- **Dimensão sugerida:** `520 × 580 px` (mínimo `460 × 480 px`), centralizada, redimensionável verticalmente.

### Anatomia do Layout

```
┌──────────────────────────────────────────────────────────┐
│ [w] Workmode — Detalhes                              [×] │
├──────────────────────────────────────────────────────────┤
│  ● Ligado   Perfil: principal · Atualizado agora  [↻]   │
│                                                          │
│  ┌──────────────────────┐  ┌──────────────────────────┐  │
│  │ MEMÓRIA DA VM        │  │ MEMÓRIA LIVRE NO PC      │  │
│  │ 2,4 GB / 12 GB       │  │ 21,6 GB de 32 GB         │  │
│  │ ████░░░░░░░░░░░░░░░░ │  │ Disponível para uso      │  │
│  └──────────────────────┘  └──────────────────────────┘  │
│                                                          │
│  ┌─ Contêineres ativos ─────────────────────────── [3] ┐ │
│  │ ● postgres-dev                                      │ │
│  │ ● redis-cache                                       │ │
│  │ ● api-gateway                                       │ │
│  └─────────────────────────────────────────────────────┘ │
│  ┌─ Sessões abertas ────────────────────────────── [2] ┐ │
│  │ ● Terminal WSL (ubuntu-dev)                         │ │
│  │ ● Sessão de trabalho ativa                          │ │
│  └─────────────────────────────────────────────────────┘ │
│  ┌─ Modelos Ollama ─────────────────────────────── [1] ┐ │
│  │ ● qwen2.5-coder:7b            carregado · 4,7 GB    │ │
│  └─────────────────────────────────────────────────────┘ │
├──────────────────────────────────────────────────────────┤
│  Configurações              [ Pausar ] [Desligar amb.…]  │
└──────────────────────────────────────────────────────────┘
```

### Regras de Conteúdo e Estados
- **Cabeçalho de status:** badge semântico (`Ligado`, `Pausado`, `Desligado`, `Atenção`), nome do perfil ativo, horário da última consulta e botão discreto `Atualizar` (dispara consulta completa sob demanda).
- **Observação do `core` (condicional):** quando houver aviso (ex.: perfil alterado, limite de RAM próximo), exibir faixa compacta em `--state-paused-bg` logo abaixo do cabeçalho.
- **Cards de memória (2 colunas):**
  - **Memória da VM:** valor em GB + limite configurado no perfil + barra de progresso (esmeralda `< 70%`, âmbar `70–89%`, coral `>= 90%`).
  - **Memória livre no PC:** valor livre em GB em destaque com total do host em legenda.
- **Maior consumo de memória:** um cartão com duas colunas, "No ambiente" e "No Windows" (no Linux, "No resto do PC"), 5 itens em cada, só com
  nome e tamanho. O botão secundário **Liberar memória** fica no título do cartão, com uma linha embaixo que diz o que ele faz. O resultado
  aparece no topo: antes → depois, cada etapa e a ressalva sobre os aplicativos do Windows.
- **Listas de inventário (Contêineres, Sessões/Agentes abertos, Modelos Ollama):**
  - Quando vazias (`0`), o card permanece compacto em uma única linha calma (ex.: *"Nenhum contêiner em execução"* em `--text-muted`), evitando que o usuário ache que a consulta falhou.
  - Quando o ambiente estiver **Desligado**, exibir estado vazio positivo: ícone apagado + *"Ambiente desligado — toda a memória está livre no seu PC."* e botão principal `Ligar ambiente` no rodapé.
- **Rodapé fixo:**
  - Esquerda: link/botão sutil `Configurações`.
  - Direita: ações rápidas conforme estado (`Pausar` + `Desligar ambiente…` quando ligado; `Retomar` + `Desligar ambiente…` quando pausado; `Ligar ambiente` quando desligado).
  - Durante operação em andamento, os botões ficam desabilitados e o rodapé mostra a barra de progresso indeterminada com o texto da etapa atual.

---

## 2. Tela "Configurações"

Centraliza preferências do aplicativo e gestão rápida de perfis sem exigir edição manual de JSON para o uso comum.

- **Dimensão sugerida:** `520 × 520 px` (mínimo `460 × 440 px`).

### Anatomia do Layout

```
┌──────────────────────────────────────────────────────────┐
│ [w] Workmode — Configurações                         [×] │
├──────────────────────────────────────────────────────────┤
│  ┌─ Inicialização ─────────────────────────────────────┐ │
│  │ Abrir com o Windows                         [ ──● ] │ │
│  │ Inicia o Workmode na bandeja ao entrar na conta.    │ │
│  │ ─────────────────────────────────────────────────── │ │
│  │ Ao iniciar o computador                             │ │
│  │ ┌────────────────────┐ ┌──────────────────────────┐ │ │
│  │ │● Começar desligado │ │○ Ligar automaticamente   │ │ │
│  │ │  Recomendado. PC   │ │  Sobe WSL, Docker e      │ │ │
│  │ │  leve até 1 clique │ │  serviços ao entrar.     │ │ │
│  │ └────────────────────┘ └──────────────────────────┘ │ │
│  └─────────────────────────────────────────────────────┘ │
│                                                          │
│  ┌─ Perfil ativo ──────────────────────────────────────┐ │
│  │ [ principal (config/primary.json)         ▾ ] Válido│ │
│  │ [ Escolher arquivo… ]   [ + Criar novo perfil ]     │ │
│  └─────────────────────────────────────────────────────┘ │
├──────────────────────────────────────────────────────────┤
│                             [ Cancelar ] [   Salvar   ]  │
└──────────────────────────────────────────────────────────┘
```

### Regras de Conteúdo e Estados
- **Bloco "Inicialização":**
  - **Abrir com o Windows** (no Linux: *Abrir ao entrar na conta*): toggle switch ligado diretamente ao autostart do usuário (`HKCU\...\Run` / `~/.config/autostart`).
  - **Ao iniciar o computador:** 2 *radio cards* claros:
    1. **Começar desligado (Recomendado):** *"Mantém o PC leve até você ligar com 1 clique."*
    2. **Ligar ambiente automaticamente:** *"Inicia WSL, Docker e serviços logo ao entrar."*
    - Quando "Abrir com o Windows" estiver desmarcado, os *radio cards* ficam visualmente atenuados (`opacity: 0.55`) com nota curta explicando que dependem da abertura automática.
- **Bloco "Perfil ativo":**
  - Seletor com os perfis conhecidos / recentes e badge de validação (`Válido` em esmeralda ou `Inválido` em coral com o motivo abaixo).
  - Ação secundária `Escolher arquivo de perfil…` (abre o seletor nativo do sistema).
  - Ação destacada `+ Criar novo perfil` (abre diretamente o fluxo de criação de perfil do assistente).
- **Rodapé fixo:** `Cancelar` (descarta mudanças não salvas) e `Salvar alterações` (primário azul cobalto; só fica habilitado quando houver alteração pendente).

---

## 3. Tela "Preparar este computador"

Alinha o assistente já existente em `app/janela/` (`index.html`, `janela.css`, `janela.js`) ao mesmo sistema de design, preservando a arquitetura segura (`textContent` puro, zero rede e zero regras no front-end).

- **Dimensão sugerida:** `560 × 600 px` (mínimo `480 × 500 px`).

### Evoluções Visuais sobre o `app/janela/` Atual

| Elemento | Como está hoje | Como fica no novo Design System |
|---|---|---|
| **Cabeçalho** | Apenas `<h1>` simples | Barra compacta de progresso em 3 etapas (`1. Perfil` → `2. Revisão` → `3. Instalação`) no topo das telas do fluxo |
| **Tela inicial (`welcome`)** | Botões `.opcao` planos | Cartões de escolha elevados (`--bg-surface`, raio `10px`) com destaque sutil para *"Continuar com o perfil que já existe"* quando presente |
| **Formulário (`form`)** | Inputs simples em pilha | Campos agrupados em cards lógicos; foco azul cobalto; erros em caixa de alerta semântica (`--state-error-bg`) |
| **Revisão (`review`)** | Lista corrida com `<h2>` | Cards separados por categoria com badge de contagem: *Vai ser instalado* (azul), *Com problema* (coral), *Diferente do perfil* (âmbar com checkboxes) e faixa compacta verde para *Já está certo* |
| **Espera (`busy`)** | Barra fina de 4px | Card centralizado com texto da etapa atual, barra animada em `--accent-primary` e nota tranquilizadora (*"Pode levar alguns minutos"*) |
| **Conclusão (`end`)** | Texto simples | Cabeçalho com ícone/badge semântico (`ok`, `warning`, `error`), resumo em card e ações claras no rodapé fixo |

### Compatibilidade Técnica
- Toda a evolução pode ser aplicada trocando os tokens de `app/janela/janela.css` e adicionando classes estruturais leves em `app/janela/janela.js` (como `.card`, `.badge`, `.stepper`, `.kpi-grid`), sem introduzir frameworks, bundlers ou requisições externas.
