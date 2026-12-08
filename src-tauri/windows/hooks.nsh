; Remove per-user data when the app is uninstalled.
; The SQLite database lives in %APPDATA%\clouddesk (app_config_dir) and the
; preview cache plus the WebView2 profile live in %LOCALAPPDATA%\clouddesk
; (app_cache_dir). Run after the app has exited so files are no longer locked.
!macro NSIS_HOOK_POSTUNINSTALL
  RMDir /r "$APPDATA\clouddesk"
  RMDir /r "$LOCALAPPDATA\clouddesk"
!macroend