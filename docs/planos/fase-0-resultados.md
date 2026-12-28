# Fase 0: resultados parciais (VM Windows 11)

- **Data:** 2026-12-27
- **Situação:** parcial (instalação validada parcialmente; provas de ciclo do WSL e meta de RAM adiadas).
- **Imagem usada na VM:** Windows 11 Enterprise Evaluation (`10.0.26300.9457`), 4 vCPUs, 8 GB de RAM fixa, Hyper-V Geração 2.

## Achados reais encontrados e corrigidos
1. **GUID do `Default Switch` em `tests/fase-0/vm.ps1`:** o script buscava `c08cb7b8-9b3b-408e-8e30-5e16a3aeb444` (erro de digitação em `9b3b`), enquanto o ID real do `Default Switch` no Windows 11 é `c08cb7b8-9b3c-408e-8e30-5e16a3aeb444`. Corrigido com busca pelo ID oficial, fallback por nome (`Default Switch`) e opção `-SwitchName`, com teste de regressão em `tests/powershell/Fase0.Tests.ps1`.
2. **Recurso `VirtualMachinePlatform` no componente `wsl` (`components/windows/machine/wsl.ps1`):** o `-Check` validava apenas `wsl.exe --version`. Quando o binário do WSL já existia na imagem sem `VirtualMachinePlatform` habilitado, o passo de administrador passava sem habilitar o recurso e a conta secundária (sem elevação) falhava com `Wsl/WSL_E_INSTALL_COMPONENT_FAILED` ao tentar instalar a distribuição. Corrigido com verificação via `Win32_OptionalFeature` e ativação via `dism.exe` na etapa de administrador, com teste de regressão em `tests/powershell/Setup.Tests.ps1`.

## Bloqueio na imagem da VM e decisão de avanço
- Na imagem `10.0.26300.9457`, o `dism.exe` falhou com `Erro: 14098` (*repositório de componentes corrompido*) ao habilitar `VirtualMachinePlatform`, impedindo o funcionamento do WSL dentro da VM mesmo após tentativa de `dism /online /cleanup-image /restorehealth`.
- Para evitar baixar e reinstalar outra ISO completa agora, decidiu-se avançar para a [Fase 2](fase-2-ciclo-na-cli.md) com as duas falhas já corrigidas.

## O que permanece pendente de validação real no Windows
- Instalação completa da conta secundária (`I5`) em uma imagem Windows sem corrupção do DISM.
- Provas de ciclo do WSL (`P1` a `P8`) e os 10 ciclos de recuperação de RAM da [decisão 0006](../decisoes/0006-meta-de-recuperacao.md).
- Validação em máquina física com GPU NVIDIA (VRAM em zero após `off`).
