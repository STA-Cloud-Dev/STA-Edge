; The display name changed, but existing per-user installations and app data
; keep their identity. Never execute the old uninstaller or remove app data.
Var StaLegacyInstallDir
Var StaLegacyUpgrade

!macro NSIS_HOOK_PREINSTALL
  StrCpy $StaLegacyUpgrade 0
  ReadRegStr $StaLegacyInstallDir HKCU "Software\${MANUFACTURER}\STA Proxy Manager" ""
  ${If} $StaLegacyInstallDir != ""
    ; Preserve explicit/custom destinations. Only replace the new default path.
    ${If} $INSTDIR == "$LOCALAPPDATA\${PRODUCTNAME}"
      ${If} ${FileExists} "$StaLegacyInstallDir\${MAINBINARYNAME}.exe"
        StrCpy $INSTDIR $StaLegacyInstallDir
        SetOutPath $INSTDIR
      ${EndIf}
    ${EndIf}
    ${If} $INSTDIR == $StaLegacyInstallDir
      StrCpy $StaLegacyUpgrade 1
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; New install records have been written successfully at this point.
  ${If} $StaLegacyUpgrade == 1
    DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\STA Proxy Manager"
    DeleteRegKey HKCU "Software\${MANUFACTURER}\STA Proxy Manager"
  ${EndIf}
!macroend
