; Installer of the Lite edition, for the current user and without administrator rights.
;   makensis /DVERSION=1.2.3 /DEXE=... /DMPV=... /DNOTICE=... /DOUT=... installer.nsi
; The app starts it with /UPDATE and ends: no questions, and the app runs again afterwards.
Unicode true
SetCompressor /SOLID lzma
ManifestDPIAware true
RequestExecutionLevel user

!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

!define NAME "maggi-stream Lite"
!define PROGRAM "maggi-stream-lite.exe"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"

; New files are unpacked here first and old ones wait here until all new ones are in place.
!define NEW "$INSTDIR\maggi-stream-new"
!define OLD "$INSTDIR\maggi-stream-old"

; 1 when the app has started the setup.
Var Update

Name "${NAME}"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\${NAME}"
InstallDirRegKey HKCU "${UNINSTALL_KEY}" "InstallLocation"
VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1033 "ProductName" "${NAME}"
VIAddVersionKey /LANG=1033 "FileDescription" "${NAME} setup"
VIAddVersionKey /LANG=1033 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "LegalCopyright" "maggi.dev"

!define MUI_ICON "${__FILEDIR__}\assets\icon.ico"
!define MUI_UNICON "${__FILEDIR__}\assets\icon.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${PROGRAM}"

!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipInUpdate
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipInUpdate
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "German"

LangString InUse ${LANG_ENGLISH} "${NAME} is still open. Close it and try again."
LangString InUse ${LANG_GERMAN} "${NAME} ist noch offen. Schließ es und versuch es noch einmal."
LangString NotReplaced ${LANG_ENGLISH} "The files could not be replaced. The previous version is still there."
LangString NotReplaced ${LANG_GERMAN} "Die Dateien ließen sich nicht ersetzen. Die bisherige Version ist noch da."

Function .onInit
  StrCpy $Update 0
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/UPDATE" $1
  ${IfNot} ${Errors}
    StrCpy $Update 1
  ${EndIf}
FunctionEnd

Function SkipInUpdate
  ${If} $Update == 1
    Abort
  ${EndIf}
FunctionEnd

; Sets $1 to 1 if the file is in use. Programs cannot be written to while they run.
!macro CheckInUse FILE
  ${If} ${FileExists} "$INSTDIR\${FILE}"
    ClearErrors
    FileOpen $2 "$INSTDIR\${FILE}" a
    ${If} ${Errors}
      StrCpy $1 1
    ${Else}
      FileClose $2
    ${EndIf}
  ${EndIf}
!macroend

; Gives the app 30 seconds to end after an update was started, then asks.
Function WaitForApp
  StrCpy $0 0
  ${If} $Update == 1
    StrCpy $0 60
  ${EndIf}
  again:
    StrCpy $1 0
    !insertmacro CheckInUse "${PROGRAM}"
    !insertmacro CheckInUse "mpv.exe"
    ${If} $1 == 0
      Return
    ${EndIf}
    ${If} $0 > 0
      IntOp $0 $0 - 1
      Sleep 500
      Goto again
    ${EndIf}
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(InUse)" /SD IDCANCEL IDRETRY again
  ; It still runs, so nothing has to be started again.
  StrCpy $Update 0
  Abort "$(InUse)"
FunctionEnd

!macro Replace FILE
  ${If} ${FileExists} "$INSTDIR\${FILE}"
    Rename "$INSTDIR\${FILE}" "${OLD}\${FILE}"
  ${EndIf}
  Rename "${NEW}\${FILE}" "$INSTDIR\${FILE}"
!macroend

!macro PutBack FILE
  ${If} ${FileExists} "${OLD}\${FILE}"
    Delete "$INSTDIR\${FILE}"
    Rename "${OLD}\${FILE}" "$INSTDIR\${FILE}"
  ${EndIf}
!macroend

Section
  ${If} $Update == 1
    SetAutoClose true
  ${EndIf}
  Call WaitForApp

  ; Whatever fails up to here, such as a full disk, leaves the old version as it was.
  SetOutPath "${NEW}"
  File "/oname=${PROGRAM}" "${EXE}"
  File "/oname=mpv.exe" "${MPV}"
  File "/oname=THIRD_PARTY.md" "${NOTICE}"
  SetOutPath "$INSTDIR"

  RMDir /r "${OLD}"
  CreateDirectory "${OLD}"
  ClearErrors
  !insertmacro Replace "${PROGRAM}"
  !insertmacro Replace "mpv.exe"
  !insertmacro Replace "THIRD_PARTY.md"
  ${If} ${Errors}
    !insertmacro PutBack "${PROGRAM}"
    !insertmacro PutBack "mpv.exe"
    !insertmacro PutBack "THIRD_PARTY.md"
    Abort "$(NotReplaced)"
  ${EndIf}
  RMDir /r "${NEW}"
  RMDir /r "${OLD}"

  WriteUninstaller "$INSTDIR\uninstall.exe"
  ${If} $Update == 0
    CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\${PROGRAM}"
  ${EndIf}

  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\${PROGRAM}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "maggi.dev"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
SectionEnd

Function .onInstSuccess
  ${If} $Update == 1
    Exec '"$INSTDIR\${PROGRAM}"'
  ${EndIf}
FunctionEnd

; The old version again, if an update did not work.
Function .onInstFailed
  SetOutPath "$INSTDIR"
  RMDir /r "${NEW}"
  ; Only when empty: what could not be put back must not be lost.
  RMDir "${OLD}"
  ${If} $Update == 1
    Exec '"$INSTDIR\${PROGRAM}"'
  ${EndIf}
FunctionEnd

; Settings stay, so that a new installation finds them.
Section "Uninstall"
  Delete "$INSTDIR\${PROGRAM}"
  Delete "$INSTDIR\mpv.exe"
  Delete "$INSTDIR\THIRD_PARTY.md"
  Delete "$INSTDIR\uninstall.exe"
  RMDir /r "${NEW}"
  RMDir /r "${OLD}"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
SectionEnd
