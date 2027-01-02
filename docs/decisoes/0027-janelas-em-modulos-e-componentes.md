# 0027: janelas em módulos e componentes, sem dependências
- **Situação:** proposta; vale quando for integrada
- **Data:** 2027-01-01
- **Quem decidiu:** o responsável pelo projeto escolheu JavaScript puro com módulos (D3 da DEM-025); os detalhes esperam a revisão dele

## Contexto
Os arquivos das janelas dividem o mesmo espaço de nomes. Durante a v0.6.0, duas funções com o mesmo nome quebraram uma tela, e o defeito só não saiu porque foi visto antes do lançamento. Cartões, abas e perguntas
são funções com parâmetros por posição, difíceis de ler e de variar. E nenhum teste do repositório desenha as páginas.

## Decisão
- **Módulos do próprio navegador** (`import` e `export`), sem etapa de montagem nem dependência. Só `mostrar` e `irPara` ficam globais, porque o
  Rust as chama.
- **Componentes compostos:** a peça-pai guarda o estado, e as partes se encaixam nela. Só vira componente o que já se repete.
- **Os dados de cada tela têm tipo no Rust**, e os exemplos dos testes saem dele. A página desenha e não decide.
- **A política de conteúdo não é afrouxada:** só arquivos do próprio programa, e texto do computador entra como texto, nunca como HTML.
- **O teste usa um WebKit de verdade**, em contêiner e tela virtual. Cores e espaços continuam só no [sistema de design](../design/design-system.md).

## Alternativas descartadas
- React, Svelte e semelhantes: dependências e etapa de montagem para quatro páginas pequenas.
- DOM simulado: não calcula o que está visível, e um defeito de foco achado durante a v0.6.0 dependia disso.
- Componentes nativos (`customElements`): mais código, e nenhum ganho para páginas que não são reaproveitadas fora daqui.

## Consequências
- Quem abre a página direto do disco não a vê funcionar: módulos precisam ser servidos pelo programa ou por HTTP.
- O WebKit do teste não é o WebView2 do Windows. Lá, a conferência do instalador confirma que a página carregou.
