# Logo e Iconografia da Bandeja — Workmode

## 1. Anatomia da Marca

- **Símbolo principal ([`assets/logo.svg`](assets/logo.svg)):** *squircle* escuro (`#151B28 → #0E131D`, borda `#2A3344`) contendo a cápsula horizontal do interruptor de trabalho com o ponto ativo em verde-esmeralda (`#10B981 → #2DD4BF`) à direita e um chevron minimalista (`>`) à esquerda.
- **Assinatura horizontal:** ícone à esquerda + wordmark **Workmode** em sans-serif geométrica seminegrito (`#F1F5F9` no fundo escuro, `#0F172A` no fundo claro), com margem de respiro mínima equivalente a 50% da largura do ícone.

### Onde usar cada versão

| Contexto | Tamanho | Versão |
|---|---|---|
| Instalador Windows (`.exe` / NSIS), atalho `.desktop`, README | `128×128` a `512×512` | Ícone completo com *squircle* (`logo.svg`) |
| Barra de título das janelas / Alt+Tab | `24×24` e `32×32` | Ícone completo com *squircle* simplificado (`logo-pequena.svg`) |
| Bandeja do sistema (Windows 11 e GNOME) | `16×16` e `32×32` (HiDPI) | **Glifo sem moldura** (apenas a cápsula do interruptor, maximizando a área útil de pixels) |

---

## 2. Regras para 16×16 na Bandeja

Em `16×16` pixels, qualquer detalhe fino vira ruído e a moldura externa rouba 4 pixels de cada lado. Por isso, o ícone da bandeja remove o *squircle* e ocupa `14×10 px` centralizados na grade de `16×16`, com traço de `1.5px` a `2px` alinhado à grade inteira.

Além da cor, **cada estado muda também a geometria**, garantindo leitura acessível mesmo para daltonismo ou barras monocromáticas:

| Estado | Geometria na grade 16×16 | Cor Principal | Arquivo SVG de Referência |
|---|---|---|---|
| **Ligado** | Cápsula preenchida com pino sólido à **direita** | `#10B981` (Esmeralda) | [`assets/tray-ligado.svg`](assets/tray-ligado.svg) |
| **Pausado** | Cápsula com **duas barras verticais de pausa** ao centro | `#F59E0B` (Âmbar) | [`assets/tray-pausado.svg`](assets/tray-pausado.svg) |
| **Desligado** | Cápsula apenas **contornada** com pino à **esquerda** | `#94A3B8` (Ardósia claro; `#64748B` em barras claras) | [`assets/tray-desligado.svg`](assets/tray-desligado.svg) |
| **Erro / Aviso** | Cápsula neutra com **ponto de alerta** destacado no canto inferior direito | `#EF4444` (Erro) / `#F59E0B` (Aviso) | [`assets/tray-erro.svg`](assets/tray-erro.svg) |

> Para refazer `app/icons` depois de mudar um desenho: `packaging/icones.sh`. Ele parte dos `tray-*.svg` e da logo em vetor:
> [`logo.svg`](assets/logo.svg) e, para 24 e 32 pixels, [`logo-pequena.svg`](assets/logo-pequena.svg). As versões `-claro` são as
> das barras de tarefas claras do Windows.

### Recomendações de Exportação para Build
- **Windows (`.ico` multi-resolução):** incluir quadros rasterizados diretamente dos SVGs em `16×16`, `20×20` (125% DPI), `24×24` (150% DPI), `32×32` (200% DPI), `48×48` e `256×256` (este último usando o ícone completo com *squircle*).
- **Ubuntu GNOME (AppIndicator / StatusNotifier):** fornecer PNGs em `22×22` e `44×44` (2x) com fundo transparente e alto contraste para o painel escuro padrão do GNOME.
