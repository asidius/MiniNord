; makensis -DVERSION=n installer/mininord.nsi
Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
!ifndef VERSION
  !define VERSION 0
!endif
!define UNINST "Software\Microsoft\Windows\CurrentVersion\Uninstall\MiniNord"

Name "MiniNord"
OutFile "..\MiniNord-Setup.exe"
InstallDir "$PROGRAMFILES64\MiniNord"
RequestExecutionLevel admin
SetCompressor /SOLID lzma

!define MUI_ICON "..\assets\app.ico"
!define MUI_UNICON "..\assets\app.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\MiniNord.exe"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

!macro StopApp
  nsExec::Exec '"$SYSDIR\taskkill.exe" /F /IM MiniNord.exe'
  Sleep 1000
!macroend

Section
  ${IfNot} ${RunningX64}
    Abort "MiniNord needs 64-bit Windows"
  ${EndIf}
  SetRegView 64
  SetShellVarContext all
  !insertmacro StopApp
  SetOutPath "$INSTDIR"
  File "..\MiniNord.exe"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\MiniNord.lnk" "$INSTDIR\MiniNord.exe"
  WriteRegStr HKLM "${UNINST}" "DisplayName" "MiniNord"
  WriteRegStr HKLM "${UNINST}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINST}" "Publisher" "asidius"
  WriteRegStr HKLM "${UNINST}" "DisplayIcon" "$INSTDIR\MiniNord.exe"
  WriteRegStr HKLM "${UNINST}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKLM "${UNINST}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINST}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  SetRegView 64
  !insertmacro StopApp
  ; Removes the kill switch rules, split tunnel driver and start-up task.
  nsExec::Exec '"$INSTDIR\MiniNord.exe" --cleanup'
  SetShellVarContext current
  Delete "$APPDATA\MiniNord\key.bin"
  SetShellVarContext all
  Delete "$SMPROGRAMS\MiniNord.lnk"
  Delete "$INSTDIR\MiniNord.exe"
  Delete "$INSTDIR\MiniNord.old.exe"
  Delete "$INSTDIR\wireguard.dll"
  Delete /REBOOTOK "$INSTDIR\mullvad-split-tunnel.sys"
  Delete "$INSTDIR\task.xml"
  Delete "$INSTDIR\private\key.bin"
  RMDir "$INSTDIR\private"
  Delete "$INSTDIR\settings.json"
  Delete "$INSTDIR\settings.json.tmp"
  Delete "$INSTDIR\mininord.log"
  Delete "$INSTDIR\uninstall.exe"
  RMDir /REBOOTOK "$INSTDIR"
  DeleteRegKey HKLM "${UNINST}"
SectionEnd
