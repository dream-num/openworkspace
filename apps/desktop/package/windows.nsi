; The installer for Windows: for the signed-in person alone, so that nobody is asked for an administrator. It has nothing
; to ask: it shows how far it is, and opens the client in place of a last page. An update runs it with /S /UPDATE: it
; waits for the client to end, takes its place and starts it again.
; scripts/desktop-package.ts gives FOLDER, OUT and VERSION.
Unicode true
; Drawn in the display's own points. Windows would enlarge a picture of it otherwise.
ManifestDPIAware true
ManifestSupportedOS all
!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

!define NAME "Open Workspace"
!define EXE "Open Workspace.exe"
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\Open Workspace"

Name "${NAME}"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\Open Workspace"
InstallDirRegKey HKCU "${UNINSTALL}" "InstallLocation"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText " "
VIProductVersion "0.0.0.0"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "${NAME}"
VIAddVersionKey "LegalCopyright" "The Open Workspace contributors"

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
; A line and a bar, without a list of the files.
ShowInstDetails nevershow
ShowUninstDetails nevershow
AutoCloseWindow true
!define MUI_PAGE_CUSTOMFUNCTION_SHOW WithoutButtons
!insertmacro MUI_PAGE_INSTFILES
!define MUI_UNCONFIRMPAGE_TEXT_TOP "$(UNINSTALLS)"
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "SimpChinese"
; What Windows itself is written in. NSIS would take Tahoma and SimSun.
SetFont /LANG=${LANG_ENGLISH} "Segoe UI" 9
SetFont /LANG=${LANG_SIMPCHINESE} "Microsoft YaHei UI" 9
LangString RUNNING ${LANG_ENGLISH} "Open Workspace is running. Quit it with Ctrl+Q, then try again."
LangString RUNNING ${LANG_SIMPCHINESE} "Open Workspace 正在运行。请按 Ctrl+Q 退出，然后重试。"

LangString UNINSTALLS ${LANG_ENGLISH} "The files in your sync folder that are on this computer stay here. What is only in Drive leaves the folder and stays in Drive."
LangString UNINSTALLS ${LANG_SIMPCHINESE} "同步文件夹中已在这台电脑上的文件会保留。仅在云端硬盘的文件会从文件夹中移除，但仍在云端硬盘里。"

; Back, Next and Cancel have nothing to do here.
Function WithoutButtons
  GetDlgItem $0 $HWNDPARENT 1
  ShowWindow $0 ${SW_HIDE}
  GetDlgItem $0 $HWNDPARENT 2
  ShowWindow $0 ${SW_HIDE}
  GetDlgItem $0 $HWNDPARENT 3
  ShowWindow $0 ${SW_HIDE}
FunctionEnd

; A program that runs cannot be written to. Half a minute is given to one that is ending.
!macro WAIT UN
Function ${UN}WaitForTheClient
  again:
  StrCpy $1 0
  ${Do}
    ${IfNot} ${FileExists} "$INSTDIR\${EXE}"
      Return
    ${EndIf}
    ClearErrors
    FileOpen $0 "$INSTDIR\${EXE}" a
    ${IfNot} ${Errors}
      FileClose $0
      Return
    ${EndIf}
    Sleep 250
    IntOp $1 $1 + 1
  ${LoopUntil} $1 > 120
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(RUNNING)" /SD IDCANCEL IDRETRY again
  Abort
FunctionEnd
!macroend
!insertmacro WAIT ""
!insertmacro WAIT "un."

Section
  Call WaitForTheClient
  RMDir /r "$INSTDIR\command"
  SetOutPath "$INSTDIR"
  File /r "${FOLDER}\*"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\${EXE}"

  WriteRegStr HKCU "Software\Classes\open-workspace" "" "URL:${NAME}"
  WriteRegStr HKCU "Software\Classes\open-workspace" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\open-workspace\DefaultIcon" "" '"$INSTDIR\${EXE}",0'
  WriteRegStr HKCU "Software\Classes\open-workspace\shell\open\command" "" '"$INSTDIR\${EXE}" "%1"'

  ; Documents of the sync folder that have no bytes of their own.
  WriteRegStr HKCU "Software\Classes\OpenWorkspace.Document" "" "${NAME}"
  WriteRegStr HKCU "Software\Classes\OpenWorkspace.Document\DefaultIcon" "" '"$INSTDIR\${EXE}",0'
  WriteRegStr HKCU "Software\Classes\OpenWorkspace.Document\shell\open\command" "" '"$INSTDIR\${EXE}" "%1"'
  WriteRegStr HKCU "Software\Classes\.owlink" "" "OpenWorkspace.Document"
  ; Files that are only in Drive, on a disk where Windows has none of its own for that.
  WriteRegStr HKCU "Software\Classes\.indrive" "" "OpenWorkspace.Document"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'

  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${UNINSTALL}" "Publisher" "Open Workspace"
  WriteRegStr HKCU "${UNINSTALL}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNINSTALL}" "EstimatedSize" $0

  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/UPDATE" $1
  ${IfNot} ${Errors}
  ${OrIfNot} ${Silent}
    Exec '"$INSTDIR\${EXE}"'
  ${EndIf}
SectionEnd

; What the client keeps of the workspace goes too. The person's own files, such as a synchronized folder, stay.
Section "Uninstall"
  Call un.WaitForTheClient
  ; Explorer forgets the synced folder. What is only in Drive stays there, and files that are here are ordinary ones.
  ExecWait '"$INSTDIR\${EXE}" --forget-folders'
  Delete "$SMPROGRAMS\${NAME}.lnk"
  Delete "$LOCALAPPDATA\Microsoft\WindowsApps\ows.cmd"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${NAME}"
  DeleteRegKey HKCU "Software\Classes\open-workspace"
  ; The name the client gave its notifications.
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\io.openworkspace.desktop"
  DeleteRegKey HKCU "Software\Classes\OpenWorkspace.Document"
  DeleteRegKey HKCU "Software\Classes\.owlink"
  DeleteRegKey HKCU "Software\Classes\.indrive"
  DeleteRegKey HKCU "${UNINSTALL}"
  RMDir /r "$INSTDIR"
  RMDir /r "$LOCALAPPDATA\Open Workspace"
SectionEnd
