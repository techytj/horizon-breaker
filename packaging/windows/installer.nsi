; Horizon Breaker installer for Windows (64-bit), built with NSIS (makensis).
; build-packages.sh passes VERSION, SRC (folder with the built files) and OUT.
Unicode true
SetCompressor /SOLID lzma

!include "MUI2.nsh"
!include "x64.nsh"
!include "Sections.nsh"

!define APP "Horizon Breaker"
!define EXE "horizon-breaker.exe"
!define PUBLISHER "TechyTJ"
!define URL "https://github.com/techytj/horizon-breaker"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\HorizonBreaker"

Name "${APP}"
OutFile "${OUT}"
InstallDir "$PROGRAMFILES64\${APP}"
InstallDirRegKey HKLM "Software\HorizonBreaker" "InstallDir"
RequestExecutionLevel admin
BrandingText "${APP} ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "CompanyName" "${PUBLISHER}"
VIAddVersionKey "FileDescription" "${APP} Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "MIT licence"

!define MUI_ICON "${SRC}\horizon-breaker.ico"
!define MUI_UNICON "${SRC}\horizon-breaker.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Play ${APP} now"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${SRC}\LICENSE.txt"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "${APP} needs 64-bit Windows."
    Abort
  ${EndIf}
  SetRegView 64
  ; shortcuts for every user (all-users Start menu and Public desktop)
  SetShellVarContext all
  Call SilentShortcut
FunctionEnd

Function un.onInit
  SetRegView 64
  SetShellVarContext all
FunctionEnd

Section "${APP} (required)" SecMain
  SectionIn RO
  ; the game was called Horizon Breaker 2 until 1.0: take that copy away (progress is kept)
  ReadRegStr $0 HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\HorizonBreaker2" "InstallLocation"
  ${If} $0 != ""
  ${AndIf} ${FileExists} "$0\Uninstall.exe"
    ExecWait '"$0\Uninstall.exe" /S _?=$0'
    Delete "$0\Uninstall.exe"
    RMDir "$0"
  ${EndIf}
  SetOutPath "$INSTDIR"
  File "${SRC}\${EXE}"
  File "${SRC}\horizon-breaker.ico"
  File "${SRC}\LICENSE.txt"
  File "${SRC}\FONT-LICENSE.txt"
  File "${SRC}\README.txt"
  ; software renderer, used only when the PC has no OpenGL driver
  SetOutPath "$INSTDIR\music"
  File "${SRC}\music\*.ogg"
  SetOutPath "$INSTDIR\software"
  File "${SRC}\software\horizon-breaker.exe"
  File "${SRC}\software\opengl32.dll"
  File "${SRC}\software\libgallium_wgl.dll"
  File "${SRC}\software\MESA-NOTICE.txt"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateDirectory "$SMPROGRAMS\${APP}"
  CreateShortcut "$SMPROGRAMS\${APP}\${APP}.lnk" "$INSTDIR\${EXE}" "" "$INSTDIR\horizon-breaker.ico"
  CreateShortcut "$SMPROGRAMS\${APP}\Uninstall ${APP}.lnk" "$INSTDIR\Uninstall.exe"
  WriteRegStr HKLM "Software\HorizonBreaker" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayName" "${APP}"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINST_KEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKLM "${UNINST_KEY}" "URLInfoAbout" "${URL}"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\horizon-breaker.ico"
  WriteRegStr HKLM "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${UNINST_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKLM "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINST_KEY}" "NoRepair" 1
  WriteRegDWORD HKLM "${UNINST_KEY}" "EstimatedSize" 80000
SectionEnd

Section "Desktop shortcut" SecDesktop
  CreateShortcut "$DESKTOP\${APP}.lnk" "$INSTDIR\${EXE}" "" "$INSTDIR\horizon-breaker.ico"
SectionEnd

; an in-game update runs this installer silently: keep the desktop as the player left it
Function SilentShortcut
  IfSilent 0 done
  IfFileExists "$DESKTOP\${APP}.lnk" done
  !insertmacro UnselectSection ${SecDesktop}
  done:
FunctionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecMain} "The game, with a Start menu entry."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "Put a ${APP} shortcut on the desktop."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\horizon-breaker.ico"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\FONT-LICENSE.txt"
  Delete "$INSTDIR\README.txt"
  Delete "$INSTDIR\software\horizon-breaker.exe"
  Delete "$INSTDIR\software\opengl32.dll"
  Delete "$INSTDIR\software\libgallium_wgl.dll"
  Delete "$INSTDIR\software\MESA-NOTICE.txt"
  RMDir "$INSTDIR\software"
  Delete "$INSTDIR\music\*.ogg"
  RMDir "$INSTDIR\music"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${APP}\${APP}.lnk"
  Delete "$SMPROGRAMS\${APP}\Uninstall ${APP}.lnk"
  RMDir "$SMPROGRAMS\${APP}"
  Delete "$DESKTOP\${APP}.lnk"
  DeleteRegKey HKLM "${UNINST_KEY}"
  DeleteRegKey HKLM "Software\HorizonBreaker"
  ; progress and settings (in %APPDATA%\horizon-breaker) are kept
SectionEnd
