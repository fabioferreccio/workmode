# Sistema de Design — Workmode

Especificação visual pensada para rodar 100% offline em WebView2 (Windows 11) e WebKitGTK (Ubuntu GNOME), alinhada à arquitetura leve de `app/janela/` sem dependências externas.

---

## 1. Paleta de Cores

### Modo Escuro (Principal)

| Token | Hex / Valor | Uso | Contraste (AA/AAA) |
|---|---|---|---|
| `--bg-canvas` | `#0F1218` | Fundo principal da janela | Base |
| `--bg-surface` | `#171C26` | Cards, rodapé fixo, painéis | Elevação nível 1 |
| `--bg-surface-elevated` | `#1F2633` | Hover de cards, inputs, selects | Elevação nível 2 |
| `--border-subtle` | `#2A3344` | Divisores, bordas de cards (1px) | Contorno suave |
| `--border-strong` | `#3B475E` | Borda de foco/hover em controles | Contorno ativo |
| `--text-primary` | `#F1F5F9` | Títulos, valores principais, corpo | 15,8:1 sobre canvas |
| `--text-secondary` | `#94A3B8` | Rótulos, legendas, metadados | 6,7:1 sobre canvas |
| `--text-muted` | `#64748B` | Texto desabilitado, placeholders | 3,8:1 (apenas secundário) |
| `--accent-primary` | `#3B82F6` | Botão principal, anel de foco, toggle ativo | 5,2:1 com `#FFFFFF` |
| `--accent-hover` | `#2563EB` | Hover do botão principal | 6,7:1 com `#FFFFFF` |
| `--accent-subtle` | `rgba(59, 130, 246, 0.14)` | Fundo de item selecionado / opção ativa | Destaque sutil |

### Acentos Semânticos (Bandeja, Badges, Barras e Alertas)

| Estado | Cor Principal | Fundo Suave (Badge/Card) | Texto / Ícone | Significado |
|---|---|---|---|---|
| **Ligado** (`--state-on`) | `#10B981` | `rgba(16, 185, 129, 0.14)` | `#34D399` | Ambiente ativo e pronto |
| **Pausado** (`--state-paused`) | `#F59E0B` | `rgba(245, 158, 11, 0.14)` | `#FBBF24` | Ambiente em espera / standby |
| **Desligado** (`--state-off`) | `#64748B` | `rgba(100, 116, 139, 0.16)` | `#94A3B8` | Ambiente encerrado, PC liberado |
| **Aviso** (`--state-warn`) | `#F59E0B` | `rgba(245, 158, 11, 0.12)` | `#FCD34D` | Observação ou divergência de perfil |
| **Erro / Destrutivo** (`--state-error`) | `#EF4444` | `rgba(239, 68, 68, 0.14)` | `#F87171` | Falha de operação ou ação de desligar |

### Modo Claro (Paridade Automática via `prefers-color-scheme: light`)

| Token | Hex / Valor |
|---|---|
| `--bg-canvas` | `#F6F8FA` |
| `--bg-surface` | `#FFFFFF` |
| `--bg-surface-elevated` | `#EEF2F6` |
| `--border-subtle` | `#D8E0EA` |
| `--border-strong` | `#B7C4D6` |
| `--text-primary` | `#0F172A` |
| `--text-secondary` | `#475569` |
| `--text-muted` | `#64748B` |
| `--accent-primary` | `#2563EB` |
| `--accent-hover` | `#1D4ED8` |
| `--state-on` / texto | `#059669` / `#047857` |
| `--state-paused` / texto | `#D97706` / `#B45309` |
| `--state-off` / texto | `#64748B` / `#475569` |
| `--state-error` / texto | `#DC2626` / `#B91C1C` |

---

## 2. Tipografia (100% Nativa e Offline)

Nenhuma fonte externa é carregada para manter a política de rede zero e abertura instantânea.

- **Interface (UI):** `"Segoe UI Variable Text", "Segoe UI", "Cantarell", "Ubuntu", system-ui, -apple-system, sans-serif`
- **Monoespaçada (métricas técnicas, nomes de contêiner, tags Ollama, caminhos):** `"Cascadia Mono", "Consolas", "Ubuntu Mono", ui-monospace, monospace`
- **Alinhamento numérico:** `font-variant-numeric: tabular-nums;` em todos os contadores de RAM, GB e quantidades.

### Escala Tipográfica

| Papel | Tamanho | Altura de Linha | Peso | Cor Padrão |
|---|---|---|---|---|
| Título da janela (`h1`) | `20px` | `1.3` | `600` | `--text-primary` |
| Título de seção (`h2`) | `14px` | `1.4` | `600` | `--text-primary` |
| Rótulo de KPI (micro-label) | `11px` (maiúsculas, tracking `0.05em`) | `1.3` | `600` | `--text-secondary` |
| Valor de KPI | `22px` (`tabular-nums`) | `1.2` | `600` | `--text-primary` |
| Corpo / Texto padrão | `14px` | `1.5` | `400` | `--text-primary` |
| Descrição / Ajuda (`small`) | `12.5px` | `1.45` | `400` | `--text-secondary` |
| Badge / Pill | `12px` | `1.2` | `600` | Cor semântica |

---

## 3. Espaçamento, Bordas e Movimento

Base espacial em múltiplos de **4px**:

- **Margem interna da janela (`main`):** `20px 24px`
- **Rodapé fixo (`footer`):** `14px 24px`, `border-top: 1px solid var(--border-subtle)`, fundo `--bg-surface`
- **Espaço entre seções / cards:** `12px` a `16px`
- **Padding interno de cards:** `14px 16px`
- **Raios de borda:**
  - Card / Fieldset: `10px`
  - Botões / Inputs / Selects: `8px`
  - Badges / Toggles / Barras de progresso: `999px` (pílula)
- **Transições:** `150ms ease` apenas em `background-color`, `border-color` e `transform`. Desativadas automaticamente em `@media (prefers-reduced-motion: reduce)`.

---

## 4. Componentes Base

### Botões
- **Primário (`.btn-primary`):** fundo `--accent-primary`, texto `#FFFFFF`, altura mínima `36px`, padding `8px 16px`, fonte `600`.
- **Secundário (`.btn-secondary`):** fundo `--bg-surface-elevated`, borda `1px solid var(--border-subtle)`, texto `--text-primary`. Hover eleva borda para `--border-strong`.
- **Destrutivo Contornado (`.btn-danger`):** fundo transparente, borda `1px solid rgba(239, 68, 68, 0.45)`, texto `#F87171`. Hover preenche `rgba(239, 68, 68, 0.14)`. Usado para **"Desligar ambiente…"** — nunca recebe foco inicial automático.
- **Foco acessível:** `:focus-visible { outline: 2px solid var(--accent-primary); outline-offset: 2px; }`.

### Cards e Listas de Recursos
- Fundo `--bg-surface`, borda `1px solid var(--border-subtle)`, raio `10px`.
- Cabeçalho de card com título à esquerda e contador em pílula neutra à direita (ex.: `Contêineres ativos` `[3]`).
- Linhas internas separadas por `1px solid var(--border-subtle)` com padding vertical `9px` e `overflow-wrap: anywhere`.

### Badges de Estado
- Pílula (`border-radius: 999px`), padding `3px 10px`, ponto circular de `6px` à esquerda seguido do texto:
  - `● Ligado` (esmeralda)
  - `● Pausado` (âmbar)
  - `● Desligado` (ardósia)
  - `● Atenção` (âmbar)
  - `● Erro` (vermelho coral)

### Toggle Switch e Cartões de Escolha (Radio Cards)
- **Toggle Switch:** `40px × 22px`, trilha `--border-strong` quando desligado e `--accent-primary` quando ligado; botão interno `16px` branco.
- **Radio Cards:** cartões clicáveis em grade de 2 colunas com título em negrito e legenda explicativa. O item selecionado recebe borda `--accent-primary` e fundo `--accent-subtle`.

---

## 5. Tokens CSS de Referência

Base direta para evolução do `app/janela/janela.css` (mantendo compatibilidade com variáveis semânticas):

```css
:root {
  color-scheme: dark light;
  --bg-canvas: #0f1218;
  --bg-surface: #171c26;
  --bg-surface-elevated: #1f2633;
  --border-subtle: #2a3344;
  --border-strong: #3b475e;
  --text-primary: #f1f5f9;
  --text-secondary: #94a3b8;
  --text-muted: #64748b;

  --accent-primary: #3b82f6;
  --accent-hover: #2563eb;
  --accent-subtle: rgba(59, 130, 246, 0.14);

  --state-on: #10b981;
  --state-on-bg: rgba(16, 185, 129, 0.14);
  --state-on-text: #34d399;

  --state-paused: #f59e0b;
  --state-paused-bg: rgba(245, 158, 11, 0.14);
  --state-paused-text: #fbbf24;

  --state-off: #64748b;
  --state-off-bg: rgba(100, 116, 139, 0.16);
  --state-off-text: #94a3b8;

  --state-error: #ef4444;
  --state-error-bg: rgba(239, 68, 68, 0.14);
  --state-error-text: #f87171;

  --radius-card: 10px;
  --radius-control: 8px;
  --radius-pill: 999px;
}

@media (prefers-color-scheme: light) {
  :root {
    --bg-canvas: #f6f8fa;
    --bg-surface: #ffffff;
    --bg-surface-elevated: #eef2f6;
    --border-subtle: #d8e0ea;
    --border-strong: #b7c4d6;
    --text-primary: #0f172a;
    --text-secondary: #475569;
    --text-muted: #64748b;

    --accent-primary: #2563eb;
    --accent-hover: #1d4ed8;
    --accent-subtle: rgba(37, 99, 235, 0.10);

    --state-on: #059669;
    --state-on-bg: rgba(5, 150, 105, 0.12);
    --state-on-text: #047857;

    --state-paused: #d97706;
    --state-paused-bg: rgba(217, 119, 6, 0.12);
    --state-paused-text: #b45309;

    --state-off: #64748b;
    --state-off-bg: rgba(100, 116, 139, 0.12);
    --state-off-text: #475569;

    --state-error: #dc2626;
    --state-error-bg: rgba(220, 38, 38, 0.12);
    --state-error-text: #b91c1c;
  }
}
```
