# -*- coding: utf-8 -*-
# SPDX-License-Identifier: GPL-3.0-or-later

Unicode true
RequestExecutionLevel user
SetCompressor /SOLID zlib
Name "iTunes Upload Helper"
OutFile "${SETUP}"
InstallDir "$LOCALAPPDATA\Programs\iTunes Upload Helper"
!define ARP "Software\Microsoft\Windows\CurrentVersion\Uninstall\org.kamiyashizumi.itunes-upload-helper"
InstallDirRegKey HKCU "${ARP}" "InstallLocation"

VIProductVersion "${VERSION}"
VIFileVersion "${VERSION}"
VIAddVersionKey /LANG=1033 "ProductName" "iTunes Upload Helper"
VIAddVersionKey /LANG=1033 "FileDescription" "iTunes Upload Helper Setup"
VIAddVersionKey /LANG=1033 "CompanyName" "KamiyaShizumi"
VIAddVersionKey /LANG=1033 "LegalCopyright" "Copyright KamiyaShizumi and contributors"
VIAddVersionKey /LANG=1033 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "FileVersion" "${VERSION}"

!include MUI2.nsh
!include LogicLib.nsh
!include WinVer.nsh
!include x64.nsh
!include nsDialogs.nsh

!define MUI_ICON "${ICON_FILE}"
!define MUI_UNICON "${ICON_FILE}"
!define MUI_ABORTWARNING
!define MUI_UNABORTWARNING
!insertmacro MUI_PAGE_LICENSE "${LICENSE_FILE}"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
UninstPage custom un.Options un.OptionsLeave
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "SimpChinese"

LangString Unsupported ${LANG_ENGLISH} "This installer requires Windows 10 or later on x64."
LangString Unsupported ${LANG_SIMPCHINESE} "此安装包需要 Windows 10 或更新的 x64 系统。"
LangString Existing ${LANG_ENGLISH} "An installation is registered at $ExistingRoot. Select that folder to upgrade."
LangString Existing ${LANG_SIMPCHINESE} "程序已登记在 $ExistingRoot。请选择该目录进行升级。"
LangString Busy ${LANG_ENGLISH} "Close iTunes Upload Helper and wait for its audio tasks to finish, then try again."
LangString Busy ${LANG_SIMPCHINESE} "请关闭 iTunes Upload Helper，等音频任务结束后重试。"
LangString Space ${LANG_ENGLISH} "The selected drive does not have enough available space."
LangString Space ${LANG_SIMPCHINESE} "所选磁盘的可用空间不足。"
LangString Location ${LANG_ENGLISH} "Choose a writable local folder dedicated to iTunes Upload Helper, or check the reported file."
LangString Location ${LANG_SIMPCHINESE} "请选择专用于 iTunes Upload Helper 的本机可写目录，或检查详情中列出的文件。"
LangString Older ${LANG_ENGLISH} "A newer build is already installed."
LangString Older ${LANG_SIMPCHINESE} "此目录已安装更新的构建。"
LangString Failed ${LANG_ENGLISH} "The operation could not finish. Review the details and try again."
LangString Failed ${LANG_SIMPCHINESE} "操作未完成。请查看详情后重试。"
LangString ClearData ${LANG_ENGLISH} "Remove settings and conversion history"
LangString ClearData ${LANG_SIMPCHINESE} "清除设置和转换历史"
LangString ClearHelp ${LANG_ENGLISH} "Settings and conversion history are kept by default. Selecting the option deletes them."
LangString ClearHelp ${LANG_SIMPCHINESE} "默认保留设置和转换历史。勾选后将清除这些记录。"
LangString Retained ${LANG_ENGLISH} "Files were kept in $INSTDIR."
LangString Retained ${LANG_SIMPCHINESE} "保留的文件位于 $INSTDIR。"
LangString Unregistered ${LANG_ENGLISH} "The registered installation directory is unavailable."
LangString Unregistered ${LANG_SIMPCHINESE} "找不到已登记的安装目录。"

Var ExistingRoot
Var CleanupCheckbox
Var CleanupMode

Function .onInit
  SetShellVarContext current
  SetRegView 64
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_ICONSTOP "$(Unsupported)" /SD IDOK
    SetErrorLevel 4
    Abort
  ${EndIf}
  ReadRegStr $ExistingRoot HKCU "${ARP}" "InstallLocation"
FunctionEnd

!macro DescribeError
  DetailPrint "$1"
  ${Switch} $0
    ${Case} 2
      StrCpy $2 "$(Busy)"
      ${Break}
    ${Case} 3
      StrCpy $2 "$(Space)"
      ${Break}
    ${Case} 4
      StrCpy $2 "$(Location)"
      ${Break}
    ${Case} 5
      StrCpy $2 "$(Older)"
      ${Break}
    ${Default}
      StrCpy $2 "$(Failed)"
      ${Break}
  ${EndSwitch}
  DetailPrint "$2"
  MessageBox MB_ICONEXCLAMATION "$2" /SD IDOK
  ${If} $0 == 2
  ${OrIf} $0 == 3
  ${OrIf} $0 == 4
  ${OrIf} $0 == 5
    SetErrorLevel $0
  ${Else}
    SetErrorLevel 1
  ${EndIf}
  Abort
!macroend

Section "Install"
  ${If} $ExistingRoot != ""
  ${AndIf} $ExistingRoot != $INSTDIR
    MessageBox MB_ICONEXCLAMATION "$(Existing)" /SD IDOK
    SetErrorLevel 4
    Abort
  ${EndIf}
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File /oname=maintenance.exe "${MAINTENANCE}"
  SetOutPath "$PLUGINSDIR\payload"
  File /r "${PAYLOAD}\*.*"
  ClearErrors
  WriteUninstaller "$PLUGINSDIR\payload\Uninstall.exe"
  ${If} ${Errors}
    StrCpy $0 1
    StrCpy $1 "Uninstall.exe"
    !insertmacro DescribeError
  ${EndIf}
  nsExec::ExecToStack /TIMEOUT=180000 '"$PLUGINSDIR\maintenance.exe" install "$INSTDIR" "$PLUGINSDIR\payload"'
  Pop $0
  Pop $1
  ${If} $0 != 0
    !insertmacro DescribeError
  ${EndIf}
  SetOutPath "$INSTDIR"
  ClearErrors
  WriteRegStr HKCU "${ARP}" "DisplayName" "iTunes Upload Helper"
  WriteRegStr HKCU "${ARP}" "Publisher" "KamiyaShizumi"
  WriteRegStr HKCU "${ARP}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${ARP}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${ARP}" "DisplayIcon" "$INSTDIR\program\iTunesUploadHelper.exe"
  WriteRegStr HKCU "${ARP}" "UninstallString" '"$INSTDIR\program\Uninstall.exe"'
  WriteRegStr HKCU "${ARP}" "QuietUninstallString" '"$INSTDIR\program\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${ARP}" "NoModify" 1
  WriteRegDWORD HKCU "${ARP}" "NoRepair" 1
  WriteRegDWORD HKCU "${ARP}" "EstimatedSize" ${PAYLOAD_KIB}
  CreateShortCut "$SMPROGRAMS\iTunes Upload Helper.lnk" "$INSTDIR\program\iTunesUploadHelper.exe"
  ${If} ${Errors}
    StrCpy $0 1
    StrCpy $1 "Windows registration"
    !insertmacro DescribeError
  ${EndIf}
SectionEnd

Function un.onInit
  SetShellVarContext current
  SetRegView 64
  StrCpy $CleanupMode "keep"
  ReadRegStr $ExistingRoot HKCU "${ARP}" "InstallLocation"
  GetFullPathName $0 "$INSTDIR\.."
  ${If} $ExistingRoot == ""
  ${OrIf} $0 != $ExistingRoot
    MessageBox MB_ICONEXCLAMATION "$(Unregistered)" /SD IDOK
    SetErrorLevel 4
    Abort
  ${EndIf}
  StrCpy $INSTDIR "$ExistingRoot"
FunctionEnd

Function un.Options
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}
  ${NSD_CreateLabel} 0 4u 100% 32u "$(ClearHelp)"
  Pop $0
  ${NSD_CreateCheckbox} 0 44u 100% 16u "$(ClearData)"
  Pop $CleanupCheckbox
  ${If} $CleanupMode == "clear"
    ${NSD_Check} $CleanupCheckbox
  ${EndIf}
  nsDialogs::Show
FunctionEnd

Function un.OptionsLeave
  ${NSD_GetState} $CleanupCheckbox $0
  StrCpy $CleanupMode "keep"
  ${If} $0 == ${BST_CHECKED}
    StrCpy $CleanupMode "clear"
  ${EndIf}
FunctionEnd

Section "Uninstall"
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File /oname=maintenance.exe "${MAINTENANCE}"
  nsExec::ExecToStack /TIMEOUT=180000 '"$PLUGINSDIR\maintenance.exe" uninstall "$INSTDIR" "$CleanupMode"'
  Pop $0
  Pop $1
  ${If} $0 != 0
  ${AndIf} $0 != 10
    !insertmacro DescribeError
  ${EndIf}
  ClearErrors
  Delete "$SMPROGRAMS\iTunes Upload Helper.lnk"
  DeleteRegKey HKCU "${ARP}"
  ${If} ${Errors}
    StrCpy $1 "Windows registration"
    !insertmacro DescribeError
  ${EndIf}
  ${If} $0 == 10
    DetailPrint "$(Retained)"
    MessageBox MB_ICONINFORMATION "$(Retained)" /SD IDOK
  ${EndIf}
SectionEnd
