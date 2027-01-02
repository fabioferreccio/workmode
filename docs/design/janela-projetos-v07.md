# Especificação Visual e UX/UI — Janela "Projetos" (Workmode v0.7.0)

Especificação da nova janela independente **Projetos** (processo próprio sob demanda, descartado ao fechar), 100% alinhada ao sistema de design (*O Interruptor de Precisão*, em [design-system.md](design-system.md)), à organização da v0.6.0 ([janelas-v06.md](janelas-v06.md)) e à arquitetura de **Compound Components em JS puro** de `app/janela/`.

## Ajustes na implementação
Onde a janela e este texto diferem, vale esta tabela e a [decisão 0029](../decisoes/0029-projetos-git.md).

| Ponto | Como ficou |
|---|---|
| Projeto ilegível | Também aparece na lista, com "não foi possível ler" e o motivo. O terminal continua disponível; o lazygit, não |
| Sem branch | "commit solto" e o código curto no lugar da branch |
| Pasta | Sempre `~/projetos`, e não a pasta do perfil. O rodapé mostra esse caminho |
| Filtros | Botões com estado (`aria-pressed`), e não abas: não trocam de painel |
| Contagens e ordem | Vêm prontas do programa. A página só filtra |
| Abrir | A página devolve o caminho, e o programa só aceita o que está na última lista lida |
| Nenhum projeto | Sem botão para as configurações: a pasta não depende do perfil |
| Desligado | "Ligar ambiente" só no rodapé, como nas outras janelas |
| Andamento | No rodapé, como nas outras janelas |
| Ao voltar | Lê de novo se a pessoa abriu algo por ela, sem mexer na busca, no foco nem na rolagem |

---

## 1. Propósito e Regras de Comportamento

A janela **Projetos** oferece uma visão panorâmica e imediata de todos os repositórios Git dentro da pasta `workspace` configurada no perfil ativo, permitindo abrir `lazygit` ou um terminal diretamente na pasta de qualquer projeto com 1 clique.

### Regras Invioláveis
1. **Somente leitura do Git e zero rede:** nunca executa `fetch`, `pull`, `push` ou `commit`. Lê apenas o estado local (`HEAD`, branch, modificados, preparados/staged, não rastreados e conflitos).
2. **Não acorda o WSL sozinho:** no Windows, se o ambiente estiver **Desligado**, a janela **não** consulta repositórios dentro do WSL — exibe um estado vazio claro com botão `Ligar ambiente`.
3. **Sem vazamento de dados sensíveis:** caminhos completos fora da pasta do workspace, URLs de remotos com credenciais, e-mails ou mensagens de commit nunca entram em logs ou testes.
4. **Leve e acessível por teclado:** navegação fluida com `/`, `Tab`, `Esc` e `Enter`, sem frameworks nem requisições externas.

---

## 2. Acesso pelo Menu da Bandeja

No menu da bandeja (Windows 11 e Ubuntu GNOME), **Projetos…** entra no bloco de utilitários logo abaixo de `Abrir terminal nos projetos` e acima de `Ver detalhes…`:

```
 Ligado · VM 3,1 GB · livres 14,7 GB
 ─────────
 Pausar
 Desligar ambiente…
 ─────────
 Abrir terminal nos projetos
 Projetos…                         ← abre a janela independente de repositórios Git
 Ver detalhes…
 Configurações…
 Preparar este computador…
 ─────────
 Sair (o ambiente continua como está)
```

- **Disponibilidade na bandeja:** `Projetos…` fica sempre visível com um perfil válido. Se clicado com o ambiente **Desligado** no Windows, abre normalmente exibindo o estado calmo de ambiente desligado (sem acordar o WSL automaticamente).

---

## 3. Anatomia da Janela "Projetos"

- **Dimensão inicial sugerida:** `860 × 640 px` (mínimo `660 × 500 px`), redimensionável, com conteúdo centralizado em `max-width: 1040px`.

```
┌────────────────────────────────────────────────────────────────────────────┐
│ [w] Workmode — Projetos                                            [─ □ ×] │
├────────────────────────────────────────────────────────────────────────────┤
│  ● Ligado   Perfil: principal · 9 repositórios · 22:00        [↻ Atualizar]│
│                                                                            │
│  [ 🔍 Filtrar por nome ou área… (/)  ]   [ Todos 9 | Alterados 3 | Conf. 1]│
│  Áreas:  [ Todas ]  [ pessoal (4) ]  [ sandbox (2) ]  [ trabalho (3) ]     │
│                                                                            │
│  ┌─ trabalho ──────────────────────────────────────────────────────── [3] ┐│
│  │ ● api-pagamentos   main          ● Conflito (2)    [lazygit] [>_ Term.]││
│  │ ● portal-web       feat/checkout  ~3  +1           [lazygit] [>_ Term.]││
│  │ ● billing-worker   main           Limpo            [lazygit] [>_ Term.]││
│  └────────────────────────────────────────────────────────────────────────┘│
│                                                                            │
│  ┌─ pessoal ───────────────────────────────────────────────────────── [4] ┐│
│  │ ● workmode         feat/v07       ~2  ?1           [lazygit] [>_ Term.]││
│  │ ● dotconfig        main           Limpo            [lazygit] [>_ Term.]││
│  └────────────────────────────────────────────────────────────────────────┘│
├────────────────────────────────────────────────────────────────────────────┤
│  Leitura local · sem rede · workspace/                           [ Fechar ]│
└────────────────────────────────────────────────────────────────────────────┘
```

---

## 4. Detalhamento de Cada Zona

### 4.1. Cabeçalho Persistente
- **Esquerda:** badge de estado do ambiente (`● Ligado`, `● Pausado`, `● Desligado`) + nome do perfil ativo + contagem total de repositórios descobertos + horário da última leitura.
- **Direita:** botão secundário **`↻ Atualizar`** (reexecuta a leitura local sob demanda).
- **`Banner` condicional (abaixo do cabeçalho):** usado para avisos não bloqueantes (ex.: *"Um repositório não pôde ser lido"* ou *"lazygit não encontrado neste ambiente"*), sempre dispensável.

### 4.2. Barra de Busca e Filtros (duas camadas limpas)
1. **Linha principal (Flex horizontal, quebra suavemente abaixo de `720px`):**
   - **Busca rápida (`Field`):** input com placeholder *"Filtrar por nome ou área…"* e dica sutil de atalho `/`. Filtra instantaneamente em memória por nome do repositório, nome da área ou nome da branch. Botão interno `×` aparece quando há texto.
   - **Filtro de estado (`Tabs` / segmented pills):**
     - `Todos` `[N]`
     - `Com alterações` `[N]` (inclui modificados, staged, untracked e conflitos)
     - `Conflitos` `[N]` (exibe contador em coral `--state-error-text` quando `> 0`; oculta destaque quando `0`)
2. **Linha secundária de Áreas (chips compactos, exibida quando há 2 ou mais áreas):**
   - `Todas` (ativo por padrão) + um chip por subpasta de área descoberta no workspace (ex.: `pessoal (4)`, `sandbox (2)`, `trabalho (3)`).
   - Permite isolar instantaneamente projetos de uma única área sem misturar contexto visual.

### 4.3. Agrupamento por Área e Ordenação Inteligente
- Cada área é renderizada em seu próprio **`Card`** (`--bg-surface`, borda `1px solid var(--border-subtle)`, raio `10px`), com o nome da área em destaque (`h2`) à esquerda e o contador de repositórios visíveis à direita.
- Repositórios soltos diretamente na raiz do `workspace` (fora de subpastas de área) aparecem em um grupo discreto `Raiz`.
- **Ordenação padrão dentro de cada área (foco no que pede atenção):**
  1. Repositórios com **conflito** no topo
  2. Repositórios **com alterações pendentes**
  3. Repositórios **limpos** (ordem alfabética como critério de desempate em cada grupo)

### 4.4. Anatomia da Linha de Projeto (`List.Item`)

Cada linha tem altura confortável (`min-height: 52px`, padding `10px 16px`) e 3 zonas alinhadas horizontalmente:

| Zona | Conteúdo | Estilo e Semântica |
|---|---|---|
| **1. Identidade** | Ponto de status (`6px`) + **Nome do repositório** + **Badge de branch** | Ponto coral (`--state-error`) se conflito, âmbar (`--state-paused`) se alterado, esmeralda (`--state-on`) se limpo. Nome em `14px` seminegrito (`--text-primary`). Branch em pílula neutra monoespaçada (`12px`, `--bg-surface-elevated`, truncada com `title` se longa). |
| **2. Resumo Git** | Alerta de conflito ou contadores compactos de pendências | **Conflito:** pílula coral `● Conflito (N)` com alta visibilidade. **Alterações:** chips compactos `tabular-nums` com `aria-label` descritivo: `~N` modificados (`--state-paused-text`), `+N` preparados/staged (`--state-on-text`), `?N` novos/untracked (`--text-secondary`). **Sem alterações:** rótulo calmo `Limpo` em `--text-muted`. |
| **3. Ações 1-clique** | Botões **`Abrir lazygit`** e **`>_ Terminal`** | Botões secundários compactos (`height: 30px`, `padding: 4px 10px`, `12.5px`). Abrem diretamente na pasta daquele repositório. Em telas estreitas (`< 720px`), `Abrir lazygit` pode encurtar para `lazygit` mantendo `aria-label="Abrir lazygit em <repo>"`. |

- **Destaque de conflito:** linhas com conflito recebem borda esquerda sutil de `3px solid var(--state-error)` e leve fundo `rgba(239, 68, 68, 0.05)` para leitura imediata sem poluir o restante da lista.

### 4.5. Rodapé Fixo
- **Esquerda:** legenda discreta `Leitura local · sem rede` + indicador curto da raiz (`workspace/`).
- **Direita:** botão secundário **`Fechar`** (quando o ambiente está ligado/pausado) ou botão primário **`Ligar ambiente`** + `Fechar` (quando desligado no Windows).

---

## 5. Estados da Janela

| Estado | Apresentação Visual | Ação Principal |
|---|---|---|
| **Ambiente desligado (Windows)** | `Card` centralizado com ícone apagado, título *"Ambiente desligado"*, texto *"O Workmode não liga o WSL sozinho ao abrir Projetos. Ligue o ambiente para consultar os repositórios Git."* | Botão primário **`Ligar ambiente`** (no card e no rodapé) |
| **Carregando / Atualizando** | `Meter` indeterminado no topo da área de conteúdo + texto *"Lendo repositórios do workspace…"* | Botão `Atualizar` desabilitado durante a leitura |
| **Nenhum resultado para o filtro** | `Card` calmo: *"Nenhum repositório corresponde aos filtros atuais."* | Botão secundário **`Limpar filtros`** |
| **Nenhum repositório encontrado** | `Card` informativo explicando que nenhum diretório `.git` foi encontrado na pasta `workspace` do perfil ativo | Botão secundário **`Abrir configurações`** |
| **`lazygit` indisponível** | `Banner` discreto no topo (*"lazygit não encontrado neste ambiente — o atalho de terminal continua disponível."*). Botão `Abrir lazygit` desabilitado com `title` explicativo | **`>_ Terminal`** segue 100% ativo |

---

## 6. Arquitetura com Compound Components em JS Puro (`app/janela/`)

A janela **Projetos** deve ser construída exclusivamente sobre os Compound Components compartilhados de `app/janela/` (zero dependências externas, `textContent` exclusivo):

| Componente | Uso na Janela "Projetos" | Atributos / Acessibilidade |
|---|---|---|
| `Banner` | Avisos de leitura parcial, `lazygit` ausente ou retorno de abertura de terminal/lazygit | `role="status"` (informativo) ou `role="alert"` (erro), botão dispensar com `aria-label` |
| `Field` | Campo de busca rápida por nome/área/branch com ícone e botão limpar | `type="search"`, `aria-label="Filtrar repositórios"`, atalho `/` foca o campo; `Esc` limpa |
| `Tabs` | Filtro por estado (`Todos`, `Com alterações`, `Conflitos`) e seletor de áreas | `role="tablist"`, `role="tab"`, `aria-selected`, navegação por `ArrowLeft`/`ArrowRight` |
| `Card` | Agrupador de cada área (`pessoal`, `sandbox`, `trabalho`) e estados vazios | Cabeçalho com `h2` + pill de contagem no slot `Card.Header` |
| `List` / `List.Item` | Lista de repositórios dentro de cada área | `role="list"` / `role="listitem"`, `aria-label` completo nos chips `~`, `+`, `?` e nos botões de ação |
| `Meter` | Barra indeterminada durante a leitura inicial ou `Atualizar` | `role="progressbar"`, `aria-label="Lendo repositórios"`, respeita `prefers-reduced-motion` |
| `Confirm` | Reservado para confirmação leve caso o usuário acione `Ligar ambiente` ou troque de perfil (não há confirmação destrutiva nesta tela, pois é somente leitura) | Foco inicial seguro em `Cancelar` quando aplicável |

### Atalhos de Teclado
- **`/`**: foca instantaneamente o campo de busca (quando fora de inputs).
- **`Esc`**: limpa o texto da busca se preenchido; caso contrário, fecha a janela.
- **`F5` ou `Ctrl+R`**: dispara `Atualizar` (respeitando bloqueio enquanto já está lendo).

### Contrato de Dados (Front-end sem Regras)
O back-end (`core/` + `platform/`) envia um payload somente leitura já agrupado ou com o campo `area` por item:
- `env_state`: `"on" | "paused" | "off"`
- `profile_name`, `workspace_label`, `updated_at`, `has_lazygit`
- `repos`: lista de `{ area, name, branch, conflicts, modified, staged, untracked, rel_path }`
- Ações enviadas pelo front-end via comando único: `refresh`, `open_lazygit(rel_path)`, `open_terminal(rel_path)`, `turn_on`, `open_settings`, `close`.
