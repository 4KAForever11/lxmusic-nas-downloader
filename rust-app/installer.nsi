Unicode true
!include "MUI2.nsh"
!define APP "洛雪音乐下载器 Rust"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\LuoxueRust"
Name "${APP}"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\Luoxue-Music-Rust"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!define MUI_ICON "brand.ico"
!define MUI_UNICON "brand.ico"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"
Section
  SetOutPath "$INSTDIR"
  File "target\release\luoxue-rust.exe"
  File "..\LICENSE"
  File "LICENSE-Lucide.txt"
  File "README.md"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$DESKTOP\${APP}.lnk" "$INSTDIR\luoxue-rust.exe"
  CreateShortcut "$SMPROGRAMS\${APP}.lnk" "$INSTDIR\luoxue-rust.exe"
  WriteRegStr HKCU "${KEY}" "DisplayName" "${APP}"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\luoxue-rust.exe"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
SectionEnd
Section "Uninstall"
  Delete "$DESKTOP\${APP}.lnk"
  Delete "$SMPROGRAMS\${APP}.lnk"
  Delete "$INSTDIR\luoxue-rust.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\LICENSE-Lucide.txt"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
