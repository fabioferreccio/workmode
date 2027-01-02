; O que o instalador do Tauri não faz: esperar uma operação do Workmode e pôr a CLI no PATH da conta.
; A lógica está em instalacao.ps1: o NSIS corta textos longos, e um PATH cortado estragaria os outros programas da pessoa.

; Guardado aqui porque, dentro da macro, apontaria para a pasta de quem a usa. Abaixo, a barra precisa ser \: no Windows, o NSIS não acha
; o arquivo com a outra
!define WORKMODE_PASTA "${__FILEDIR__}"

; "Desinstalar antes de instalar", a opção já marcada ao atualizar, apaga o "Abrir com o Windows". Guardado ao abrir o instalador, antes de
; qualquer página, e devolvido no fim. Em silêncio não há páginas, e nada é desinstalado
!define WORKMODE_RUN "Software\Microsoft\Windows\CurrentVersion\Run"
!define MUI_CUSTOMFUNCTION_GUIINIT WorkmodeLembrar
Var WorkmodeAoEntrar

Function WorkmodeLembrar
  ReadRegStr $WorkmodeAoEntrar HKCU "${WORKMODE_RUN}" "Workmode"
FunctionEnd

!macro WORKMODE_DEVOLVER_INICIO
  StrCmp $WorkmodeAoEntrar "" inicio_pronto
  ReadRegStr $0 HKCU "${WORKMODE_RUN}" "Workmode"
  ; Só o que a desinstalação tirou. A pasta pode ser outra; o nome e o argumento são os de app/src/shell.rs
  StrCmp $0 "" 0 inicio_pronto
    WriteRegStr HKCU "${WORKMODE_RUN}" "Workmode" '"$INSTDIR\workmode-bandeja.exe" --ao-entrar'
  inicio_pronto:
!macroend

!macro WORKMODE_RODAR ACAO
  InitPluginsDir
  File "/oname=$PLUGINSDIR\instalacao.ps1" "${WORKMODE_PASTA}\instalacao.ps1"
  nsExec::Exec 'powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$PLUGINSDIR\instalacao.ps1" ${ACAO} "$INSTDIR"'
  Pop $0
!macroend

!macro WORKMODE_ESPERAR
  esperar:
  !insertmacro WORKMODE_RODAR Conferir
  StrCmp $0 3 0 livre
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "O Workmode está ligando, pausando ou desligando o ambiente. Espere terminar e tente de novo." /SD IDCANCEL IDRETRY esperar
    Abort
  livre:
!macroend

!macro WORKMODE_AVISAR_PATH
  SendMessage ${HWND_BROADCAST} ${WM_SETTINGCHANGE} 0 "STR:Environment" /TIMEOUT=5000
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro WORKMODE_ESPERAR
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro WORKMODE_DEVOLVER_INICIO
  !insertmacro WORKMODE_RODAR Incluir
  !insertmacro WORKMODE_AVISAR_PATH
  ; O Explorer guarda o ícone pelo caminho do programa: ao instalar por cima, a Área de Trabalho e a barra de tarefas ficariam com o antigo.
  ; SHCNE_ASSOCCHANGED com SHCNF_FLUSH refaz todos; avisar só do arquivo (SHCNE_UPDATEITEM) não basta
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0x1000, p 0, p 0)'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro WORKMODE_ESPERAR
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; A continuação agendada pela preparação abriria um programa que não existe mais. O nome é o de platform/src/lib.rs
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\RunOnce" "WorkmodePreparar"
  !insertmacro WORKMODE_RODAR Tirar
  !insertmacro WORKMODE_AVISAR_PATH
  ; A trava fica em %LOCALAPPDATA%\workmode, que é também a pasta padrão do programa
  Delete "$LOCALAPPDATA\workmode\operacao.lock"
  RMDir "$LOCALAPPDATA\workmode"
  ; O que o WebView2 guardou para desenhar cada janela. Não há nada da pessoa aqui. Os nomes são os de app/src/shell.rs
  RMDir /r "$LOCALAPPDATA\dev.workmode.preparar"
  RMDir /r "$LOCALAPPDATA\dev.workmode.detalhes"
  RMDir /r "$LOCALAPPDATA\dev.workmode.configuracoes"
  RMDir /r "$LOCALAPPDATA\dev.workmode.projetos"
!macroend
