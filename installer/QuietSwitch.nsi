Unicode true

!include "MUI2.nsh"
!include "x64.nsh"
!include "WinVer.nsh"
!include "nsDialogs.nsh"

Var DesktopShortcut
Var DesktopCheckbox

!define APP_NAME "Quiet Switch"
!define APP_PUBLISHER "Yamen Alshafai"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\QuietSwitch"
!define STARTUP_KEY "Software\Microsoft\Windows\CurrentVersion\Run"

Name "${APP_NAME}"
OutFile "/output/Quiet-Switch-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Quiet Switch"
InstallDirRegKey HKCU "${UNINSTALL_KEY}" "InstallLocation"
RequestExecutionLevel user
SetCompressor /SOLID lzma

VIProductVersion "${APP_VERSION}.0"
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "ProductVersion" "${APP_VERSION}"
VIAddVersionKey "FileVersion" "${APP_VERSION}"
VIAddVersionKey "FileDescription" "Quiet Switch Setup"
VIAddVersionKey "Comments" "${APP_RELEASE_LABEL}"
VIAddVersionKey "CompanyName" "${APP_PUBLISHER}"
VIAddVersionKey "LegalCopyright" "Built by Yamen Alshafai"

!define MUI_ICON "/src/src/QuietSwitch/QuietSwitch.ico"
!define MUI_UNICON "/src/src/QuietSwitch/QuietSwitch.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "/src/Setup-Wizard.bmp"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_RIGHT
!define MUI_HEADERIMAGE_BITMAP "/src/Setup-Header.bmp"
!define MUI_FINISHPAGE_TEXT "$(ReadyText)"
!define MUI_FINISHPAGE_RUN "$INSTDIR\QuietSwitch.exe"
!define MUI_FINISHPAGE_RUN_PARAMETERS "--show"
!define MUI_FINISHPAGE_RUN_TEXT "$(OpenApp)"
!define MUI_FINISHPAGE_SHOWREADME "$INSTDIR\About.txt"
!define MUI_FINISHPAGE_SHOWREADME_TEXT "$(ReadAbout)"
!define MUI_FINISHPAGE_SHOWREADME_NOTCHECKED
!define MUI_ABORTWARNING

!insertmacro MUI_PAGE_WELCOME
Page custom ShortcutPage ShortcutPageLeave
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "French"
!insertmacro MUI_LANGUAGE "Arabic"

LangString ReadyText ${LANG_ENGLISH} "Quiet Switch is ready. Find it in Start and in the notification area."
LangString ReadyText ${LANG_FRENCH} "Quiet Switch est prêt. Retrouvez-le dans Démarrer et dans la zone de notification."
LangString ReadyText ${LANG_ARABIC} "أصبح Quiet Switch جاهزًا. ستجده في قائمة ابدأ ومنطقة الإعلام."
LangString OpenApp ${LANG_ENGLISH} "Open Quiet Switch"
LangString OpenApp ${LANG_FRENCH} "Ouvrir Quiet Switch"
LangString OpenApp ${LANG_ARABIC} "فتح Quiet Switch"
LangString ReadAbout ${LANG_ENGLISH} "Read about Quiet Switch"
LangString ReadAbout ${LANG_FRENCH} "Lire la présentation de Quiet Switch"
LangString ReadAbout ${LANG_ARABIC} "قراءة نبذة عن Quiet Switch"
LangString ShortcutsTitle ${LANG_ENGLISH} "Shortcuts"
LangString ShortcutsTitle ${LANG_FRENCH} "Raccourcis"
LangString ShortcutsTitle ${LANG_ARABIC} "الاختصارات"
LangString ShortcutsSubtitle ${LANG_ENGLISH} "Choose where to open Quiet Switch."
LangString ShortcutsSubtitle ${LANG_FRENCH} "Choisissez comment ouvrir Quiet Switch."
LangString ShortcutsSubtitle ${LANG_ARABIC} "اختر من أين تفتح Quiet Switch."
LangString StartMenuShortcut ${LANG_ENGLISH} "Setup adds Quiet Switch to your Start menu."
LangString StartMenuShortcut ${LANG_FRENCH} "Quiet Switch est ajouté au menu Démarrer."
LangString StartMenuShortcut ${LANG_ARABIC} "يضيف برنامج التثبيت Quiet Switch إلى قائمة ابدأ."
LangString DesktopChoice ${LANG_ENGLISH} "Create a desktop shortcut"
LangString DesktopChoice ${LANG_FRENCH} "Créer un raccourci sur le bureau"
LangString DesktopChoice ${LANG_ARABIC} "إنشاء اختصار على سطح المكتب"

Function .onInit
    SetShellVarContext current
    IfSilent +2
    !insertmacro MUI_LANGDLL_DISPLAY
    ReadRegDWORD $DesktopShortcut HKCU "${UNINSTALL_KEY}" "DesktopShortcut"
    IfErrors 0 +2
    StrCpy $DesktopShortcut ${BST_UNCHECKED}
    ClearErrors
    ${If} ${AtLeastBuild} 19041
        Return
    ${EndIf}
    MessageBox MB_ICONSTOP "Quiet Switch requires Windows 10 build 19041 or later." /SD IDOK
    SetErrorLevel 3
    Abort
FunctionEnd

Function ShortcutPage
    !insertmacro MUI_HEADER_TEXT "$(ShortcutsTitle)" "$(ShortcutsSubtitle)"
    nsDialogs::Create 1018
    Pop $0
    StrCmp $0 error 0 +2
    Abort
    ${NSD_CreateLabel} 0u 8u 100% 20u "$(StartMenuShortcut)"
    Pop $0
    ${NSD_CreateCheckbox} 0u 36u 100% 14u "$(DesktopChoice)"
    Pop $DesktopCheckbox
    StrCmp $DesktopShortcut ${BST_CHECKED} 0 +2
    ${NSD_Check} $DesktopCheckbox
    nsDialogs::Show
FunctionEnd

Function ShortcutPageLeave
    ${NSD_GetState} $DesktopCheckbox $DesktopShortcut
FunctionEnd

Function CheckInstallTarget
    targetRetry:
        IfFileExists "$INSTDIR\QuietSwitch.exe" 0 targetReady
        System::Call 'kernel32::CreateFileW(w "$INSTDIR\QuietSwitch.exe", i 0x40000000, i 7, p 0, i 3, i 0x80, p 0) p.r0'
        IntCmp $0 -1 targetUnavailable
        System::Call 'kernel32::CloseHandle(p r0)'
        Goto targetReady

    targetUnavailable:
        MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Setup cannot replace Quiet Switch. If it is running, open its tray menu and choose Exit Quiet Switch. Then choose Retry." /SD IDCANCEL IDRETRY targetRetry
        SetErrorLevel 3
        Abort
    targetReady:
        ClearErrors
FunctionEnd

Section "Quiet Switch"
    Call CheckInstallTarget
    SetOutPath "$INSTDIR"
    ClearErrors
    ${If} ${IsNativeARM64}
        File /oname=QuietSwitch.exe "/payload/win-arm64/QuietSwitch.exe"
    ${ElseIf} ${RunningX64}
        File /oname=QuietSwitch.exe "/payload/win-x64/QuietSwitch.exe"
    ${Else}
        File /oname=QuietSwitch.exe "/payload/win-x86/QuietSwitch.exe"
    ${EndIf}
    IfErrors installFailed
    File "/src/README.md"
    File "/src/About.txt"
    File "/src/LICENSE"
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    SetOutPath "$INSTDIR\licenses"
    File "/notices/Microsoft-dotnet-LICENSE.txt"
    File "/notices/Microsoft-dotnet-ThirdPartyNotices.txt"
    SetOutPath "$INSTDIR"
    CreateShortcut "$SMPROGRAMS\Quiet Switch.lnk" "$INSTDIR\QuietSwitch.exe" "--show"
    IfErrors installFailed
    ReadRegDWORD $0 HKCU "${UNINSTALL_KEY}" "DesktopShortcut"
    ClearErrors
    ${If} $DesktopShortcut == ${BST_CHECKED}
        CreateShortcut "$DESKTOP\Quiet Switch.lnk" "$INSTDIR\QuietSwitch.exe" "--show"
    ${ElseIf} $0 == ${BST_CHECKED}
        Delete "$DESKTOP\Quiet Switch.lnk"
    ${EndIf}
    IfErrors installFailed
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "DesktopShortcut" $DesktopShortcut
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${APP_VERSION}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "${APP_PUBLISHER}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\QuietSwitch.exe,0"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
    IfErrors installFailed
    Goto installDone

    installFailed:
        MessageBox MB_ICONSTOP "Setup could not complete. Close the installed Quiet Switch app if it is running and try again." /SD IDOK
        SetErrorLevel 3
        Abort
    installDone:
SectionEnd

Function un.onInit
    SetShellVarContext current
FunctionEnd

Section "Uninstall"
    IfFileExists "$INSTDIR\QuietSwitch.exe" 0 removeOtherFiles
    ClearErrors
    Delete "$INSTDIR\QuietSwitch.exe"
    IfErrors 0 removeOtherFiles
    MessageBox MB_ICONSTOP "Close Quiet Switch from its notification-area menu and try uninstalling again." /SD IDOK
    SetErrorLevel 3
    Abort

    removeOtherFiles:
        ReadRegStr $0 HKCU "${STARTUP_KEY}" "QuietSwitch"
        StrCmp $0 '"$INSTDIR\QuietSwitch.exe"' 0 +2
        DeleteRegValue HKCU "${STARTUP_KEY}" "QuietSwitch"
        Delete "$SMPROGRAMS\Quiet Switch.lnk"
        ReadRegDWORD $0 HKCU "${UNINSTALL_KEY}" "DesktopShortcut"
        StrCmp $0 ${BST_CHECKED} 0 +2
        Delete "$DESKTOP\Quiet Switch.lnk"
        Delete "$INSTDIR\README.md"
        Delete "$INSTDIR\About.txt"
        Delete "$INSTDIR\LICENSE"
        Delete "$INSTDIR\licenses\Microsoft-dotnet-LICENSE.txt"
        Delete "$INSTDIR\licenses\Microsoft-dotnet-ThirdPartyNotices.txt"
        RMDir "$INSTDIR\licenses"
        Delete "$INSTDIR\Uninstall.exe"
        RMDir "$INSTDIR"
        DeleteRegKey HKCU "${UNINSTALL_KEY}"
SectionEnd
