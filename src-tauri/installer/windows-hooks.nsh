; NSIS installer hooks for TurboGet Native Messaging Host & magnet handler

!macro NSIS_HOOK_POSTINSTALL
  ; Native Messaging host manifests are generated cleanly per-user in %APPDATA%\turboget
  ; with the bundled $INSTDIR\turboget-host.exe path on first startup (both NSIS & MSI).

  ; Register magnet: URL protocol handler for TurboGet
  WriteRegStr HKCU "Software\Classes\magnet" "" "URL:Magnet Link"
  WriteRegStr HKCU "Software\Classes\magnet" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\magnet\shell\open\command" "" '"$INSTDIR\turboget.exe" "%1"'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Remove Native Messaging host registry keys upon uninstall
  DeleteRegKey HKCU "Software\Google\Chrome\NativeMessagingHosts\com.turboget.host"
  DeleteRegKey HKCU "Software\Microsoft\Edge\NativeMessagingHosts\com.turboget.host"
  DeleteRegKey HKCU "Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\com.turboget.host"
  DeleteRegKey HKCU "Software\Chromium\NativeMessagingHosts\com.turboget.host"
  DeleteRegKey HKCU "Software\Mozilla\NativeMessagingHosts\com.turboget.host"
  DeleteRegKey HKCU "Software\Classes\magnet"
!macroend
