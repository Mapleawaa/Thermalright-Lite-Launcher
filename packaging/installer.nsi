Unicode True
!define Key "Software\Microsoft\Windows\CurrentVersion\Uninstall\Thermalright-Lite-Launcher"
Name "Thermalright-Lite-Launcher"
OutFile "..\target\dist\Thermalright-Lite-Launcher-0.2.0-x64-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Thermalright-Lite-Launcher"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!include MUI2.nsh
!define MUI_ICON "..\crates\trcc-ui\icons\icon.ico"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\LICENSE"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"

Section
  SetOutPath "$INSTDIR"
  File "..\target\bundle\Thermalright-Lite-Launcher.exe"
  File "..\target\bundle\Thermalright-Lite-Launcher-Tray.exe"
  File "..\target\bundle\Thermalright-Lite-Launcher-CLI.exe"
  File "..\target\bundle\LICENSE"
  File "..\target\bundle\THIRD-PARTY-NOTICES.txt"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Thermalright-Lite-Launcher.lnk" "$INSTDIR\Thermalright-Lite-Launcher.exe"
  WriteRegStr HKCU "${Key}" "DisplayName" "Thermalright-Lite-Launcher"
  WriteRegStr HKCU "${Key}" "DisplayVersion" "0.2.0"
  WriteRegStr HKCU "${Key}" "DisplayIcon" "$INSTDIR\Thermalright-Lite-Launcher.exe"
  WriteRegStr HKCU "${Key}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
SectionEnd

Section "Uninstall"
  ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Thermalright-Lite-Launcher"
  StrCmp $0 '"$INSTDIR\Thermalright-Lite-Launcher-Tray.exe"' 0 +2
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Thermalright-Lite-Launcher"
  Delete "$SMPROGRAMS\Thermalright-Lite-Launcher.lnk"
  Delete "$INSTDIR\Thermalright-Lite-Launcher.exe"
  Delete "$INSTDIR\Thermalright-Lite-Launcher-Tray.exe"
  Delete "$INSTDIR\Thermalright-Lite-Launcher-CLI.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\THIRD-PARTY-NOTICES.txt"
  Delete "$INSTDIR\Uninstall.exe"
  DeleteRegKey HKCU "${Key}"
  RMDir "$INSTDIR"
SectionEnd
