# Usar a CLI

Para ligar, pausar e desligar o ambiente já instalado pelo [setup](instalar.md). Opções, prazos e JSON:
[referência da CLI](../referencia/cli.md).

> **Ainda não provada em um Windows real**, só com simulação. Até as provas da [Fase 2](../planos/fase-2-ciclo-na-cli.md)
> passarem, use em uma máquina de teste.

## 1. Gerar o `workmode.exe`
Ainda não há instalador. No Ubuntu, na pasta do projeto:

```bash
mkdir -p target/saida
docker build -t workmode-rust-test -f tests/rust/Dockerfile .
docker run --rm -v "$PWD:/repo:ro" -v "$PWD/target/saida:/saida" workmode-rust-test sh -ec '
  cd /repo && cargo build --locked --release --target x86_64-pc-windows-gnu --target-dir /tmp/target -p workmode
  cp /tmp/target/x86_64-pc-windows-gnu/release/workmode.exe /saida/'
```

Copie o `target/saida/workmode.exe` e o seu perfil para uma pasta do Windows. Abra o PowerShell **direto no
Windows**: de dentro do Ubuntu, o `off` se recusa, porque encerraria a si mesmo, mas um PowerShell aberto a partir do Ubuntu
pode escapar dessa conferência.

## 2. Dizer quais serviços subir
Opcional: sem serviços do Docker Compose para subir, pule este passo. No perfil, com o caminho completo dentro do Ubuntu:

```json
"lifecycle": {
  "composeFiles": ["/home/usuario/projetos/infra/compose.yaml"],
  "stopTimeoutSeconds": 30
}
```

## 3. No dia a dia
Em um PowerShell, na pasta em que está o executável:

```powershell
.\workmode.exe status --profile primary.json
.\workmode.exe on     --profile primary.json
.\workmode.exe pause  --profile primary.json
.\workmode.exe off    --profile primary.json --dry-run   # só mostra
.\workmode.exe off    --profile primary.json
```

**Antes de confirmar o `off`**, salve o que estiver aberto no Ubuntu, inclusive o que for pessoal. Ele fecha terminais,
editores e agentes, mesmo os que não aparecem na lista. Volumes, imagens, contêineres e arquivos salvos ficam.

## Se algo falhar
Rode o `status`: ele mostra como o ambiente ficou e o que fazer. Repetir o comando é seguro, porque ele confere tudo de novo e
só faz o que falta.

| Mensagem | O que fazer |
|---|---|
| `não parou em 30 s e continua rodando` | O contêiner ignorou o pedido. Veja `docker logs <nome>`. Aumente o `stopTimeoutSeconds` ou, se não houver dado a perder, `docker kill <nome>` |
| `há contêiner rodando de novo` | Algo subiu no meio do `off`. Rode o `off` outra vez |
| `O ambiente mudou desde a lista` | Algo abriu ou fechou enquanto você decidia. Rode de novo e confira a lista |
| `outra operação do Workmode está em andamento` | Espere ela terminar e repita. O `status` funciona enquanto isso |
| `o Docker não ficou pronto` | No Ubuntu, veja `systemctl status docker` |
| `nada mantém a distro ligada` | Ela foi aberta por um terminal, ou o `on` parou no começo. Rode o `on` |
| `a VM do WSL ainda ocupa` | Espere 1 minuto e veja o `status`. Se continuar, confira se há outra distro ligada |
| `o Ollama não respondeu` | Feche e abra o Ollama pela bandeja |
| `está rodando dentro da distro` | Use um terminal do Windows |
