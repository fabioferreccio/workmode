# Padrões de código

Por onde começar uma mudança: [receitas](receitas.md). Como as decisões [0026](../decisoes/0026-contextos-e-portas-no-nucleo.md), [0027](../decisoes/0027-janelas-em-modulos-e-componentes.md) e
[0028](../decisoes/0028-padroes-dos-scripts.md) aparecem no dia a dia. Valem para código novo. O que já existe é levado a eles aos poucos, e um
trecho antigo fora do padrão não é exemplo. Os nomes vêm do [glossário](glossario.md).

**Antes de tudo:** nada de camada, tipo ou peça sem uso imediato.

## Onde cada coisa mora
| Pergunta | Lugar |
|---|---|
| É uma regra, uma recusa, uma ordem ou uma conta? | `core/` |
| Fala com arquivo, processo, rede, registro ou relógio? | `platform/` |
| Lê argumentos, pergunta no terminal ou escreve JSON? | `cli/` |
| Decide o que uma janela ou o menu mostra? | `app/src/` |
| Só desenha o que recebeu? | `app/janela/` |
| Instala ou configura o computador? | `components/` |

## Núcleo

### A regra não conhece o sistema
```rust
// Certo: a regra recebe o que precisa por uma porta
pub fn ready(disk: &dyn VirtualDisk) -> Result<Disk, String>

// Errado: o core lê o arquivo por conta própria
let text = std::fs::read_to_string("/proc/meminfo")?;
```

### Peça a menor porta
```rust
// Certo: só quer saber da placa de vídeo
fn used(probe: &dyn MemoryProbe) -> Option<u64>

// Errado: recebe também como desligar o ambiente
fn used(platform: &mut dyn Platform) -> Option<u64>
```

### Erro com tipo quando alguém decide com ele
```rust
// Certo
Err(Problem::NoProfile) => welcome(),

// Errado: mudar uma vírgula do texto muda a tela
Err(text) if text == NO_PROFILE => welcome(),
```
Se o erro só é mostrado, `String` basta.

### O tipo impede o estado inválido
Um `enum` com os casos possíveis, em vez de dois `bool` que podem se contradizer. O que vem de fora é conferido ao entrar e, depois disso, o tipo
garante que foi conferido.

## Janelas

### A página desenha, o Rust decide
```js
// Certo: a recusa já vem pronta
Button({ disabled: Boolean(data.refusal), title: data.refusal }, "Compactar")

// Errado: a regra foi copiada para a página
Button({ disabled: data.distro === "running" }, "Compactar")
```

### Os dados da tela têm tipo
Um campo novo nasce em `app/src/screens.rs`, entra nas cenas de `screens_tests.rs` e só então é lido na página. As cenas do teste das páginas são
gravadas a partir daí, com `WORKMODE_GRAVAR_AMOSTRAS=1`.

### Cada arquivo é um módulo
```js
import { criar } from "./janela.js";   // Certo: dá para ver de onde veio
export const telas = {};

window.linha = () => {};               // Errado: global, e a outra janela pode ter a sua
```

### Partes que se encaixam
```js
// Certo
Card(Card.Header("Disco do WSL", Button({ onClick, small: true }, "Compactar")), List({}, ...items.map((item) => List.Item(item))))

// Errado: o que é cada argumento?
card("Disco do WSL", button("Compactar", onClick, "small"), ...rows)
```
As peças estão em `app/janela/componentes.js`. Faltou uma? Ela entra ali quando a segunda tela precisar.

### Texto do computador é texto
```js
item.textContent = name;   // Certo
item.innerHTML = name;     // Errado: um nome de pasta viraria HTML
```
Todo botão funciona pelo teclado, o foco inicial de uma pergunta fica em "Cancelar" e `Esc` nunca confirma.

## Scripts
```bash
# Certo: a simulação mostra, e só a aplicação altera
apply_x() { change "criar a pasta x" mkdir -p "$HOME/x"; }

# Errado: altera até na simulação
apply_x() { mkdir -p "$HOME/x"; }
```
- O valor que vem do perfil ou do sistema vai como argumento, nunca montado dentro de um texto de shell.
- O `check` só lê. A segunda execução do `apply` não muda nada.
- Todo componente começa com uma linha que diz o que ele faz, do que depende e se exige administrador. "Administrador: sim" no Linux é usar o `sudo`:
  `# GitHub CLI, do repositório oficial. Depende de: packages. Administrador: sim.`

## Testes
- `tests/arquitetura.py` recusa o núcleo que toca no sistema, dependência para cima e `unsafe` fora do lugar.
- `tests/componentes.py` recusa componente fora da lista, da pasta ou da referência, sem a linha do começo, com `check` que altera ou `apply` que
  altera por fora.
- `tests/perfil-casos.json` traz perfis certos e errados. Os três validadores (Python, PowerShell e Rust) precisam dar a mesma resposta. Diferença
  conhecida: o do PowerShell aceita um campo escrito com outra caixa, com um aviso.
- `cli/amostras/` guarda o que a CLI responde, letra por letra. Uma diferença ali é mudança de interface: grave de novo só se for de propósito.
- `tests/tela/rodar.sh` abre as páginas em um WebKit de verdade e faz o que a pessoa faria: clicar, usar o teclado, desistir. Com uma pasta como
  argumento, guarda uma foto de cada tela, para comparar antes e depois.
- O nome diz a regra: `desligar_sozinho_com_sessao_aberta_vira_pausa`.
- Só nomes fictícios: o repositório é público.
- Um defeito corrigido ganha um teste que falha sem a correção.
- Nenhum teste liga, desliga ou prepara a máquina de quem o executa.
