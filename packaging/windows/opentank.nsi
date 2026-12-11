; The Windows installer: installs opentank for the current user, with no administrator
; rights, into %LOCALAPPDATA%\Programs\opentank, with a Start Menu shortcut, an uninstaller
; and an entry in Add or Remove Programs. Built with makensis, given:
;   -DVERSION=<version>     the version shown in Add or Remove Programs
;   -DPAYLOAD=<folder>      the folder of the Windows package: opentank.exe and its documents
;   -DOUTFILE=<file>        the installer to write
;   -DICON=<file>           the icon of the installer and the uninstaller, as an absolute path
; The uninstaller leaves %APPDATA%\opentank, the player's game data and saves, as it is.

!ifndef VERSION
  !error "makensis needs -DVERSION"
!endif
!ifndef PAYLOAD
  !error "makensis needs -DPAYLOAD"
!endif
!ifndef OUTFILE
  !error "makensis needs -DOUTFILE"
!endif
!ifndef ICON
  !error "makensis needs -DICON"
!endif

Unicode true
SetCompressor /SOLID lzma
RequestExecutionLevel user

!define APP "opentank"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP}"

Name "${APP}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\${APP}"
InstallDirRegKey HKCU "${UNINSTALL_KEY}" "InstallLocation"

!include "MUI2.nsh"

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_FINISHPAGE_RUN "$INSTDIR\opentank.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Start opentank and set the game up"
!define MUI_UNCONFIRMPAGE_TEXT_TOP "opentank will be removed from $INSTDIR. Your game data and saves in $APPDATA\${APP} are left where they are: delete that folder yourself if you no longer want them."

!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "opentank"
  SetOutPath "$INSTDIR"
  File "${PAYLOAD}/opentank.exe"
  File "${PAYLOAD}/MANUAL.md"
  File "${PAYLOAD}/CREDITS.md"
  File "${PAYLOAD}/LICENSE.txt"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateShortcut "$SMPROGRAMS\${APP}.lnk" "$INSTDIR\opentank.exe" "" "$INSTDIR\opentank.exe" 0

  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\opentank.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  Delete "$SMPROGRAMS\${APP}.lnk"
  Delete "$INSTDIR\opentank.exe"
  Delete "$INSTDIR\MANUAL.md"
  Delete "$INSTDIR\CREDITS.md"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  DetailPrint "Your game data and saves in $APPDATA\${APP} are kept."
SectionEnd
