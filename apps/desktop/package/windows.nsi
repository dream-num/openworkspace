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
!include "nsDialogs.nsh"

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
UninstPage custom un.LocalServer un.ConfirmLocal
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

LangString SERVER_TITLE ${LANG_ENGLISH} "Local workspace"
LangString SERVER_TITLE ${LANG_SIMPCHINESE} "本机工作区"
LangString SERVER_LEAD ${LANG_ENGLISH} "Only the workspace on this computer is affected."
LangString SERVER_LEAD ${LANG_SIMPCHINESE} "仅影响这台电脑上的本机工作区，其他工作区不受影响。"
LangString SCOPE ${LANG_ENGLISH} "What to uninstall"
LangString SCOPE ${LANG_SIMPCHINESE} "卸载范围"
LangString WORKSPACE_DATA ${LANG_ENGLISH} "Workspace data"
LangString WORKSPACE_DATA ${LANG_SIMPCHINESE} "工作区数据"
LangString STOP ${LANG_ENGLISH} "The local server will stop. Reinstall it to open the workspace again."
LangString STOP ${LANG_SIMPCHINESE} "本机服务器将停止运行。重新安装后即可打开工作区。"
LangString TEAM ${LANG_ENGLISH} "Team access is enabled. Removing the server will disconnect everyone."
LangString TEAM ${LANG_SIMPCHINESE} "团队访问已开启。卸载本机服务器会断开所有同事的连接。"
LangString PRIVATE ${LANG_ENGLISH} "Accounts, messages and files stay on this computer by default."
LangString PRIVATE ${LANG_SIMPCHINESE} "默认保留所有成员的账号、消息和文件。"
LangString LOST ${LANG_ENGLISH} "Everyone will lose their accounts, messages and files. Only a backup can restore them."
LangString LOST ${LANG_SIMPCHINESE} "所有成员的账号、消息和文件都将被删除，只能从备份恢复。"
LangString BOTH ${LANG_ENGLISH} "Uninstall the desktop app and local server"
LangString BOTH ${LANG_SIMPCHINESE} "卸载客户端和本机服务器"
LangString CLIENT ${LANG_ENGLISH} "Uninstall only the desktop app"
LangString CLIENT ${LANG_SIMPCHINESE} "仅卸载客户端"
LangString KEEP ${LANG_ENGLISH} "The server and its data stay here. Reinstall the app to manage the server."
LangString KEEP ${LANG_SIMPCHINESE} "保留本机服务器和工作区数据。重新安装客户端即可管理服务器。"
LangString SERVING ${LANG_ENGLISH} "Team access can continue until you sign out of Windows or restart. Reinstall the desktop app to manage or restart the server."
LangString SERVING ${LANG_SIMPCHINESE} "注销 Windows 或重启前，团队仍可访问。重装客户端可启动或管理服务器。"
LangString ERASE ${LANG_ENGLISH} "Permanently delete local workspace data too"
LangString ERASE ${LANG_SIMPCHINESE} "同时永久删除本机工作区数据"
LangString ERASE_CONFIRM ${LANG_ENGLISH} "Permanently delete the workspace for everyone? Its accounts, messages and files can only be recovered from a backup."
LangString ERASE_CONFIRM ${LANG_SIMPCHINESE} "确定永久删除本机工作区？所有成员的账号、消息和文件将被删除，只能从备份恢复。"
LangString BUSY ${LANG_ENGLISH} "Could not remove the local server. Close other clients and try again. For an older server, turn off team access first."
LangString BUSY ${LANG_SIMPCHINESE} "无法卸载本机服务器。请关闭其他客户端后重试。旧版服务器请先关闭团队访问。"
LangString DATA_ERROR ${LANG_ENGLISH} "Some workspace data could not be deleted. Check the local workspace folder before trying again."
LangString DATA_ERROR ${LANG_SIMPCHINESE} "未能删除全部工作区数据。请检查本机工作区文件夹后重试。"

Var Both
Var ClientOnly
Var DeleteData
Var KeepServer
Var Purge
Var Shared
Var Detail
Var DataDetail

Function un.DataChoice
  Pop $0
  ${NSD_GetState} $DeleteData $0
  ${If} $0 == ${BST_CHECKED}
    ${NSD_SetText} $DataDetail "$(LOST)"
  ${Else}
    ${NSD_SetText} $DataDetail "$(PRIVATE)"
  ${EndIf}
FunctionEnd

Function un.Choices
  Pop $0
  ${NSD_GetState} $ClientOnly $KeepServer
  ${If} $KeepServer == ${BST_CHECKED}
    ${NSD_Uncheck} $DeleteData
    EnableWindow $DeleteData 0
    ${NSD_SetText} $DataDetail "$(PRIVATE)"
    ${If} $Shared == 1
      ${NSD_SetText} $Detail "$(SERVING)"
    ${Else}
      ${NSD_SetText} $Detail "$(KEEP)"
    ${EndIf}
  ${Else}
    EnableWindow $DeleteData 1
    ${If} $Shared == 1
      ${NSD_SetText} $Detail "$(TEAM)"
    ${Else}
      ${NSD_SetText} $Detail "$(STOP)"
    ${EndIf}
  ${EndIf}
FunctionEnd

Function un.LocalServer
  ${IfNot} ${FileExists} "${LOCAL}\program\start.mjs"
  ${AndIfNot} ${FileExists} "${LOCAL}\data\*.*"
    Abort
  ${EndIf}
  !insertmacro MUI_HEADER_TEXT "$(SERVER_TITLE)" "$(SERVER_LEAD)"
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    MessageBox MB_OK|MB_ICONSTOP "$(BUSY)"
    Quit
  ${EndIf}
  StrCpy $Purge 0
  StrCpy $Shared 0
  StrCpy $KeepServer 0
  ${If} ${FileExists} "${LOCAL}\data\team\team-access.json"
    StrCpy $Shared 1
  ${EndIf}
  ${If} ${FileExists} "${LOCAL}\program\start.mjs"
    ${NSD_CreateGroupBox} 0 0 100% 75u "$(SCOPE)"
    Pop $0
    ${NSD_CreateRadioButton} 10u 13u 93% 13u "$(BOTH)"
    Pop $Both
    ${NSD_CreateRadioButton} 10u 30u 93% 13u "$(CLIENT)"
    Pop $ClientOnly
    ${NSD_CreateLabel} 10u 48u 93% 25u ""
    Pop $Detail
    ${NSD_Check} $Both
    ${NSD_OnClick} $Both un.Choices
    ${NSD_OnClick} $ClientOnly un.Choices
    StrCpy $1 80
  ${Else}
    StrCpy $1 0
  ${EndIf}
  ${NSD_CreateGroupBox} 0 "$1u" 100% 54u "$(WORKSPACE_DATA)"
  Pop $0
  IntOp $1 $1 + 13
  ${NSD_CreateCheckbox} 10u "$1u" 93% 13u "$(ERASE)"
  Pop $DeleteData
  ${NSD_OnClick} $DeleteData un.DataChoice
  IntOp $1 $1 + 17
  ${NSD_CreateLabel} 10u "$1u" 93% 22u "$(PRIVATE)"
  Pop $DataDetail
  ${If} ${FileExists} "${LOCAL}\program\start.mjs"
    Push $Both
    Call un.Choices
  ${EndIf}
  nsDialogs::Show
FunctionEnd

Function un.ConfirmLocal
  ${NSD_GetState} $DeleteData $Purge
  ${If} $Purge == ${BST_CHECKED}
    MessageBox MB_YESNO|MB_ICONEXCLAMATION|MB_DEFBUTTON2 "$(ERASE_CONFIRM)" /SD IDNO IDYES erase
    ${NSD_Uncheck} $DeleteData
    ${NSD_SetText} $DataDetail "$(PRIVATE)"
    StrCpy $Purge 0
    Abort
    erase:
  ${EndIf}
FunctionEnd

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
  ; Silent upgrades and removals must not disconnect an active team or discard data.
  ${If} ${Silent}
    ${If} ${FileExists} "${LOCAL}\data\team\team-access.json"
    ${OrIf} ${FileExists} "${LOCAL}\data\local-host.json"
      StrCpy $KeepServer 1
    ${EndIf}
  ${ElseIf} $Shared != 1
  ${AndIf} ${FileExists} "${LOCAL}\data\team\team-access.json"
    ; Access changed after the page opened. Do not disconnect anyone without warning.
    MessageBox MB_OK|MB_ICONSTOP "$(BUSY)"
    Abort
  ${EndIf}
  ${If} $KeepServer != ${BST_CHECKED}
  ${AndIf} ${FileExists} "${LOCAL}\*.*"
    ClearErrors
    ExecWait '"$INSTDIR\${EXE}" --remove-local-server' $0
    ${If} ${Errors}
    ${OrIf} $0 != 0
      MessageBox MB_OK|MB_ICONSTOP "$(BUSY)" /SD IDOK
      SetErrorLevel 1
      Abort
    ${EndIf}
    ${If} $Purge == ${BST_CHECKED}
      RMDir /r "${LOCAL}\data"
      ${If} ${FileExists} "${LOCAL}\data\*.*"
        MessageBox MB_OK|MB_ICONSTOP "$(DATA_ERROR)" /SD IDOK
        SetErrorLevel 1
        Abort
      ${EndIf}
      RMDir "${LOCAL}"
    ${EndIf}
  ${EndIf}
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
SectionEnd
