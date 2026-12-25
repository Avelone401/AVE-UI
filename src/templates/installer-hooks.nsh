; Waits up to 10 seconds until a program is closed
!macro AVE_WAIT_UNTIL_CLOSED EXE
  ${For} $1 1 20
    nsis_tauri_utils::FindProcess "${EXE}"
    Pop $0
    ${If} $0 <> 0
      ${ExitFor}
    ${EndIf}
    Sleep 500
  ${Next}
!macroend

; Asks the app to close by itself: it gives the taskbar of Windows back, a killed app can't
!macro AVE_CLOSE_APP
  ${If} ${FileExists} "$INSTDIR\aveui.exe"
    DetailPrint 'Exec: aveui.exe quit'
    nsExec::Exec /TIMEOUT=5000 '"$INSTDIR\aveui.exe" quit'
    Pop $0
    ${If} $0 == "0"
      !insertmacro AVE_WAIT_UNTIL_CLOSED "ave-ui.exe"
      !insertmacro AVE_WAIT_UNTIL_CLOSED "ave-ui-service.exe"
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro AVE_CLOSE_APP

  StrCpy $1 "taskkill.exe /F /T /IM ave-ui-service.exe"
  DetailPrint 'Exec: $1'
  nsExec::Exec $1
  Pop $0

  StrCpy $1 "taskkill.exe /F /T /IM ave-ui.exe"
  DetailPrint 'Exec: $1'
  nsExec::Exec $1
  Pop $0

  ; Clean static folder to remove assets from previous versions
  DetailPrint 'Cleaning static folder from previous installation...'
  RMDir /r "$INSTDIR\static"

  DetailPrint 'Cleaning webview2 runtime from previous installation...'
  RMDir /r "$INSTDIR\runtime"

  File /a "${__FILEDIR__}\..\..\avehk.dll"
  File /a "${__FILEDIR__}\..\..\SHA256SUMS"
  File /a "${__FILEDIR__}\..\..\SHA256SUMS.sig"

!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Install the service
  DetailPrint 'Exec: ave-ui-service.exe install'
  nsExec::Exec '"$INSTDIR\ave-ui-service.exe" install'
  Pop $0
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro AVE_CLOSE_APP

  ; Gracefully stop the service
  DetailPrint 'Exec: ave-ui-service.exe stop'
  nsExec::Exec '"$INSTDIR\ave-ui-service.exe" stop'
  Pop $0
  ; Remove the service
  DetailPrint 'Exec: ave-ui-service.exe uninstall'
  nsExec::Exec '"$INSTDIR\ave-ui-service.exe" uninstall'
  Pop $0
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; Entry on the menu of the desktop, the app removes it when it closes but it could have been killed
  DeleteRegKey HKCU "Software\Classes\DesktopBackground\Shell\AVEUI.NextWallpaper"

  ; The equalizer would keep changing the sound, without the app that turns it off
  ReadRegStr $0 HKLM "SOFTWARE\EqualizerAPO" "ConfigPath"
  ${If} $0 != ""
  ${AndIf} $UpdateMode <> 1
  ${AndIf} ${FileExists} "$0\ave-ui.txt"
    FileOpen $1 "$0\ave-ui.txt" w
    FileWrite $1 "# AVE UI was uninstalled, this file does nothing.$\r$\n"
    FileClose $1
  ${EndIf}

  Delete "$INSTDIR\avehk.dll"
  Delete "$INSTDIR\SHA256SUMS"
  Delete "$INSTDIR\SHA256SUMS.sig"
!macroend
