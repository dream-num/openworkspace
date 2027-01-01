; The installer for Windows: for the signed-in person alone, so that nobody is asked for an administrator. It has nothing
; to ask: it shows how far it is, and opens the client in place of a last page. An update runs it with /S /UPDATE: it
; waits for the client to end, takes its place and starts it again.
; A workspace gives it out under a name with its own address, and whoever installs it for others says /WORKSPACE=<address>:
; the client offers that address at its first start (computer/src/preset.rs).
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
; What the installer leaves for the client.
!define GIVEN "Software\Open Workspace"
; The workspace on this computer, where the person has one (computer/src/local.rs).
!define LOCAL "$LOCALAPPDATA\Open Workspace Local"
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

LangString CONTENT ${LANG_ENGLISH} "The workspace on this computer is removed too. Delete what is in it as well?$\n$\nIf you keep it, it is there again when you install Open Workspace and open it."
LangString CONTENT ${LANG_SIMPCHINESE} "这台电脑上的工作区也会移除。是否同时删除里面的内容？$\n$\n如果保留，以后重新安装 Open Workspace 并打开它时，内容还在。"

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
  ; Only offer a viewer in Open With. The existing document associations stay as they are.
  WriteRegStr HKCU "Software\Classes\.xlsx\OpenWithProgids" "OpenWorkspace.Document" ""
  WriteRegStr HKCU "Software\Classes\.docx\OpenWithProgids" "OpenWorkspace.Document" ""
  WriteRegStr HKCU "Software\Classes\.pptx\OpenWithProgids" "OpenWorkspace.Document" ""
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
  ${GetOptions} $0 "/WORKSPACE=" $1
  ${IfNot} ${Errors}
    WriteRegStr HKCU "${GIVEN}" "WorkspaceAddress" "$1"
  ${EndIf}
  ClearErrors
  ${GetOptions} $0 "/UPDATE" $1
  ${IfNot} ${Errors}
    Exec '"$INSTDIR\${EXE}"'
  ${Else}
    ; The client reads the address out of the name. An update has a name of its own.
    StrCpy $1 $EXEFILE 15
    ${If} $1 == "Open-Workspace-"
      WriteRegStr HKCU "${GIVEN}" "Installer" "$EXEFILE"
    ${EndIf}
    ${IfNot} ${Silent}
      Exec '"$INSTDIR\${EXE}"'
    ${EndIf}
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
  DeleteRegValue HKCU "Software\Classes\.xlsx\OpenWithProgids" "OpenWorkspace.Document"
  DeleteRegValue HKCU "Software\Classes\.docx\OpenWithProgids" "OpenWorkspace.Document"
  DeleteRegValue HKCU "Software\Classes\.pptx\OpenWithProgids" "OpenWorkspace.Document"
  DeleteRegKey HKCU "Software\Classes\.owlink"
  DeleteRegKey HKCU "Software\Classes\.indrive"
  DeleteRegKey HKCU "${GIVEN}"
  DeleteRegKey HKCU "${UNINSTALL}"
  RMDir /r "$INSTDIR"
  RMDir /r "$LOCALAPPDATA\Open Workspace"
  ; A shared workspace can still be serving after the client exits. Preserve its program and data.
  ${If} ${FileExists} "${LOCAL}\data\team\team-access.json"
    Return
  ${EndIf}
  ${If} ${FileExists} "${LOCAL}\data\local-host.json"
    Return
  ${EndIf}
  ; What the person made in it goes only when they say so.
  ${If} ${FileExists} "${LOCAL}\data\*.*"
    MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "$(CONTENT)" /SD IDNO IDNO keeps
    RMDir /r "${LOCAL}\data"
    keeps:
  ${EndIf}
  RMDir /r "${LOCAL}\program"
  RMDir /r "${LOCAL}\program.new"
  Delete "${LOCAL}\download.part"
  Delete "${LOCAL}\local.json"
  RMDir "${LOCAL}"
SectionEnd
