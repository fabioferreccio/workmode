# Arquitetura de Informação e UX/UI — Workmode v0.6.0

Evolução das janelas **Detalhes** e **Configurações** para a v0.6.0, mantendo 100% de aderência ao sistema de design (*O Interruptor de Precisão*, em [design-system.md](design-system.md)) e à arquitetura leve offline de `app/janela/`.

---

## 1. Diagnóstico da v0.5.0 e Objetivo do Redesenho

No uso real da v0.5.0 em janela maximizada e média, o layout atual apresentou dois limites estruturais:

1. **Pilha vertical única com rolagem excessiva:** KPIs, maiores consumidores de memória, contêineres, sessões e modelos Ollama ficam empilhados em sequência, escondendo informações importantes abaixo da dobra mesmo em telas 1080p.
2. **Esticamento horizontal em janela maximizada:** sem `max-width` no conteúdo, rótulos à esquerda e valores à direita ficam separados por mais de 1.500 px, dificultando a leitura rápida.

Com a entrada de quatro novas capacidades na v0.6.0 (**GPU/VRAM NVIDIA**, **ações granulares**, **compactação de disco `.vhdx`** e **automação por rotina/ociosidade + múltiplos perfis**), empilhar novos cards agravaria o problema.

### Solução Adotada
- **Contêiner centralizado com largura legível:** `max-width: 1040px; margin: 0 auto; width: 100%;` dentro de `<main>`. Funciona de forma natural em janela média (`820 × 640 px`) e permanece equilibrado quando maximizado.
- **Hierarquia fixa + navegação por abas:** informações vitais ficam sempre visíveis no topo (cabeçalho compacto com troca rápida de perfil + tripé de hardware em 3 KPIs lado a lado); o conteúdo detalhado é organizado em **4 abas** com contadores discretos, eliminando rolagem desnecessária na visão padrão.

---

## 2. Janela "Detalhes" (v0.6.0)

- **Dimensão inicial sugerida:** `820 × 640 px` (mínimo `640 × 520 px`), redimensionável e confortável quando maximizada.

### Estrutura Persistente (sempre visível)

```
┌──────────────────────────────────────────────────────────────────────────┐
│ [w] Workmode — Detalhes                                          [─ □ ×] │
├──────────────────────────────────────────────────────────────────────────┤
│  ● Ligado   [ Perfil: principal ▾ ]   Atualizado às 21:00   [>_ Terminal] [↻]│
│                                                                          │
│  ┌────────────────────┐ ┌────────────────────┐ ┌───────────────────────┐ │
│  │ MEMÓRIA DA VM      │ │ MEMÓRIA LIVRE PC   │ │ GPU / VRAM (NVIDIA)   │ │
│  │ 3,1 GB / 12 GB     │ │ 14,7 GB de 31,5 GB │ │ 5,2 GB / 12 GB        │ │
│  │ ████░░░░░░░░░░░░░░ │ │ █████████░░░░░░░░░ │ │ ████████░░░░░░░░░░░░░ │ │
│  │ ~1,4 GB liberáveis │ │ Disponível p/ uso  │ │ 4,7 GB recuperáveis   │ │
│  └────────────────────┘ └────────────────────┘ └───────────────────────┘ │
│                                                                          │
│  [ Visão geral ]  [ Memória & Processos ]  [ Contêineres & Modelos (4) ] │
│  [ Disco & Manutenção ]                                                  │
├──────────────────────────────────────────────────────────────────────────┤
│                        < Conteúdo da aba ativa >                         │
├──────────────────────────────────────────────────────────────────────────┤
│ ⚙ Configurações · ⏱ Pausa em 30 min          [ Pausar ] [Desligar amb.…] │
└──────────────────────────────────────────────────────────────────────────┘
```

### Detalhamento da Estrutura Persistente

1. **Cabeçalho compacto:**
   - **Badge de estado:** `● Ligado` (esmeralda), `● Pausado` (âmbar), `● Desligado` (ardósia) ou `● Atenção` (âmbar).
   - **Troca rápida de perfil:** seletor compacto (`Perfil: principal ▾`) diretamente no cabeçalho. Ao selecionar outro perfil com o ambiente ligado, exibe confirmação rápida informando se há diferença de recursos que exige reiniciar o ambiente.
   - **Horário da última consulta + ações rápidas do cabeçalho:**
     - Botão secundário **`>_ Terminal`** (`aria-label="Abrir terminal nos projetos"`): abre o terminal Linux diretamente na pasta de projetos (`workspace`) configurada no perfil ativo. Fica habilitado quando o ambiente está **Ligado** (no Linux nativo, sempre que o perfil definir a pasta), acessível de qualquer aba.
     - Botão **`Atualizar`**: dispara consulta completa sob demanda.
   - **Faixa de retorno / aviso (condicional):** aparece discretamente abaixo do cabeçalho para observações do `core` ou resultado de uma ação recente (ex.: *"Memória liberada: VM 3,1 GB → 1,8 GB (-1,3 GB)"*, com botão `×` para dispensar).

2. **Tripé de Hardware (3 KPIs lado a lado):**
   - Grade `repeat(3, minmax(0, 1fr))` com `gap: 12px` (quebra para 2 colunas abaixo de `680px`).
   - **Card 1 — Memória da VM:** uso atual em GB + limite do perfil + barra semântica (esmeralda `< 70%`, âmbar `70–89%`, coral `>= 90%`) + legenda com estimativa de cache Linux liberável.
   - **Card 2 — Memória livre no PC:** valor livre em destaque + total do sistema + barra de ocupação do host.
   - **Card 3 — GPU / VRAM (NVIDIA):** consumo atual de VRAM / total da GPU + barra semântica + legenda objetiva com quanto volta ao descarregar modelos ou desligar (ex.: *"4,7 GB recuperáveis ao descarregar"*).
     - *Sem GPU NVIDIA ou indisponível:* mantém o card estável em tom neutro (`Indisponível` / *"Nenhuma GPU NVIDIA detectada"*), preservando a simetria da grade.

3. **Barra de Abas (`role="tablist"`):**
   - Estilo *underline* ou *segmented pill* discreto (`border-bottom: 1px solid var(--border-subtle)`), acessível por teclado (`ArrowLeft` / `ArrowRight`).
   - Exibe contadores sutis apenas quando relevantes (ex.: `Contêineres & Modelos 4`), permitindo leitura imediata sem abrir cada aba.

4. **Rodapé fixo:**
   - **Esquerda:** botão discreto `Configurações` + indicador compacto da automação ativa (ex.: `Pausa em 30 min sem uso`), que leva diretamente à aba de automação ao clicar.
   - **Direita:** ações globais conforme o estado (`Pausar` + `Desligar ambiente…` quando ligado; `Retomar` + `Desligar ambiente…` quando pausado; botão primário `Ligar ambiente` quando desligado).

---

### Conteúdo das 4 Abas de "Detalhes"

#### Aba 1: `Visão geral` *(padrão ao abrir — cabe inteira sem rolagem)*

Grade de 2 colunas equilibradas (`1fr 1fr`, `gap: 14px`):

- **Coluna esquerda — Atividade atual:**
  - **Card "Sessões abertas" `[4]`:** lista compacta com nome, quantidade agrupada e tipo (`terminal`, `sessão`). Se houver muitas, exibe as 4 principais com link `Ver todas`. Quando vazio (`0`) com ambiente ligado, exibe atalho discreto *"Nenhuma sessão aberta — Abrir terminal nos projetos"*.
  - **Card "Contêineres e modelos":** resumo em duas linhas clicáveis (`3 contêineres Docker ativos` · `1 modelo Ollama carregado — 4,7 GB VRAM`) com botão sutil `Gerenciar →` que ativa a Aba 3.
- **Coluna direita — Saúde e ações rápidas:**
  - **Card "Maiores consumidores (Top 3)":** prévia compacta dos 3 processos com maior uso de RAM + botão secundário **`Liberar memória`** no cabeçalho do card + link `Ver todos →` (ativa a Aba 2).
  - **Card "Disco do WSL (`.vhdx`)":** barra compacta mostrando tamanho atual no `C:` (ex.: `42,8 GB`) e botão `Compactar… →` (ativa a Aba 4).

*Estado "Ambiente desligado":* substitui o miolo das abas de execução por um estado vazio positivo e calmo (*"Ambiente desligado — toda a memória e VRAM estão livres no seu PC"*), mantendo a aba **Disco & Manutenção** totalmente acessível para compactação do `.vhdx`.

---

#### Aba 2: `Memória & Processos` *(diagnóstico e ação granular em processos)*

- **Faixa superior de ação segura:** resumo do cache liberável + botão **`Liberar memória`** com legenda clara (*"Não fecha aplicativos nem sessões; apenas libera cache ocioso."*).
- **Grade de 2 colunas (`1fr 1fr`):**
  - **Esquerda — No ambiente (WSL):** lista dos maiores consumidores com ponto semântico, nome em monoespaçada, consumo em `tabular-nums` e ação granular **`Encerrar`** alinhada à direita.
  - **Direita — No Windows** *(no Linux: **No resto do PC**)*: mesma estrutura limpa e alinhada.
- **Regra de confirmação segura para `Encerrar`:**
  - Processos críticos do sistema não exibem botão `Encerrar`.
  - Ao clicar em `Encerrar`, abre-se uma **barra de confirmação inline** (ou diálogo leve) destacando o nome do processo, origem (`WSL` ou `Windows`) e RAM estimada a recuperar, com **`Cancelar` como foco inicial** e `Encerrar processo` em estilo destrutivo contornado (`.btn-danger`).

---

#### Aba 3: `Contêineres & Modelos` *(controle granular de Docker e Ollama)*

Grade de 2 colunas em janelas largas (`>= 780px`), empilhando suavemente em janelas estreitas:

- **Card "Contêineres Docker" `[N]`:**
  - Cada linha exibe: ponto verde de status, nome do contêiner (monoespaçada), imagem/tempo ativo em `--text-secondary` e botão secundário **`Parar`**.
  - Ao clicar em `Parar`: confirmação segura inline (`Parar "postgres-dev"?` `[ Cancelar ]` `[ Parar contêiner ]`), exibindo estado de espera na própria linha até concluir e atualizar os contadores.
  - Estado vazio: linha calma *"Nenhum contêiner em execução"*.
- **Card "Ollama" `[● Ligado]` `[N]`:**
  - **Cabeçalho com controle do servidor:** exibe o estado real do servidor Ollama (`● Ligado` em esmeralda ou `● Desligado` em ardósia) e botão secundário sob demanda à direita:
    - **`Parar servidor`** (quando ligado): se houver modelos carregados, exibe confirmação inline segura informando que o servidor será encerrado e a VRAM devolvida (`Cancelar` com foco inicial).
    - **`Ligar servidor`** (quando desligado): sobe o servidor Ollama sob demanda sem mexer no restante do ambiente.
  - **Lista de modelos carregados (quando servidor ligado):** cada linha exibe ponto de status, tag do modelo (monoespaçada, ex.: `qwen2.5-coder:7b`), badge de VRAM (`4,7 GB VRAM`) e ação individual **`Descarregar`** (libera a VRAM imediatamente mantendo o servidor pronto).
  - **Estados vazios:**
    - Servidor ligado, sem modelos: *"Servidor pronto — nenhum modelo carregado na GPU"*.
    - Servidor desligado: *"Servidor Ollama desligado — memória e VRAM livres"*.

---

#### Aba 4: `Disco & Manutenção` *(fluxo guiado de compactação `.vhdx`)*

Card principal dedicado à recuperação de espaço do disco virtual do WSL no `C:` (no Linux nativo, esta aba é ocultada ou substituída por status de espaço em disco do Docker).

- **Resumo do disco:** caminho abreviado do `.vhdx`, tamanho atual alocado no `C:` (ex.: `42,8 GB`) e espaço livre atual no drive `C:`.
- **Estados do fluxo guiado:**
  1. **Bloqueio de segurança (ambiente ligado ou pausado):**
     - Faixa de aviso em `--state-paused-bg`: *"Para compactar o disco virtual com segurança, o ambiente precisa estar desligado."*
     - Ação primária segura: botão **`Desligar ambiente para compactar…`** (aciona o fluxo padrão de confirmação do `off`; nunca compacta disco montado).
  2. **Pronto para compactar (ambiente desligado):**
     - Faixa informativa calma explicando que nenhum arquivo dentro do Linux é removido e que a operação pode levar alguns minutos.
     - Botão primário **`Compactar disco (.vhdx)`**.
  3. **Compactando (em andamento):**
     - Barra de progresso indeterminada + texto da etapa atual (*"Compactando disco virtual do WSL…"*); todas as ações do rodapé e troca de perfil ficam travadas até concluir.
  4. **Concluído (resultado antes → depois):**
     - Card de sucesso em `--state-on-bg` destacando **`42,8 GB → 29,1 GB`** e badge **`13,7 GB devolvidos ao C:`**.

---

## 3. Janela "Configurações" (v0.6.0)

Para acomodar **Automação** e **Múltiplos Perfis** sem criar formulário extenso com rolagem, a janela adota **3 abas limpas** no mesmo padrão visual de Detalhes.

- **Dimensão sugerida:** `640 × 540 px` (mínimo `540 × 460 px`).

### Estrutura com 3 Abas

```
┌──────────────────────────────────────────────────────────────────┐
│ [w] Workmode — Configurações                             [─ □ ×] │
├──────────────────────────────────────────────────────────────────┤
│  [ Geral ]     [ Automação ]     [ Perfis (3) ]                  │
├──────────────────────────────────────────────────────────────────┤
│                      < Conteúdo da aba ativa >                   │
├──────────────────────────────────────────────────────────────────┤
│                                [ Cancelar ] [ Salvar alterações ]│
└──────────────────────────────────────────────────────────────────┘
```

#### Aba 1: `Geral`
- **Card "Inicialização":**
  - Toggle `Abrir com o Windows` *(Linux: `Abrir ao entrar na conta`)* com descrição curta.
  - Radio cards `Ao iniciar o computador`:
    - `Começar desligado (Recomendado)` — *"Mantém o PC leve até você ligar com 1 clique."*
    - `Ligar ambiente automaticamente` — *"Inicia WSL, Docker e serviços logo ao entrar."*
  - Quando `Abrir com o Windows` estiver desativado, os radio cards ficam atenuados (`opacity: 0.55`) com nota curta explicando a dependência.
- **Card "Ollama no Windows"** *(exibido no Windows quando o perfil usa Ollama)*:
  - Posicionado em `Geral` (junto à inicialização do sistema), mantendo a aba `Automação` dedicada exclusivamente a regras por tempo e rotina.
  - Radio cards de controle de ciclo:
    - **`Controlado pelo Workmode (Recomendado)`** — *"Desativa a inicialização automática do Ollama no Windows; liga o servidor ao ligar o ambiente e encerra ao desligar."*
    - **`Iniciar com o Windows`** — *"Mantém o comportamento padrão do Ollama, independente do Workmode."*
  - **Aviso de integridade (condicional):** se uma atualização futura do instalador oficial do Ollama recriar o atalho de inicialização automática (`Startup`/`Run`) no Windows, exibir faixa compacta em `--state-paused-bg`: *"O instalador do Ollama reativou a inicialização automática com o Windows."* com botão **`Desativar novamente`**.

#### Aba 2: `Automação`
Organizada em dois cards claros com padrões conservadores e seguros:

- **Card "Por ociosidade":**
  - Toggle `Ativar ação por ociosidade`.
  - Seletor de tempo sem atividade: chips/select (`15 min`, `30 min` [padrão], `60 min`, `120 min`).
  - **O que fazer ao atingir o tempo** (2 radio cards):
    - **`Apenas pausar (Padrão)`** — *"Mantém tudo pronto e libera recursos ociosos sem encerrar sessões."*
    - **`Desligar ambiente`** — *"Encerra WSL, Docker e modelos para devolver toda a RAM e VRAM."*
  - **Trava de segurança (visível quando `Desligar ambiente` está selecionado):**
    - Regra padrão ativa: *"Só desliga se não houver sessões abertas."*
    - Checkbox explícito (desmarcado por padrão, com borda/aviso âmbar): `Permitir desligar mesmo com sessões abertas` — legenda *"Pode interromper terminais ou tarefas em andamento."*
- **Card "Por horário (Rotina)":**
  - Toggle `Agendar rotina diária`.
  - Controles em linha: horário (ex.: `19:00`), frequência (`Seg–Sex` / `Todos os dias`) e ação (`Pausar` [padrão] ou `Desligar se sem sessões`).

#### Aba 3: `Perfis`
- **Lista de perfis conhecidos:** cada item em linha/card mostra nome do perfil, resumo rápido (`12 GB RAM · GPU`), badge de estado (`Ativo` em azul/esmeralda, `Válido` ou `Inválido`) e botão **`Ativar`** (1 clique) nos perfis inativos.
- **Barra de ações:** `Escolher arquivo de perfil…` (seletor nativo) e botão destacado `+ Criar novo perfil` (abre o assistente de criação).
- **Rodapé fixo:** `Cancelar` + `Salvar alterações` (habilitado apenas quando houver alteração pendente).

---

## 4. Atalho "Abrir terminal nos projetos" no Menu da Bandeja

Para acesso rápido no dia a dia sem precisar abrir nenhuma janela, o menu da bandeja ganha o item **`Abrir terminal nos projetos`** posicionado no topo do bloco de utilitários (logo abaixo das ações de ciclo e acima de `Ver detalhes…`):

```
 Ligado · VM 3,1 GB · livres 14,7 GB
 ─────────
 Pausar
 Desligar ambiente…
 ─────────
 Abrir terminal nos projetos       ← abre o terminal Linux na pasta workspace do perfil
 Ver detalhes…
 Configurações…
 Preparar este computador…
 ─────────
 Sair (o ambiente continua como está)
```

- **Disponibilidade:** ativo quando o ambiente está **Ligado** (ou, no Linux nativo, sempre que houver perfil válido com pasta de projetos). Quando o ambiente está **Desligado** no Windows, fica desabilitado ou oculto para não acordar o WSL sem confirmação explícita.
- **Comportamento:** abre o terminal preferido do sistema diretamente no diretório de projetos definido no perfil ativo.

---

## 5. Diretrizes de Implementação Incremental em `app/janela/`

- **Zero dependências externas:** abas (`role="tablist"`, `role="tab"`, `role="tabpanel"`), confirmações inline e seletores funcionam com HTML semântico, CSS Grid/Flex e JS puro (`textContent` exclusivo, sem HTML interpolado).
- **Novos tokens/classes sugeridos para `janela.css`:**
  - `.container` (`max-width: 1040px; margin: 0 auto; width: 100%;`)
  - `.kpi-grid-3` (`grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px;`)
  - `.split-2` (`grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 14px;`)
  - `.tabs` / `.tab[aria-selected="true"]` (indicador inferior em `--accent-primary`)
  - `.inline-confirm` (faixa compacta de confirmação segura com foco padrão em `Cancelar`)
- **Acessibilidade e responsividade:**
  - Todas as ações destrutivas (`Encerrar`, `Parar`, `Desligar ambiente…`) mantêm `Cancelar` como foco inicial.
  - Em telas menores que `680px`, `.kpi-grid-3` e `.split-2` colapsam suavemente sem estouro horizontal.
  - Respeita `prefers-color-scheme: light` e `prefers-reduced-motion: reduce`.
