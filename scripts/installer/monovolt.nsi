; The Windows installer of MonoVolt, the VST3 and CLAP bass synth plugin (crates/monovolt).
; Built by scripts/package-monovolt-installer.sh, which passes the defines below.
;
;   VERSION   the version of crates/monovolt/Cargo.toml (x.y.z)
;   STAGEDIR  the folder with LICENSE.txt and README.txt (CRLF)
;   PLUGINDIR the folder with MonoVolt.vst3 (a folder) and MonoVolt.clap (a file)
;   ICON      the icon of the installer and the uninstaller
;   OUTFILE   the installer to write
;
; Per machine, as OpenRB-338's installer: the bundles go to the plugin folders every host scans,
; $COMMONFILES64\VST3 and $COMMONFILES64\CLAP (both components on by default), which need
; administrator rights. The uninstaller, the license and the readme go to
; $PROGRAMFILES64\MonoVolt, the uninstall entry and the install record to HKLM (64-bit view).
; The uninstaller removes the two bundles named in the record, never the shared folders.
;
; /S runs silently; /VST3=0|1 and /CLAP=0|1 (default 1) set the components, /VST3DIR=DIR and
; /CLAPDIR=DIR choose another plugin folder.

Unicode true
SetCompressor /SOLID lzma
RequestExecutionLevel admin
ManifestDPIAware true

!ifndef VERSION | STAGEDIR | PLUGINDIR | ICON | OUTFILE
  !error "VERSION, STAGEDIR, PLUGINDIR, ICON and OUTFILE must be defined (-D)"
!endif

!define NAME "MonoVolt"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"
!define APP_KEY "Software\${NAME}"
!define VST3_NAME "${NAME}.vst3"
!define CLAP_NAME "${NAME}.clap"

Var Vst3Dir
Var ClapDir

Name "${NAME}"
OutFile "${OUTFILE}"
InstallDir "$PROGRAMFILES64\${NAME}"
BrandingText "${NAME} ${VERSION} (x64)"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "FileDescription" "${NAME} installer (x64)"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "GPL-3.0-only"

!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"
!include "Sections.nsh"
!insertmacro GetParameters
!insertmacro GetOptions

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_ABORTWARNING

!define MUI_WELCOMEPAGE_TEXT "This installs ${NAME} ${VERSION}, a monophonic acid bass synth, as a VST3 and a CLAP instrument plugin for all users of this computer.$\r$\n$\r$\nThe installer is not signed, which is why Windows asks whether to run it. It needs administrator rights (the plugin folders are shared by all users)."
!insertmacro MUI_PAGE_WELCOME
!define MUI_LICENSEPAGE_TEXT_TOP "${NAME} is free software under the GNU General Public License, version 3 only."
!insertmacro MUI_PAGE_LICENSE "${STAGEDIR}\LICENSE.txt"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_SHOWREADME "$INSTDIR\README.txt"
!define MUI_FINISHPAGE_SHOWREADME_TEXT "Show the readme"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_UNPAGE_FINISH

!insertmacro MUI_LANGUAGE "English"

; ---------------------------------------------------------------------------------------------

Section "-Core" SecCore
  SetOutPath "$INSTDIR"
  File "${STAGEDIR}\LICENSE.txt"
  File "${STAGEDIR}\README.txt"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKLM "${APP_KEY}" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "${APP_KEY}" "Version" "${VERSION}"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayName" "${NAME} (VST3/CLAP)"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINST_KEY}" "Publisher" "${NAME}"
  WriteRegStr HKLM "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${UNINST_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKLM "${UNINST_KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKLM "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINST_KEY}" "NoRepair" 1
SectionEnd

; An earlier copy of a bundle goes first, so an upgrade leaves no stale file. A host that holds
; the old VST3 folder open keeps it: the installer says so and aborts.
Section "VST3 plugin" SecVst3
  ReadRegStr $2 HKLM "${APP_KEY}" "Vst3Dir"
  ${If} $2 != ""
  ${AndIf} $2 != $Vst3Dir
    RMDir /r "$2\${VST3_NAME}"
  ${EndIf}
  CreateDirectory "$Vst3Dir"
  RMDir /r "$Vst3Dir\${VST3_NAME}"
  ${If} ${FileExists} "$Vst3Dir\${VST3_NAME}"
    MessageBox MB_OK|MB_ICONEXCLAMATION "The old $Vst3Dir\${VST3_NAME} could not be removed: a host may have it open. Close the host and install again." /SD IDOK
    Abort "The old ${VST3_NAME} could not be removed."
  ${EndIf}
  SetOutPath "$Vst3Dir\${VST3_NAME}"
  File /r "${PLUGINDIR}\${VST3_NAME}\*.*"
  WriteRegStr HKLM "${APP_KEY}" "Vst3Dir" "$Vst3Dir"
SectionEnd

Section "CLAP plugin" SecClap
  ReadRegStr $2 HKLM "${APP_KEY}" "ClapDir"
  ${If} $2 != ""
  ${AndIf} $2 != $ClapDir
    Delete "$2\${CLAP_NAME}"
  ${EndIf}
  CreateDirectory "$ClapDir"
  SetOutPath "$ClapDir"
  File "${PLUGINDIR}\${CLAP_NAME}"
  WriteRegStr HKLM "${APP_KEY}" "ClapDir" "$ClapDir"
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecVst3} "The VST3 instrument ${VST3_NAME}, in Program Files\Common Files\VST3. Rescan plugins in your host."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecClap} "The CLAP instrument ${CLAP_NAME}, in Program Files\Common Files\CLAP. Rescan plugins in your host."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

!macro OptionSection NAME SEC
  ClearErrors
  ${GetOptions} $0 "/${NAME}=" $1
  ${IfNot} ${Errors}
    ${If} $1 == "1"
      !insertmacro SelectSection ${SEC}
    ${Else}
      !insertmacro UnselectSection ${SEC}
    ${EndIf}
  ${EndIf}
!macroend

Function .onInit
  SetRegView 64
  SetShellVarContext all
  ${GetParameters} $0
  !insertmacro OptionSection "VST3" ${SecVst3}
  !insertmacro OptionSection "CLAP" ${SecClap}
  StrCpy $Vst3Dir "$COMMONFILES64\VST3"
  StrCpy $ClapDir "$COMMONFILES64\CLAP"
  ClearErrors
  ${GetOptions} $0 "/VST3DIR=" $1
  ${IfNot} ${Errors}
  ${AndIf} $1 != ""
    StrCpy $Vst3Dir $1
  ${EndIf}
  ClearErrors
  ${GetOptions} $0 "/CLAPDIR=" $1
  ${IfNot} ${Errors}
  ${AndIf} $1 != ""
    StrCpy $ClapDir $1
  ${EndIf}
  ClearErrors
FunctionEnd

; ---------------------------------------------------------------------------------------------

Function un.onInit
  SetRegView 64
  SetShellVarContext all
FunctionEnd

Section "Uninstall"
  ReadRegStr $2 HKLM "${APP_KEY}" "Vst3Dir"
  ${If} $2 != ""
    RMDir /r "$2\${VST3_NAME}"
    ${If} ${FileExists} "$2\${VST3_NAME}"
      DetailPrint "$2\${VST3_NAME} could not be removed (a host has it open?). Delete it by hand."
    ${EndIf}
  ${EndIf}
  ReadRegStr $2 HKLM "${APP_KEY}" "ClapDir"
  ${If} $2 != ""
    Delete "$2\${CLAP_NAME}"
    ${If} ${FileExists} "$2\${CLAP_NAME}"
      DetailPrint "$2\${CLAP_NAME} could not be removed (a host has it open?). Delete it by hand."
    ${EndIf}
  ${EndIf}
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\README.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKLM "${UNINST_KEY}"
  DeleteRegKey HKLM "${APP_KEY}"
SectionEnd
