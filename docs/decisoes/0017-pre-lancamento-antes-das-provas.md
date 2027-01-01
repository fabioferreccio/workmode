# 0017: pré-lançamento 0.2.0 antes das provas reais

- **Situação:** aceita
- **Data:** 2027-01-01
- **Quem decidiu:** o responsável pelo projeto (DEM-017)

## Contexto
A [0014](0014-validacao-real-em-bloco.md) não deixa lançar versão final antes das provas em um Windows real. Sem arquivos gerados pelo
próprio lançamento, as provas dependem de compilar tudo à mão, que não é o que as pessoas vão usar.

## Decisão
- A `0.2.0` é gerada antes das provas, como **pré-lançamento**, e pode ser usada para fazê-las.
- As notas, o README e os guias dizem que nada foi provado em uso real no Windows 11 nem no Ubuntu com GNOME.
- O Release nasce em rascunho. Publicar continua sendo escolha de uma pessoa.
- As provas da 0014 continuam obrigatórias para chamar uma versão de final.

## Alternativas descartadas
- Esperar as provas: mais seguro, mas sem data, e com arquivos diferentes dos que serão baixados.
- Versão `0.2.0-beta`: o projeto não usa esses sufixos.

## Consequências
- **Troca aceita:** quem instalar a `0.2.0` pode encontrar defeitos que a simulação não mostra, inclusive ao desligar.
- Defeito achado nas provas sai em uma versão seguinte. A `v0.2.0` não é movida.
