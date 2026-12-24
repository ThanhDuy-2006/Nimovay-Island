; Custom NSIS hooks for Nimovay installer
; Tauri 2 NSIS installer hooks

; Before install: kill running instances
!macro NSIS_HOOK_PREINSTALL
  nsExec::Exec '"$SYSDIR\taskkill.exe" /F /IM ${MAINBINARYNAME}.exe'
  nsExec::Exec '"$SYSDIR\taskkill.exe" /F /IM island.exe'
!macroend

; After install: register startup entry
!macro NSIS_HOOK_POSTINSTALL
  ; Runtime migrates the old entry while preserving the user's enabled/disabled choice.
  ; A fresh install follows the autostart setting instead of forcing it on here.
!macroend

; Before uninstall: clean up startup entries (preserve during /UPDATE upgrade)
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Nimovay"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "Nimovay"
  ${EndIf}
!macroend
