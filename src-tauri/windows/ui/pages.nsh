!ifndef LIMA_PAGES_NSH
!define LIMA_PAGES_NSH

Var DirField
Var DoneTitle
Var DoneSub
Var DoneBody
Var DoneField
Var DoneHint
Var DoneRetry
Var DoneFolder
Var DoneClose

!macro LimaRetrackFocus _slot _handle _kind _fcA
  ${If} ${_handle} <> 0
    StrCpy $FcH${_slot} ${_handle}
    StrCpy $FcA${_slot} ${_fcA}
    StrCpy $FcK${_slot} ${_kind}
    StrCpy $FcOn${_slot} 0
  ${EndIf}
!macroend

!macro LimaRestoreDoneFocus
  !insertmacro LimaRetrackFocus 1 $DoneRetry 1 -1
  !insertmacro LimaRetrackFocus 2 $DoneFolder 0 -1
  !insertmacro LimaRetrackFocus 3 $DoneClose 0 1
!macroend

!macro LimaWizardFunctions _t1 _t2 _t3 _t4 _adoptStatus
Function ${LIMA_SELF}ShellApply
  !insertmacro LimaApplyShell
FunctionEnd

Function ${LIMA_SELF}CreateFrame
  !insertmacro LimaCreateFrame "${_t1}" "${_t2}" "${_t3}" "${_t4}"
FunctionEnd

Function ${LIMA_SELF}AdoptProgress
  !insertmacro LimaAdoptProgress "${_adoptStatus}"
FunctionEnd

Function ${LIMA_SELF}FocusPoll
  !insertmacro LimaFocusPollCore
FunctionEnd

Function ${LIMA_SELF}NavClick
  !insertmacro LimaNavClickCore
FunctionEnd

Function ${LIMA_SELF}ToggleChanged
  !insertmacro LimaToggleChangedCore
FunctionEnd

Function ${LIMA_SELF}TogglePeer
  !insertmacro LimaTogglePeerCore
FunctionEnd

Function ${LIMA_SELF}PagePaint
  !insertmacro LimaPagePaintCore
FunctionEnd
!macroend

!define LIMA_SELF ""
!insertmacro LimaWizardFunctions "Приветствие" "Папка установки" "Установка" "Завершение" 1

Function PageWelcome
  ${If} $PassiveMode = 1
    Abort
  ${EndIf}
  !insertmacro LimaPageBegin 1
  !insertmacro LimaHeading "Установка ${PRODUCTNAME}" "Версия ${VERSION}" $SubH
  !insertmacro LimaLabel $ContentX $BodyTop $ContentW $LineH "Мастер установит ${PRODUCTNAME} на этот компьютер." BODY $FontText $H1Label
  IntOp $R9 $BodyTop + $LineH
  !insertmacro LimaLabel $ContentX $R9 $ContentW $LineH "Перед продолжением закройте запущенный ${PRODUCTNAME}." MUTED $FontSub $SubLabel
  !insertmacro LimaFooter "" "Отмена" "Далее" 1
  !insertmacro LimaPageShow
  !insertmacro LimaPageEnd
FunctionEnd

Function PageReinstall
  StrCpy $ReinstallPageCheck 1
  StrCpy $WixMode 0
  StrCpy $0 0
  wix_loop:
    EnumRegKey $1 HKLM "SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall" $0
    StrCmp $1 "" wix_loop_done
    IntOp $0 $0 + 1
    ReadRegStr $R0 HKLM "SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\$1" "DisplayName"
    ReadRegStr $R1 HKLM "SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\$1" "Publisher"
    StrCmp "$R0$R1" "${PRODUCTNAME}${MANUFACTURER}" 0 wix_loop
    ReadRegStr $R0 HKLM "SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\$1" "UninstallString"
    ${StrCase} $R1 $R0 "L"
    ${StrLoc} $R0 $R1 "msiexec" ">"
    StrCmp $R0 0 0 wix_loop_done
    StrCpy $WixMode 1
    StrCpy $R6 "SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\$1"
    Goto compare_version
  wix_loop_done:

  ReadRegStr $R0 SHCTX "${UNINSTKEY}" ""
  ReadRegStr $R1 SHCTX "${UNINSTKEY}" "UninstallString"
  ${IfThen} "$R0$R1" == "" ${|} Abort ${|}

  compare_version:
  StrCpy $R4 "$(older)"
  ${If} $WixMode = 1
    ReadRegStr $R0 HKLM "$R6" "DisplayVersion"
  ${Else}
    ReadRegStr $R0 SHCTX "${UNINSTKEY}" "DisplayVersion"
  ${EndIf}
  ${IfThen} $R0 == "" ${|} StrCpy $R4 "$(unknown)" ${|}

  nsis_tauri_utils::SemverCompare "${VERSION}" $R0
  Pop $R0
  ${If} $R0 = 0
    StrCpy $R1 "$(alreadyInstalledLong)"
    StrCpy $R2 "$(addOrReinstall)"
    StrCpy $R3 "$(uninstallApp)"
  ${ElseIf} $R0 = 1
    StrCpy $R1 "$(olderOrUnknownVersionInstalled)"
    StrCpy $R2 "$(installOver)"
    StrCpy $R3 "$(uninstallBeforeInstalling)"
  ${ElseIf} $R0 = -1
    StrCpy $R1 "$(newerVersionInstalled)"
    StrCpy $R2 "$(installOver)"
    StrCpy $R3 "$(uninstallBeforeInstalling)"
    !if "${ALLOWDOWNGRADES}" == "false"
      StrCpy $R2 "$(uninstallBeforeInstalling)"
      StrCpy $R3 "$(dontUninstallDowngrade)"
    !endif
  ${Else}
    Abort
  ${EndIf}
  ${If} $WixMode = 1
    StrCpy $R2 "$(uninstallBeforeInstalling)"
    StrCpy $R3 "$(dontUninstall)"
  ${EndIf}

  ${If} $PassiveMode = 1
    Call PageLeaveReinstall
  ${Else}
    ${IfThen} $(^RTL) = 1 ${|} nsDialogs::SetRTL $(^RTL) ${|}
    !insertmacro LimaPageBegin 1
    !insertmacro LimaHeading "$(alreadyInstalled)" "$R1" $SubH2
    !insertmacro LimaDialogToggle 4 1 radio $ContentX $BodyTop $ContentW $R2
    IntOp $R9 $BodyTop + $LineH
    IntOp $R9 $R9 + $RowGap
    !insertmacro LimaDialogToggle 5 2 radio $ContentX $R9 $ContentW $R3
    ${NSD_Check} $TgN1
    !insertmacro LimaToggleDraw 1
    !insertmacro LimaToggleDraw 2
    !if "${ALLOWDOWNGRADES}" == "false"
      ${If} $R0 = -1
        !insertmacro LimaToggleDisabled 2
      ${EndIf}
    !endif
    !insertmacro LimaFooter "Назад" "Отмена" "Далее" 1
    !insertmacro LimaPageShow
    !insertmacro LimaPageEnd
    SendMessage $TgN2 ${LIMA_BM_GETCHECK} 0 0 $0
    ${If} $0 = 1
      StrCpy $ReinstallPageCheck 2
    ${EndIf}
  ${EndIf}
FunctionEnd

Function PageLeaveReinstall
  StrCpy $R1 $ReinstallPageCheck

  ${If} $WixMode = 1
    Goto reinst_uninstall
  ${EndIf}

  ${If} $UpdateMode = 1
    Goto reinst_done
  ${EndIf}

  ${If} $R1 = 1
    !if "${ALLOWDOWNGRADES}" == "false"
      ${If} $R0 = -1
        Goto reinst_uninstall
      ${EndIf}
    !endif
    Goto reinst_done
  ${EndIf}

  reinst_uninstall:
    HideWindow
    ClearErrors

    ReadRegStr $4 SHCTX "${MANUPRODUCTKEY}" ""
    ReadRegStr $R1 SHCTX "${UNINSTKEY}" "UninstallString"
    ${IfThen} $UpdateMode = 1 ${|} StrCpy $R1 "$R1 /UPDATE" ${|}
    ${IfThen} $PassiveMode = 1 ${|} StrCpy $R1 "$R1 /P" ${|}
    StrCpy $R1 "$R1 _?=$4"
    ExecWait '$R1' $0

    BringToFront

    ${IfThen} ${Errors} ${|} StrCpy $0 2 ${|}

    ${If} $0 <> 0
    ${OrIf} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
      ${If} $0 = 1
        Abort
      ${EndIf}

      MessageBox MB_ICONEXCLAMATION "$(unableToUninstall)"
      Abort
    ${EndIf}
  reinst_done:
FunctionEnd

Function PageDirectory
  ${If} $PassiveMode = 1
    Abort
  ${EndIf}
  !insertmacro LimaPageBegin 2
  !insertmacro LimaHeading "Папка установки" "Выберите, куда установить ${PRODUCTNAME}" $SubH
  !insertmacro LimaMeasureText "Обзор..."
  StrCpy $R8 $ContentW
  IntOp $R8 $R8 - $PillW
  IntOp $R8 $R8 - $BtnGap
  !insertmacro LimaPathField $ContentX $BodyTop $R8 "$INSTDIR" $DirField 4 0
  IntOp $R9 $ContentX + $R8
  IntOp $R9 $R9 + $BtnGap
  !insertmacro LimaDialogPill 5 $R9 $BodyTop $FieldH "Обзор..." 0 0 PageDirectoryBrowse
  IntOp $R9 $BodyTop + $FieldH
  IntOp $R9 $R9 + $LabelGap
  !insertmacro LimaLabel $ContentX $R9 $ContentW $SubH "Требуется места: ${LIMA_SIZE_MB} МБ" MUTED $FontSub $SubLabel
  IntOp $R9 $R9 + $SubH
  IntOp $R9 $R9 + $RowGap
  !insertmacro LimaDialogToggle 6 1 check $ContentX $R9 $ContentW "Создать ярлык на рабочем столе"
  ${NSD_Check} $TgN1
  !insertmacro LimaToggleDraw 1
  !insertmacro LimaFooter "Назад" "Отмена" "Установить" 1
  !insertmacro LimaPageShow
  !insertmacro LimaPageEnd
FunctionEnd

Function PageDirectoryBrowse
  Pop $0
  ${NSD_GetText} $DirField $1
  nsDialogs::SelectFolderDialog "Выбор папки установки" "$1"
  Pop $0
  ${If} $0 != "error"
    ${GetFileName} $0 $1
    ${If} $1 != "${PRODUCTNAME}"
      StrCpy $0 "$0\${PRODUCTNAME}"
    ${EndIf}
    ${NSD_SetText} $DirField $0
  ${EndIf}
FunctionEnd

Function PageDirectoryLeave
  ${NSD_GetText} $DirField $0
  ${If} $0 == ""
    Abort
  ${EndIf}
  ${GetFileName} $0 $1
  ${If} $1 != "${PRODUCTNAME}"
    StrCpy $0 "$0\${PRODUCTNAME}"
  ${EndIf}
  StrCpy $INSTDIR $0
  StrCpy $ShortcutWanted 0
  SendMessage $TgN1 ${LIMA_BM_GETCHECK} 0 0 $0
  ${If} $0 = 1
    StrCpy $ShortcutWanted 1
  ${EndIf}
FunctionEnd

Function StyleInstFiles
  !insertmacro LimaProgressBegin 3 "Установка" "Пожалуйста, подождите" "Распаковка файлов" 1
  SetAutoClose true
FunctionEnd

Function PageFinish
  ${If} $PassiveMode = 1
    Abort
  ${EndIf}
  !insertmacro LimaPageBegin 4
  !insertmacro LimaHeading "Установка завершена" "${PRODUCTNAME} готова к работе" $SubH
  !insertmacro LimaPathField $ContentX $BodyTop $ContentW "$INSTDIR" $DirField 0 1
  IntOp $R9 $BodyTop + $FieldH
  IntOp $R9 $R9 + $RowGap
  !insertmacro LimaDialogToggle 4 1 check $ContentX $R9 $ContentW "Запустить ${PRODUCTNAME}"
  ${NSD_Check} $TgN1
  !insertmacro LimaToggleDraw 1
  !insertmacro LimaFooter "" "" "Готово" 1
  !insertmacro LimaPageShow
  !insertmacro LimaPageEnd
FunctionEnd

Function PageFinishLeave
  ${If} $PassiveMode = 1
  ${OrIf} $UpdateMode = 1
  ${OrIf} ${Silent}
    Return
  ${EndIf}
  ${If} $ShortcutWanted = 1
    Call CreateOrUpdateDesktopShortcut
  ${EndIf}
  SendMessage $TgN1 ${LIMA_BM_GETCHECK} 0 0 $0
  ${If} $0 = 1
    Call RunMainBinary
  ${EndIf}
FunctionEnd

Function RunMainBinary
  nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" ""
FunctionEnd

!undef LIMA_SELF
!define LIMA_SELF "un."
!insertmacro LimaWizardFunctions "Подтверждение" "Удаление" "Завершение" "" 0

Function un.ReadUninstallState
  SetShellVarContext current
  ReadRegStr $UnDataPath SHCTX "${MANUPRODUCTKEY}" "DataPath"
  ReadRegStr $UnConfigDir SHCTX "${MANUPRODUCTKEY}" "ConfigDir"
  ReadRegStr $UnCredentials SHCTX "${MANUPRODUCTKEY}" "Credentials"
  StrLen $1 "$APPDATA"
  StrCpy $2 "$UnConfigDir" $1
  ${If} $2 != "$APPDATA"
    StrCpy $UnConfigDir ""
  ${EndIf}
  StrCpy $UnDataWanted 1
  StrCpy $UnDataFound 0
  !insertmacro LimaSafeRoot "$UnDataPath"
  IntOp $UnDataFound $UnDataFound | $0
  !insertmacro LimaSafeRoot "$UnConfigDir"
  IntOp $UnDataFound $UnDataFound | $0
FunctionEnd

Function un.PageConfirm
  ${If} $PassiveMode = 1
    Abort
  ${EndIf}
  ${If} $UpdateMode = 1
    Abort
  ${EndIf}
  !insertmacro LimaPageBegin 1
  !insertmacro LimaHeading "Удаление ${PRODUCTNAME}" "Приложение будет удалено с этого компьютера" $SubH
  !insertmacro LimaLabel $ContentX $BodyTop $ContentW $SubH "Папка установки" MUTED $FontCap $SubLabel
  IntOp $R9 $BodyTop + $SubH
  IntOp $R9 $R9 + $LabelGap
  !insertmacro LimaPathField $ContentX $R9 $ContentW "$INSTDIR" $DirField 0 1
  IntOp $R9 $R9 + $FieldH
  IntOp $R9 $R9 + $RowGap
  ${If} $UnDataFound = 1
    !insertmacro LimaLabel $ContentX $R9 $ContentW $SubH "Файлы игр, миры и настройки" MUTED $FontCap $SubLabel
    IntOp $R9 $R9 + $SubH
    IntOp $R9 $R9 + $LabelGap
    !insertmacro LimaPathField $ContentX $R9 $ContentW "$UnDataPath" $DoneField 0 1
    IntOp $R9 $R9 + $FieldH
    IntOp $R9 $R9 + $RowGap
    !insertmacro LimaDialogToggle 4 1 check $ContentX $R9 $ContentW "Удалить файлы игр, миры и настройки"
    ${NSD_Check} $TgN1
    !insertmacro LimaToggleDraw 1
    IntOp $R9 $R9 + $LineH
    IntOp $R9 $R9 + $RingWidth
    !insertmacro LimaLabel $ContentX $R9 $ContentW $SubH2 "Вместе с профилями, модами, скинами и сохранёнными аккаунтами. Снимите галочку, чтобы оставить данные для следующей установки." MUTED $FontSub $SubLabel
  ${Else}
    !insertmacro LimaLabel $ContentX $R9 $ContentW $SubH2 "Файлы игр и настройки не найдены — будет удалено только приложение." MUTED $FontSub $SubLabel
  ${EndIf}
  !insertmacro LimaFooter "" "Отмена" "Удалить" 2
  !insertmacro LimaPageShow
  !insertmacro LimaPageEnd
  StrCpy $UnDataWanted 0
  ${If} $UnDataFound = 1
    SendMessage $TgN1 ${LIMA_BM_GETCHECK} 0 0 $0
    StrCpy $UnDataWanted $0
  ${EndIf}
FunctionEnd

Function un.StyleInstFiles
  !insertmacro LimaProgressBegin 2 "Удаление" "$INSTDIR" "Подготовка" 0
  SetAutoClose true
FunctionEnd

Function un.CleanupData
  StrCpy $TreeDirs 0
  StrCpy $TreeFiles 0
  StrCpy $TreeDone 0
  StrCpy $TreeGrand 0
  StrCpy $TreeFailFiles 0
  StrCpy $TreeFailDirs 0
  StrCpy $TreeSample ""
  StrCpy $TreeFolder ""
  StrCpy $UnRootFails 0
  StrCpy $PumpAbort 0
  SetShellVarContext current
  StrLen $1 "$APPDATA"
  StrCpy $2 "$UnConfigDir" $1
  ${If} $2 != "$APPDATA"
    StrCpy $UnConfigDir ""
  ${EndIf}
  !insertmacro LimaCollectRoot 0 "$INSTDIR"
  !insertmacro LimaCollectRoot 1 "$UnDataPath"
  !insertmacro LimaCollectRoot 2 "$UnConfigDir"
  !insertmacro LimaCollectRoot 3 "$APPDATA\${BUNDLEID}"
  !insertmacro LimaCollectRoot 4 "$LOCALAPPDATA\${BUNDLEID}"
  ${If} $UpdateMode = 1
    StrCpy $RootPath1 ""
    StrCpy $RootPath2 ""
    StrCpy $RootPath3 ""
    StrCpy $RootPath4 ""
  ${ElseIf} $UnDataWanted = 0
    StrCpy $RootPath1 ""
    StrCpy $RootPath2 ""
  ${EndIf}
  !insertmacro LimaProgressSet 10
  !insertmacro LimaCountRoot 0
  !insertmacro LimaCountRoot 1
  !insertmacro LimaCountRoot 2
  !insertmacro LimaCountRoot 3
  !insertmacro LimaCountRoot 4
  IntOp $TreeGrand $TreeFiles + $TreeDirs
  !insertmacro LimaDeleteRoot 0
  !insertmacro LimaDeleteRoot 1
  !insertmacro LimaDeleteRoot 2
  !insertmacro LimaDeleteRoot 3
  !insertmacro LimaDeleteRoot 4
  ${If} $UpdateMode <> 1
    !insertmacro LimaProgressSet 90
    ${If} $UnDataWanted = 1
      !insertmacro LimaSetText $OvPhase "Удаление сохранённых аккаунтов"
      !insertmacro LimaPumpMessages
      !insertmacro LimaDeleteCredentials
    ${EndIf}
    !insertmacro LimaProgressSet 94
    !insertmacro LimaSetText $OvPhase "Очистка реестра"
    DeleteRegKey SHCTX "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty SHCTX "${MANUKEY}"
  ${EndIf}
  !insertmacro LimaProgressSet 98
  !insertmacro LimaSetText $OvPhase "Готово"
  IntOp $UnLeftovers $TreeFailFiles + $TreeFailDirs
FunctionEnd

Function un.CleanupRetry
  StrCpy $TreeFailFiles 0
  StrCpy $TreeFailDirs 0
  StrCpy $TreeSample ""
  StrCpy $TreeFolder ""
  StrCpy $TreeDone 0
  StrCpy $TreeDirs 0
  StrCpy $TreeFiles 0
  StrCpy $PumpAbort 0
  StrCpy $R7 $UnRootFails
  StrCpy $UnRootFails 0
  !insertmacro LimaRetryCount 0
  !insertmacro LimaRetryCount 1
  !insertmacro LimaRetryCount 2
  !insertmacro LimaRetryCount 3
  !insertmacro LimaRetryCount 4
  IntOp $TreeGrand $TreeFiles + $TreeDirs
  !insertmacro LimaRetryDelete 0
  !insertmacro LimaRetryDelete 1
  !insertmacro LimaRetryDelete 2
  !insertmacro LimaRetryDelete 3
  !insertmacro LimaRetryDelete 4
  IntOp $UnLeftovers $TreeFailFiles + $TreeFailDirs
FunctionEnd

Function un.PageDone
  ${If} $PassiveMode = 1
    Abort
  ${EndIf}
  !insertmacro LimaPageBegin 3
  ${If} $UpdateMode = 1
    Abort
  ${EndIf}
  !insertmacro LimaLabel $ContentX $PadT $ContentW $H1H "" TEXT $FontH1 $DoneTitle
  !insertmacro LimaLabel $ContentX $SubY $ContentW $SubH2 "" MUTED $FontSub $DoneSub
  !insertmacro LimaLabel $ContentX $BodyTop $ContentW $LineH "" BODY $FontText $DoneBody
  IntOp $R9 $BodyTop + $LineH
  IntOp $R9 $R9 + $LabelGap
  !insertmacro LimaPathField $ContentX $R9 $ContentW "" $DoneField 4 1
  IntOp $R9 $R9 + $FieldH
  IntOp $R9 $R9 + $RowGap
  !insertmacro LimaLabel $ContentX $R9 $ContentW $SubH2 "" MUTED $FontSub $DoneHint
  !insertmacro LimaFooterLine
  !insertmacro LimaPillRowBegin
  !insertmacro LimaPillRowAdd 1 "Повторить" 1 0 un.RetryClick
  StrCpy $DoneRetry $FcH1
  !insertmacro LimaPillRowAdd 2 "Открыть папку" 0 0 un.OpenFolderClick
  StrCpy $DoneFolder $FcH2
  !insertmacro LimaPillRowAdd 3 "Закрыть" 0 1 un.NavClick
  StrCpy $DoneClose $FcH3
  Call un.RefreshDone
  !insertmacro LimaPageShow
  !insertmacro LimaPageEnd
FunctionEnd

Function un.RefreshDone
  ${If} $UnLeftovers > 0
    !insertmacro LimaSetText $DoneTitle "Удаление завершено частично"
    !insertmacro LimaSetText $DoneSub "Не удалось удалить $UnLeftovers элементов — скорее всего, их используют другие программы"
    !insertmacro LimaSetText $DoneBody "Не удалено (пример):"
    ${NSD_SetText} $DoneField "$TreeSample"
    ShowWindow $DoneField 5
    !insertmacro LimaSetText $DoneHint "Закройте программы, которые используют эти файлы, и нажмите «Повторить»."
    Return
  ${EndIf}
  !insertmacro LimaDestroyControl $FcH1
  !insertmacro LimaDestroyControl $FcH2
  StrCpy $FcA1 0
  StrCpy $FcA2 0
  StrCpy $DoneRetry 0
  StrCpy $DoneFolder 0
  ShowWindow $DoneField 0
  !insertmacro LimaSetText $DoneHint ""
  !insertmacro LimaSetText $DoneTitle "Удаление завершено"
  ${If} $UnDataFound = 1
  ${AndIf} $UnDataWanted = 0
    !insertmacro LimaSetText $DoneSub "${PRODUCTNAME} удалена с этого компьютера"
    !insertmacro LimaSetText $DoneBody "Файлы игр и настройки сохранены:"
    ${NSD_SetText} $DoneField "$UnDataPath"
    ShowWindow $DoneField 5
  ${Else}
    !insertmacro LimaSetText $DoneSub "${PRODUCTNAME} и файлы игр удалены с этого компьютера"
    !insertmacro LimaSetText $DoneBody "Спасибо, что пользовались ${PRODUCTNAME}."
    ShowWindow $DoneField 0
  ${EndIf}
FunctionEnd

Function un.RetryClick
  Pop $0
  ${NSD_KillTimer} un.FocusPoll
  StrCpy $OvReuse 1
  !insertmacro LimaProgressBegin 2 "Удаление" "$TreeFolder" "Повторное удаление" 0
  Call un.CleanupRetry
  !insertmacro LimaProgressEnd
  !insertmacro LimaShowPageContent
  !insertmacro LimaSidebarActivate 3
  !insertmacro LimaRestoreDoneFocus
  Call un.RefreshDone
  System::Call 'user32::SetWindowPos(p $DIALOG, p 0, i 0, i 0, i $WinW, i $WinH, i ${LIMA_SWP_SHOW_FRAME})'
  System::Call 'user32::RedrawWindow(p $DIALOG, p 0, p 0, i ${LIMA_REPAINT})'
  ${NSD_CreateTimer} un.FocusPoll 50
FunctionEnd

Function un.OpenFolderClick
  Pop $0
  ${If} $TreeFolder != ""
    ExecShell "open" "$TreeFolder"
  ${EndIf}
FunctionEnd

!undef LIMA_SELF

!endif
