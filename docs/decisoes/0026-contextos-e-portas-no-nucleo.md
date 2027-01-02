# 0026: contextos e portas pequenas no núcleo
- **Situação:** proposta; vale quando for integrada
- **Data:** 2027-01-01
- **Quem decidiu:** o responsável pelo projeto aprovou o plano (DEM-025); os detalhes esperam a revisão dele

## Contexto
As dependências já descem em uma direção só: `cli` e `app` usam `platform`, que usa `core`. Mas o `core/src` juntou 16 módulos em uma pasta só,
a interface `Platform` chegou a 20 métodos de assuntos diferentes e a janela de detalhes compara o **texto** de um erro para escolher a tela.

## Decisão
- **Um módulo por contexto** no `core`: `environment`, `memory`, `preparation`, `automation`, `maintenance` e `projects`. `profile` e `text` são
  compartilhados. Os nomes estão no [glossário](../arquitetura/glossario.md).
- **Uma porta por assunto**, com nome do que oferece: `Environment`, `MemoryProbe`, `MemoryReclaimer`, `Programs`, `Activity`, `VirtualDisk`,
  `Launcher` e `Repositories`. `Platform` continua como a soma delas, e quem usa um assunto só pede só a porta dele.
- **O sistema só é alterado pelas mesmas operações de hoje:** `execute`, `reclaim`, `end`, `compact` e `Host`. Mudam de porta, não de regra.
- **Erro tem tipo quando alguém decide algo com ele.** O que só é mostrado continua texto.
- Os quatro crates continuam, e testes cobram as fronteiras.

## Alternativas descartadas
- Um crate por contexto: mais arquivos e compilação, sem impedir nada que um teste não impeça.
- Repositórios genéricos, barramento de eventos e contêiner de injeção: resolveriam problemas que o projeto não tem.
- Acabar com `Platform` agora: o ciclo, a liberação de memória e as plataformas simuladas dos testes usam várias portas ao mesmo tempo.

## Consequências
- Caminhos do `core` mudam. Comandos, `--json`, códigos de saída e textos não mudam, e amostras gravadas antes comprovam isso.
