; Instalador do Multi-RL. Quem chama é construir.py, com VERSAO, ORIGEM, ICONE, LATERAL e SAIDA.
; Instala só para o usuário, sem pedir administrador: o painel grava os dados ao lado do programa.
Unicode true
!include MUI2.nsh
!include x64.nsh
!include WinVer.nsh

Name "Multi-RL"
OutFile "${SAIDA}"
InstallDir "$LOCALAPPDATA\Programs\Multi-RL"
InstallDirRegKey HKCU "Software\Multi-RL" "Pasta"
RequestExecutionLevel user
SetCompressor /SOLID lzma
VIProductVersion "${VERSAO}.0"
VIAddVersionKey /LANG=0 "ProductName" "Multi-RL"
VIAddVersionKey /LANG=0 "FileDescription" "Instalador do Multi-RL"
VIAddVersionKey /LANG=0 "FileVersion" "${VERSAO}"
VIAddVersionKey /LANG=0 "LegalCopyright" "Apache-2.0"

!define SAIR "Software\Microsoft\Windows\CurrentVersion\Uninstall\Multi-RL"
!define MUI_ICON "${ICONE}"
!define MUI_UNICON "${ICONE}"
!define MUI_WELCOMEFINISHPAGE_BITMAP "${LATERAL}"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "${LATERAL}"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\Multi-RL.exe"
!define MUI_COMPONENTSPAGE_NODESC
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
; Segue o idioma do Windows. O primeiro vale para quem não usa nenhum dos dois.
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "PortugueseBR"
LangString FECHE ${LANG_ENGLISH} "Close Multi-RL and Rocket League and try again."
LangString FECHE ${LANG_PORTUGUESEBR} "Feche o Multi-RL e o Rocket League e tente de novo."
LangString WINDOWS ${LANG_ENGLISH} "Multi-RL needs 64-bit Windows 10 or 11."
LangString WINDOWS ${LANG_PORTUGUESEBR} "O Multi-RL precisa do Windows 10 ou 11 de 64 bits."
LangString PASTA ${LANG_ENGLISH} "Couldn't write to this folder. Choose another one."
LangString PASTA ${LANG_PORTUGUESEBR} "Não consegui gravar nesta pasta. Escolha outra."
LangString ATALHO ${LANG_ENGLISH} "Desktop shortcut"
LangString ATALHO ${LANG_PORTUGUESEBR} "Atalho na área de trabalho"
LangString AJUDANTE ${LANG_ENGLISH} "Also remove the deadzone helper? Windows will ask for permission."
LangString AJUDANTE ${LANG_PORTUGUESEBR} "Remover também o ajudante da deadzone? O Windows vai pedir permissão."
LangString DADOS ${LANG_ENGLISH} "Also delete the saved accounts, sign-ins and profiles? This can't be undone."
LangString DADOS ${LANG_PORTUGUESEBR} "Apagar também as contas, os logins e os perfis salvos? Não dá para desfazer."

; Um programa aberto não deixa trocar o próprio arquivo.
!macro FECHADO arquivo
  ${If} ${FileExists} "${arquivo}"
    ClearErrors
    FileOpen $0 "${arquivo}" a
    ${If} ${Errors}
      MessageBox MB_ICONEXCLAMATION "$(FECHE)" /SD IDOK
      SetErrorLevel 2
      Quit
    ${EndIf}
    FileClose $0
  ${EndIf}
!macroend
!macro TUDO_FECHADO
  !insertmacro FECHADO "$INSTDIR\Multi-RL.exe"
  !insertmacro FECHADO "$INSTDIR\_internal\motor\pronto\multi-rl-motor.exe"
  !insertmacro FECHADO "$INSTDIR\_internal\motor\pronto\multi-rl-tela.exe"
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_ICONSTOP "$(WINDOWS)" /SD IDOK
    Abort
  ${EndIf}
FunctionEnd

Section "Multi-RL" PROGRAMA
  SectionIn RO
  !insertmacro TUDO_FECHADO
  ; Só o programa é trocado. A pasta dados, com os logins, fica como está.
  RMDir /r "$INSTDIR\_internal"
  SetOutPath "$INSTDIR"
  File "${ORIGEM}\Multi-RL.exe"
  File "${ORIGEM}\Multi-RL.exe.config"
  File "${ORIGEM}\LICENSE.txt"
  File "${ORIGEM}\LICENCAS-DE-TERCEIROS.txt"
  File /r "${ORIGEM}\_internal"
  ${If} ${Errors}
    MessageBox MB_ICONSTOP "$(PASTA)" /SD IDOK
    SetErrorLevel 2
    Quit
  ${EndIf}
  WriteUninstaller "$INSTDIR\Desinstalar.exe"
  CreateShortcut "$SMPROGRAMS\Multi-RL.lnk" "$INSTDIR\Multi-RL.exe"
  WriteRegStr HKCU "Software\Multi-RL" "Pasta" "$INSTDIR"
  WriteRegStr HKCU "${SAIR}" "DisplayName" "Multi-RL"
  WriteRegStr HKCU "${SAIR}" "DisplayVersion" "${VERSAO}"
  WriteRegStr HKCU "${SAIR}" "DisplayIcon" "$INSTDIR\Multi-RL.exe"
  WriteRegStr HKCU "${SAIR}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${SAIR}" "UninstallString" '"$INSTDIR\Desinstalar.exe"'
  WriteRegStr HKCU "${SAIR}" "QuietUninstallString" '"$INSTDIR\Desinstalar.exe" /S'
  WriteRegDWORD HKCU "${SAIR}" "NoModify" 1
  WriteRegDWORD HKCU "${SAIR}" "NoRepair" 1
SectionEnd

Section "$(ATALHO)" ATALHO
  CreateShortcut "$DESKTOP\Multi-RL.lnk" "$INSTDIR\Multi-RL.exe"
SectionEnd

Section "Uninstall"
  !insertmacro TUDO_FECHADO
  ${If} ${FileExists} "$PROGRAMFILES64\Multi-RL Ajudante\multi-rl-ajudante.exe"
    MessageBox MB_YESNO|MB_ICONQUESTION "$(AJUDANTE)" /SD IDNO IDNO semAjudante
      InitPluginsDir
      ExecWait '"$INSTDIR\_internal\motor\pronto\multi-rl-motor.exe" remover "$PLUGINSDIR\preparo.json"'
    semAjudante:
  ${EndIf}
  ${If} ${FileExists} "$INSTDIR\dados\*.*"
    MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "$(DADOS)" /SD IDNO IDNO ficam
      RMDir /r "$INSTDIR\dados"
    ficam:
  ${EndIf}
  ; Só o que o instalador colocou. Nada de apagar a pasta inteira.
  RMDir /r "$INSTDIR\_internal"
  Delete "$INSTDIR\Multi-RL.exe"
  Delete "$INSTDIR\Multi-RL.exe.config"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\LICENCAS-DE-TERCEIROS.txt"
  Delete "$INSTDIR\Desinstalar.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Multi-RL.lnk"
  Delete "$DESKTOP\Multi-RL.lnk"
  ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Multi-RL"
  ${If} $0 == '"$INSTDIR\Multi-RL.exe"'
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Multi-RL"
  ${EndIf}
  DeleteRegKey HKCU "${SAIR}"
  DeleteRegKey HKCU "Software\Multi-RL"
SectionEnd
