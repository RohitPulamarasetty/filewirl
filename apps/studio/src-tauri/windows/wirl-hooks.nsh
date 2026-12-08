; Explorer entry points for Wirl, for this user only. No shell extension is
; loaded: both start Filewirl with the selected files.
; - Context menu: Explorer starts one process per file; the running app
;   gathers them. MultiSelectModel lifts the default 15-file limit to 100.
; - Send to: one process receives every file, in order.

!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr HKCU "Software\Classes\*\shell\FilewirlWirl" "" "Quick actions with Filewirl"
  WriteRegStr HKCU "Software\Classes\*\shell\FilewirlWirl" "Icon" '"$INSTDIR\${MAINBINARYNAME}.exe",0'
  WriteRegStr HKCU "Software\Classes\*\shell\FilewirlWirl" "MultiSelectModel" "Player"
  WriteRegStr HKCU "Software\Classes\*\shell\FilewirlWirl\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" --wirl -- "%1"'
  CreateShortcut "$SENDTO\Filewirl quick actions.lnk" "$INSTDIR\${MAINBINARYNAME}.exe" "--wirl --"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  DeleteRegKey HKCU "Software\Classes\*\shell\FilewirlWirl"
  Delete "$SENDTO\Filewirl quick actions.lnk"
!macroend
