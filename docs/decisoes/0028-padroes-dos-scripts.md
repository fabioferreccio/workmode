# 0028: uma linguagem por finalidade e um padrão para os componentes
- **Situação:** proposta; vale quando for integrada
- **Data:** 2027-01-01
- **Quem decidiu:** o responsável pelo projeto aprovou o plano (DEM-025); os detalhes esperam a revisão dele

## Contexto
O projeto usa PowerShell, Bash, Python e Rust, sem uma regra escrita de quando usar cada um. Os arquivos comuns juntam estado, perfil, instalação
e arquivos. A lista de componentes fica longe deles, e os casos que comparam os três validadores do perfil cobrem só `lifecycle`.

## Decisão
- **PowerShell 5.1** altera o Windows. **Bash** altera o Linux. **Python**, só com a biblioteca padrão, lê dados, confere e prepara lançamentos.
  **Rust** traz toda regra do produto.
- **Todo componente** diz em uma linha o que faz, do que depende e se exige administrador. O `check` nunca altera nada, e o `apply` só altera por
  `change` ou `Invoke-Change`.
- **Os arquivos comuns se dividem por assunto**, sem mudar o nome das funções.
- **Testes comparam** pasta, lista e referência dos componentes, e os três validadores nos mesmos casos do esquema inteiro.

## Alternativas descartadas
- Reescrever os componentes em Rust: a [0004](0004-tauri-e-rust.md) mantém os que já funcionam.
- Um manifesto de componentes: seria mais um lugar para manter igual. Um teste basta por enquanto.

## Consequências
- Nomes de componentes, parâmetros, códigos de saída, marcadores e pastas `setup-dev-ia` não mudam.
