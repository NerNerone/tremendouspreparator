; Installatore Windows di Tremendous Preparator (NSIS 3, Unicode).
;
; Installazione per l'utente, senza permessi di amministratore: programma in
; %LOCALAPPDATA%\Programs\Tremendous Preparator, collegamento nel menu Start (e, se scelto, sul
; desktop), voce in «App installate» con la disinstallazione. I dati (esami, progressi) restano in
; %APPDATA%\TremendousPreparator: la disinstallazione chiede se cancellarli.
;
; Compilazione (da Linux o da Windows), dalla radice del repository:
;   makensis -DVERSION=0.2.1 -DEXE="$PWD/target/x86_64-pc-windows-gnu/release/prepapp-desktop.exe" \
;            -DOUT="$PWD/TremendousPreparator-x86_64-setup.exe" windows/installer.nsi
; (percorsi assoluti: makensis lavora nella cartella dello script)
; Installazione silenziosa: Setup.exe /S (l'app, aggiornandosi, aggiunge /RIAVVIA per riaprirsi)

Unicode true
SetCompressor /SOLID lzma
; dizionario più grande: installatore circa il 2% più piccolo (l'installazione usa 64 MB di RAM)
SetCompressorDictSize 64
RequestExecutionLevel user
ManifestDPIAware true

!ifndef VERSION
  !define VERSION "0.0.0"
!endif
!ifndef EXE
  !error "manca -DEXE=<percorso di prepapp-desktop.exe>"
!endif
!ifndef OUT
  !define OUT "TremendousPreparator-x86_64-setup.exe"
!endif

!define APP_NAME "Tremendous Preparator"
!define APP_ID "io.github.nernerone.TremendousPreparator"
!define APP_EXE "TremendousPreparator.exe"
!define PUBLISHER "NerNerone"
!define URL "https://github.com/NerNerone/tremendouspreparator"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}"
!define DATA_DIR "$APPDATA\TremendousPreparator"

; numero di versione a quattro cifre per le proprietà del file (0.2.1+123-abc → 0.2.1.0)
!searchparse /noerrors "${VERSION}" "" V1 "." V2 "." V3
!ifndef V1
  !define V1 0
!endif
!ifndef V2
  !define V2 0
!endif
!ifndef V3
  !define V3 0
!endif
!searchparse /noerrors "${V3}" "" V3N "+"
!ifndef V3N
  !define V3N "${V3}"
!endif

Name "${APP_NAME}"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\${APP_NAME}"
InstallDirRegKey HKCU "${UNINST_KEY}" "InstallLocation"
BrandingText "${APP_NAME} ${VERSION}"

VIProductVersion "${V1}.${V2}.${V3N}.0"
VIAddVersionKey /LANG=1040 "ProductName" "${APP_NAME}"
VIAddVersionKey /LANG=1040 "FileDescription" "Installazione di ${APP_NAME}"
VIAddVersionKey /LANG=1040 "CompanyName" "${PUBLISHER}"
VIAddVersionKey /LANG=1040 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1040 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=1040 "LegalCopyright" "GPL-3.0"

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"

!define MUI_ICON "app.ico"
!define MUI_UNICON "app.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Apri ${APP_NAME}"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "Italian"

; L'eseguibile non deve essere in uso (app aperta, o il promemoria che sta chiudendo):
; si riprova per qualche secondo; poi, in modo interattivo, si chiede di chiuderla.
!macro WaitExeFree un
Function ${un}WaitExeFree
  StrCpy $R0 0
  ${DoUntil} $R0 > 10
    ClearErrors
    ${IfNot} ${FileExists} "$INSTDIR\${APP_EXE}"
      Return
    ${EndIf}
    ; aprirlo in scrittura riesce solo se nessun processo lo sta eseguendo (rinominarlo no:
    ; Windows permette di rinominare un eseguibile in uso)
    FileOpen $R1 "$INSTDIR\${APP_EXE}" a
    ${IfNot} ${Errors}
      FileClose $R1
      Return
    ${EndIf}
    Sleep 1000
    IntOp $R0 $R0 + 1
    ${If} $R0 > 10
    ${AndIfNot} ${Silent}
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "${APP_NAME} è ancora aperta. Chiudila e premi Riprova." IDRETRY retry
      Abort
      retry:
      StrCpy $R0 0
    ${EndIf}
  ${Loop}
FunctionEnd
!macroend
!insertmacro WaitExeFree ""
!insertmacro WaitExeFree "un."

Section "${APP_NAME}" SecApp
  SectionIn RO
  SetOutPath "$INSTDIR"
  Call WaitExeFree
  File "/oname=${APP_EXE}" "${EXE}"
  File "app.ico"
  WriteUninstaller "$INSTDIR\Disinstalla.exe"

  ; menu Start (per l'utente)
  CreateShortCut "$SMPROGRAMS\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0

  ; identità per le notifiche (la registra anche l'app all'avvio)
  WriteRegStr HKCU "Software\Classes\AppUserModelId\${APP_ID}" "DisplayName" "${APP_NAME}"

  ; «App installate» di Windows
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "${UNINST_KEY}" "URLInfoAbout" "${URL}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\${APP_EXE},0"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\Disinstalla.exe"'
  WriteRegStr HKCU "${UNINST_KEY}" "QuietUninstallString" '"$INSTDIR\Disinstalla.exe" /S'
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINST_KEY}" "EstimatedSize" "$0"
SectionEnd

Section "Collegamento sul desktop" SecDesktop
  CreateShortCut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecApp} "L'app, il collegamento nel menu Start e la disinstallazione."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "Un'icona sul desktop per aprire l'app."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

; aggiornamento dall'app (/S /RIAVVIA): finita l'installazione la nuova versione si riapre
Function .onInstSuccess
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/RIAVVIA" $1
  ${IfNot} ${Errors}
    Exec '"$INSTDIR\${APP_EXE}"'
  ${EndIf}
FunctionEnd

; aggiornamento non riuscito: si riapre comunque la versione installata (l'app dirà che non è andato)
Function .onInstFailed
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/RIAVVIA" $1
  ${IfNot} ${Errors}
  ${AndIf} ${FileExists} "$INSTDIR\${APP_EXE}"
    Exec '"$INSTDIR\${APP_EXE}"'
  ${EndIf}
FunctionEnd

Function .onInit
  ; aggiornamento silenzioso: niente collegamento nuovo sul desktop se prima non c'era
  ${If} ${Silent}
  ${AndIfNot} ${FileExists} "$DESKTOP\${APP_NAME}.lnk"
    SectionSetFlags ${SecDesktop} 0
  ${EndIf}
FunctionEnd

Section "Uninstall"
  Call un.WaitExeFree
  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\app.ico"
  Delete "$INSTDIR\Disinstalla.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${APP_NAME}.lnk"
  Delete "$DESKTOP\${APP_NAME}.lnk"
  DeleteRegKey HKCU "${UNINST_KEY}"
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\${APP_ID}"
  ; i dati restano, a meno che non si chieda di cancellarli (mai in modalità silenziosa)
  ${IfNot} ${Silent}
  ${AndIf} ${FileExists} "${DATA_DIR}\*.*"
    MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 \
      "Cancellare anche i dati (esami scaricati, progressi non ancora sincronizzati, impostazioni)?$\r$\n$\r$\n${DATA_DIR}" \
      IDNO keep
    RMDir /r "${DATA_DIR}"
    keep:
  ${EndIf}
SectionEnd
