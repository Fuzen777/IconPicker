; Icon Picker's own steps in its per-user installer, which Tauri's NSIS template includes and calls (bundle > windows > nsis >
; installerHooks in tauri.conf.json). It comes before the template defines PRODUCTNAME, so functions use $(^Name), the same.

; Tauri installs to %LocalAppData%\<product name>, which is where the app keeps its data. The app goes to Programs instead,
; as other per-user apps do, and never next to that data, whatever folder is asked for. This runs before the page that asks
; for the folder, and again in the first section: a silent install has no page.
!define MUI_CUSTOMFUNCTION_GUIINIT KeepOutOfDataFolder

Function KeepOutOfDataFolder
  ${If} $INSTDIR == "$LOCALAPPDATA\$(^Name)"
    StrCpy $INSTDIR "$LOCALAPPDATA\Programs\$(^Name)"
  ${EndIf}
FunctionEnd

Section "-KeepOutOfDataFolder"
  Call KeepOutOfDataFolder
SectionEnd

; The uninstaller's "Delete the application data" box is hidden, and so never ticked: settings and saved icons are kept, and
; the box wouldn't delete them anyway. It is the template's only check box.
!undef __NSD_CheckBox_STYLE
!define __NSD_CheckBox_STYLE ${WS_CHILD}|${BS_AUTOCHECKBOX}

; The app takes away what it put outside its own files: its file types, the right-click entry when it opens this copy (it then answers 10,
; ENTRY_WAS_ON in lib.rs), and its folder's icon. An installer run with /UPDATE keeps both. Installing by hand over an older version can uninstall
; that one first, so the entry is remembered, and comes back with the next install.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --before-uninstall' $0
    ${If} $0 = 10
      WriteRegDWORD SHCTX "${MANUPRODUCTKEY}" "RightClickEntry" 1
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ReadRegDWORD $0 SHCTX "${MANUPRODUCTKEY}" "RightClickEntry"
  ${If} $0 = 1
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --turn-on-right-click-entry'
    DeleteRegValue SHCTX "${MANUPRODUCTKEY}" "RightClickEntry"
  ${EndIf}
!macroend
