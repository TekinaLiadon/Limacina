!ifndef LIMA_CONTROLS_NSH
!define LIMA_CONTROLS_NSH

!define LIMA_EXTRA_CENTER "0x04000200"
!define LIMA_DIALOG_CLIP "0x06000000"
!define LIMA_WS_GROUP "0x00020000"
!define LIMA_BM_CLICK 0x00F5
!define LIMA_BM_GETCHECK 0x00F0
!define LIMA_EM_SETREADONLY 0x00CF
!define LIMA_EM_SETMARGINS 0x00D3
!define LIMA_PBM_SETPOS 0x0402
!define LIMA_PBM_SETRANGE32 0x0406
!define LIMA_PBM_SETBARCOLOR 0x0409
!define LIMA_PBM_SETBKCOLOR 0x2001
!define LIMA_DM_SETDEFID 0x0401
!define LIMA_WM_COMMAND 0x0111
!define LIMA_WM_LBUTTONDOWN 0x0201
!define LIMA_WM_LBUTTONUP 0x0202
!define LIMA_WM_QUIT 0x0012
!define LIMA_KEY_SPACE 0x20
!define LIMA_GWL_ID -12
!define LIMA_GWL_STYLE -16
!define LIMA_GWL_EXSTYLE -20

Var FcDef
Var PumpAbort
Var FcK1
Var FcK2
Var FcK3
Var FcK4
Var FcK5
Var FcK6
Var FcK7
Var FcK8
Var FcOn1
Var FcOn2
Var FcOn3
Var FcOn4
Var FcOn5
Var FcOn6
Var FcOn7
Var FcOn8
Var TgF1
Var TgF2
Var TgF3
Var TgF4

!macro LimaZero _var
  StrCpy ${_var} 0
!macroend

!macro LimaRaiseWindow _hwnd
  System::Call 'user32::SetWindowPos(p ${_hwnd}, p 0, i 0, i 0, i 0, i 0, i ${LIMA_SWP_RAISE})'
!macroend

!macro LimaRaiseDialog
  !insertmacro LimaRaiseWindow $DIALOG
!macroend

!macro LimaPageShow
  ${NSD_CreateTimer} ${LIMA_SELF}PagePaint 10
  nsDialogs::Show
!macroend

!macro LimaZeroControls
  !insertmacro LimaZero $FcH1
  !insertmacro LimaZero $FcH2
  !insertmacro LimaZero $FcH3
  !insertmacro LimaZero $FcH4
  !insertmacro LimaZero $FcH5
  !insertmacro LimaZero $FcH6
  !insertmacro LimaZero $FcH7
  !insertmacro LimaZero $FcH8
  !insertmacro LimaZero $FcA1
  !insertmacro LimaZero $FcA2
  !insertmacro LimaZero $FcA3
  !insertmacro LimaZero $FcA4
  !insertmacro LimaZero $FcA5
  !insertmacro LimaZero $FcA6
  !insertmacro LimaZero $FcA7
  !insertmacro LimaZero $FcA8
  !insertmacro LimaZero $FcK1
  !insertmacro LimaZero $FcK2
  !insertmacro LimaZero $FcK3
  !insertmacro LimaZero $FcK4
  !insertmacro LimaZero $FcK5
  !insertmacro LimaZero $FcK6
  !insertmacro LimaZero $FcK7
  !insertmacro LimaZero $FcK8
  !insertmacro LimaZero $FcOn1
  !insertmacro LimaZero $FcOn2
  !insertmacro LimaZero $FcOn3
  !insertmacro LimaZero $FcOn4
  !insertmacro LimaZero $FcOn5
  !insertmacro LimaZero $FcOn6
  !insertmacro LimaZero $FcOn7
  !insertmacro LimaZero $FcOn8
  !insertmacro LimaZero $TgN1
  !insertmacro LimaZero $TgN2
  !insertmacro LimaZero $TgN3
  !insertmacro LimaZero $TgN4
  !insertmacro LimaZero $TgF1
  !insertmacro LimaZero $TgF2
  !insertmacro LimaZero $TgF3
  !insertmacro LimaZero $TgF4
  !insertmacro LimaZero $Pill2
  !insertmacro LimaZero $FcSpace
  !insertmacro LimaZero $FcDef
  !insertmacro LimaZero $OvTitle
  !insertmacro LimaZero $OvSub
  !insertmacro LimaZero $OvPhase
  !insertmacro LimaZero $OvItem
  !insertmacro LimaZero $OvBar
!macroend

!macro LimaInitControls
  !insertmacro LimaZeroControls
  StrCpy $TgK1 ""
  StrCpy $TgK2 ""
  StrCpy $TgK3 ""
  StrCpy $TgK4 ""
!macroend

!macro LimaDestroyControl _var
  ${If} ${_var} <> 0
    System::Call 'user32::DestroyWindow(p ${_var})'
  ${EndIf}
  StrCpy ${_var} 0
!macroend

!macro LimaResetFocusSlot _slot
  StrCpy $FcH${_slot} 0
  StrCpy $FcA${_slot} 0
  StrCpy $FcK${_slot} 0
  StrCpy $FcOn${_slot} 0
  StrCpy $FcP${_slot} 0
  StrCpy $FcQ${_slot} 0
!macroend

!macro LimaResetControls
  !insertmacro LimaResetFocusSlot 1
  !insertmacro LimaResetFocusSlot 2
  !insertmacro LimaResetFocusSlot 3
  !insertmacro LimaResetFocusSlot 4
  !insertmacro LimaResetFocusSlot 5
  !insertmacro LimaResetFocusSlot 6
  !insertmacro LimaResetFocusSlot 7
  !insertmacro LimaResetFocusSlot 8
  !insertmacro LimaZero $TgN1
  !insertmacro LimaZero $TgN2
  !insertmacro LimaZero $TgN3
  !insertmacro LimaZero $TgN4
  !insertmacro LimaZero $TgD1
  !insertmacro LimaZero $TgD2
  !insertmacro LimaZero $TgD3
  !insertmacro LimaZero $TgD4
  !insertmacro LimaZero $TgL1
  !insertmacro LimaZero $TgL2
  !insertmacro LimaZero $TgL3
  !insertmacro LimaZero $TgL4
  !insertmacro LimaZero $TgOff1
  !insertmacro LimaZero $TgOff2
  !insertmacro LimaZero $TgOff3
  !insertmacro LimaZero $TgOff4
  !insertmacro LimaZero $TgOffH1
  !insertmacro LimaZero $TgOffH2
  !insertmacro LimaZero $TgOffH3
  !insertmacro LimaZero $TgOffH4
  !insertmacro LimaZero $TgOn1
  !insertmacro LimaZero $TgOn2
  !insertmacro LimaZero $TgOn3
  !insertmacro LimaZero $TgOn4
  !insertmacro LimaZero $TgOnH1
  !insertmacro LimaZero $TgOnH2
  !insertmacro LimaZero $TgOnH3
  !insertmacro LimaZero $TgOnH4
  !insertmacro LimaZero $OvReuse
  !insertmacro LimaZero $OvKeepDialog
  !insertmacro LimaZero $FcSpace
  !insertmacro LimaZero $FcDef
!macroend

!macro LimaPageBegin _active
  Call ${LIMA_SELF}ShellApply
  !insertmacro LimaProgressEnd
  !insertmacro LimaResetControls
  !insertmacro LimaHideNavButtons
  nsDialogs::Create 1018
  Pop $DIALOG
  !insertmacro LimaHideOtherDialogs 0
  !insertmacro LimaClipStyle $DIALOG ${LIMA_DIALOG_CLIP}
  System::Call 'user32::SetWindowPos(p $DIALOG, p 0, i 0, i 0, i $WinW, i $WinH, i ${LIMA_SWP_SHOW_FRAME})'
  !insertmacro LimaRaiseDialog
  SetCtlColors $DIALOG "" ${LIMA_COLOR_WINDOW}
  StrCpy $FrameHost $DIALOG
  Call ${LIMA_SELF}CreateFrame
  !insertmacro LimaSidebarActivate "${_active}"
  System::Call 'user32::RedrawWindow(p $HWNDPARENT, p 0, p 0, i ${LIMA_REPAINT})'
  ${NSD_CreateTimer} ${LIMA_SELF}FocusPoll 50
!macroend

!macro LimaPageEnd
  ${NSD_KillTimer} ${LIMA_SELF}FocusPoll
  ${NSD_KillTimer} ${LIMA_SELF}PagePaint
  !insertmacro LimaResetControls
!macroend

!macro LimaPagePaintCore
  ${NSD_KillTimer} ${LIMA_SELF}PagePaint
  !insertmacro LimaRaiseDialog
  System::Call 'user32::RedrawWindow(p $DIALOG, p 0, p 0, i ${LIMA_REPAINT})'
!macroend

!macro LimaLabel _x _y _w _h _text _color _font _out
  ${NSD_CreateLabel} ${_x} ${_y} ${_w} ${_h} "${_text}"
  Pop ${_out}
  !insertmacro LimaClipStyle ${_out} ${LIMA_WS_CLIPSIBLINGS}
  SetCtlColors ${_out} ${LIMA_COLOR_${_color}} transparent
  SendMessage ${_out} ${LIMA_WM_SETFONT} ${_font} 1
!macroend

!macro LimaHeading _title _sub _subh
  !insertmacro LimaLabel $ContentX $PadT $ContentW $H1H "${_title}" TEXT $FontH1 $H1Label
  !insertmacro LimaLabel $ContentX $SubY $ContentW ${_subh} "${_sub}" MUTED $FontSub $SubLabel
!macroend

!macro LimaMeasureText _text
  System::Call 'user32::GetDC(p $HWNDPARENT) p.R1'
  System::Call 'gdi32::SelectObject(p $R1, p $FontBtn) p.R2'
  System::Call 'kernel32::lstrlenW(w "${_text}") i.R3'
  System::Call '*(i 0, i 0) p.R4'
  System::Call 'gdi32::GetTextExtentPoint32W(p $R1, w "${_text}", i $R3, p $R4)'
  System::Call '*$R4(i .R3)'
  System::Free $R4
  System::Call 'gdi32::SelectObject(p $R1, p $R2)'
  System::Call 'user32::ReleaseDC(p $HWNDPARENT, p $R1)'
  StrCpy $PillW $R3
  IntOp $PillW $PillW + $BtnPadX
  IntOp $PillW $PillW + $BtnPadX
  ${If} $PillW < $BtnMinW
    StrCpy $PillW $BtnMinW
  ${EndIf}
!macroend

!macro LimaPillBitmap _w _h _kind _hover _text _out
  !if "${_kind}" == "1"
    !if "${_hover}" == "1"
      !insertmacro LimaRoundBitmap ${_w} ${_h} ${_h} ${LIMA_COLOR_ACCENT_HOVER} ${LIMA_COLOR_WINDOW} "${_text}" ${LIMA_COLOR_ON_ACCENT} $FontBtnC ${_out}
    !else
      !insertmacro LimaRoundBitmap ${_w} ${_h} ${_h} ${LIMA_COLOR_ACCENT} ${LIMA_COLOR_WINDOW} "${_text}" ${LIMA_COLOR_ON_ACCENT} $FontBtnC ${_out}
    !endif
  !else if "${_kind}" == "2"
    !if "${_hover}" == "1"
      !insertmacro LimaRoundBitmap ${_w} ${_h} ${_h} ${LIMA_COLOR_ERROR} ${LIMA_COLOR_WINDOW} "${_text}" ${LIMA_COLOR_WINDOW} $FontBtnC ${_out}
    !else
      !insertmacro LimaRoundBitmap ${_w} ${_h} ${_h} ${LIMA_COLOR_ERROR} ${LIMA_COLOR_WINDOW} "${_text}" ${LIMA_COLOR_ON_ACCENT} $FontBtnC ${_out}
    !endif
  !else
    !if "${_hover}" == "1"
      !insertmacro LimaRoundBitmap ${_w} ${_h} ${_h} ${LIMA_COLOR_CONTROL_HOVER} ${LIMA_COLOR_WINDOW} "${_text}" ${LIMA_COLOR_TEXT} $FontBtn ${_out}
    !else
      !insertmacro LimaRoundBitmap ${_w} ${_h} ${_h} ${LIMA_COLOR_CONTROL} ${LIMA_COLOR_WINDOW} "${_text}" ${LIMA_COLOR_BODY} $FontBtn ${_out}
    !endif
  !endif
!macroend

!macro LimaTrackFocus _slot _kind
  StrCpy $FcK${_slot} ${_kind}
  StrCpy $FcOn${_slot} 0
!macroend

!macro LimaDialogPill _slot _x _y _h _text _kind _id _click
  StrCpy $PillX ${_x}
  StrCpy $PillY ${_y}
  !insertmacro LimaMeasureText "${_text}"
  !insertmacro LimaPillBitmap $PillW ${_h} "${_kind}" 0 "${_text}" $FcP${_slot}
  !insertmacro LimaPillBitmap $PillW ${_h} "${_kind}" 1 "${_text}" $FcQ${_slot}
  ${NSD_CreateBitmap} $PillX $PillY $PillW ${_h} ""
  Pop $FcH${_slot}
  ${NSD_AddStyle} $FcH${_slot} 0x00010000
  SendMessage $FcH${_slot} ${STM_SETIMAGE} ${IMAGE_BITMAP} $FcP${_slot}
  !if "${_id}" == "0"
    StrCpy $FcA${_slot} -1
  !else
    StrCpy $FcA${_slot} ${_id}
    System::Call 'user32::SetWindowLongW(p $FcH${_slot}, i ${LIMA_GWL_ID}, i ${_id})'
  !endif
  ${NSD_OnClick} $FcH${_slot} ${_click}
  !insertmacro LimaTrackFocus "${_slot}" "${_kind}"
!macroend

!macro LimaOuterPill _id _text _kind
  !insertmacro LimaMeasureText "${_text}"
  !insertmacro LimaPillBitmap $PillW $BtnH "${_kind}" 0 "${_text}" $R8
  StrCpy $0 $WinW
  IntOp $0 $0 - $PadR
  IntOp $0 $0 - $PillW
  ${If} $DIALOG <> 0
    ${NSD_CreateBitmap} $0 $FooterBtnY $PillW $BtnH ""
    Pop $Pill${_id}
    System::Call 'user32::SetWindowLongW(p $Pill${_id}, i ${LIMA_GWL_ID}, i ${_id})'
    SendMessage $Pill${_id} ${STM_SETIMAGE} ${IMAGE_BITMAP} $R8
    ${NSD_OnClick} $Pill${_id} ${LIMA_SELF}NavClick
  ${Else}
    !insertmacro LimaCreateStatic ${LIMA_STYLE_PILL} $0 $FooterBtnY $PillW $BtnH $Pill${_id}
    System::Call 'user32::SetWindowLongW(p $Pill${_id}, i ${LIMA_GWL_ID}, i ${_id})'
    SendMessage $Pill${_id} ${STM_SETIMAGE} ${IMAGE_BITMAP} $R8
  ${EndIf}
!macroend

!macro LimaFooterLine
  ${NSD_CreateLabel} $SideW $FooterTop $DialogW 1 ""
  Pop $LineLabel
  !insertmacro LimaClipStyle $LineLabel ${LIMA_WS_CLIPSIBLINGS}
  SetCtlColors $LineLabel "" ${LIMA_COLOR_SIDEBAR_LINE}
!macroend

!macro LimaPillRowBegin
  StrCpy $FootX $WinW
  IntOp $FootX $FootX - $PadR
!macroend

!macro LimaPillRowAdd _slot _text _kind _id _click
  !insertmacro LimaMeasureText "${_text}"
  IntOp $FootX $FootX - $PillW
  !insertmacro LimaDialogPill ${_slot} $FootX $FooterBtnY $BtnH "${_text}" "${_kind}" "${_id}" ${_click}
  IntOp $FootX $FootX - $BtnGap
!macroend

!macro LimaFooter _back _cancel _primary _kind
  !insertmacro LimaFooterLine
  !insertmacro LimaPillRowBegin
  !insertmacro LimaPillRowAdd 1 "${_primary}" "${_kind}" 1 ${LIMA_SELF}NavClick
  !if "${_cancel}" != ""
    !insertmacro LimaPillRowAdd 2 "${_cancel}" 0 2 ${LIMA_SELF}NavClick
  !endif
  !if "${_back}" != ""
    !insertmacro LimaPillRowAdd 3 "${_back}" 0 3 ${LIMA_SELF}NavClick
  !endif
!macroend

!macro LimaPostCommand _id
  System::Call 'user32::PostMessageW(p $HWNDPARENT, i ${LIMA_WM_COMMAND}, i ${_id}, p 0)'
!macroend

!macro LimaNavClickCore
  Pop $0
  System::Call 'user32::GetDlgCtrlID(p $0) i.r1'
  !insertmacro LimaPostCommand $1
!macroend

!macro LimaClickPill _slot
  ${If} $FcA${_slot} > 0
    !insertmacro LimaPostCommand $FcA${_slot}
  ${ElseIf} $FcA${_slot} = -1
    IntOp $5 $BtnH / 2
    IntOp $5 $5 << 16
    IntOp $5 $5 | $FieldPadX
    SendMessage $FcH${_slot} ${LIMA_WM_LBUTTONDOWN} 1 $5
    SendMessage $FcH${_slot} ${LIMA_WM_LBUTTONUP} 0 $5
  ${EndIf}
!macroend

!macro LimaFocusColors _slot _focused
  ${If} $FcP${_slot} <> 0
    !if "${_focused}" == "1"
      SendMessage $FcH${_slot} ${STM_SETIMAGE} ${IMAGE_BITMAP} $FcQ${_slot}
    !else
      SendMessage $FcH${_slot} ${STM_SETIMAGE} ${IMAGE_BITMAP} $FcP${_slot}
    !endif
  ${ElseIf} $FcK${_slot} = 4
    !if "${_focused}" == "1"
      SetCtlColors $FcH${_slot} ${LIMA_COLOR_TEXT} ${LIMA_COLOR_CONTROL_HOVER}
    !else
      SetCtlColors $FcH${_slot} ${LIMA_COLOR_TEXT} ${LIMA_COLOR_CONTROL}
    !endif
    System::Call 'user32::RedrawWindow(p $FcH${_slot}, p 0, p 0, i ${LIMA_REPAINT})'
  ${EndIf}
!macroend

!macro LimaFocusSlot _slot
  ${If} $FcH${_slot} <> 0
    ${If} $9 = $FcH${_slot}
      ${If} $FcA${_slot} > 0
        StrCpy $8 $FcA${_slot}
      ${EndIf}
      ${If} $FcOn${_slot} = 0
        StrCpy $FcOn${_slot} 1
        !insertmacro LimaFocusColors "${_slot}" 1
      ${EndIf}
    ${ElseIf} $FcOn${_slot} = 1
      StrCpy $FcOn${_slot} 0
      !insertmacro LimaFocusColors "${_slot}" 0
    ${EndIf}
  ${EndIf}
!macroend

!macro LimaFocusPress _slot
  ${If} $9 = $FcH${_slot}
    !insertmacro LimaClickPill "${_slot}"
  ${EndIf}
!macroend

!macro LimaFocusPollCore
  System::Call 'user32::GetFocus() p.r9'
  StrCpy $8 1
  !insertmacro LimaFocusSlot 1
  !insertmacro LimaFocusSlot 2
  !insertmacro LimaFocusSlot 3
  !insertmacro LimaFocusSlot 4
  !insertmacro LimaFocusSlot 5
  !insertmacro LimaFocusSlot 6
  !insertmacro LimaFocusSlot 7
  !insertmacro LimaFocusSlot 8
  !insertmacro LimaTogglesFocus
  ${If} $8 <> $FcDef
    StrCpy $FcDef $8
    SendMessage $HWNDPARENT ${LIMA_DM_SETDEFID} $8 0
  ${EndIf}
  System::Call 'user32::GetAsyncKeyState(i ${LIMA_KEY_SPACE}) i.r7'
  IntOp $7 $7 & 1
  ${If} $7 = $FcSpace
    Return
  ${EndIf}
  StrCpy $FcSpace $7
  ${If} $7 = 0
    Return
  ${EndIf}
  !insertmacro LimaFocusPress 1
  !insertmacro LimaFocusPress 2
  !insertmacro LimaFocusPress 3
  !insertmacro LimaFocusPress 4
  !insertmacro LimaFocusPress 5
  !insertmacro LimaFocusPress 6
  !insertmacro LimaFocusPress 7
  !insertmacro LimaFocusPress 8
!macroend

!macro LimaToggleDraw _i
  ${If} $TgN${_i} <> 0
    SendMessage $TgN${_i} ${LIMA_BM_GETCHECK} 0 0 $0
    ${If} $0 = 1
      StrCpy $1 $TgOn${_i}
      ${If} $TgF${_i} = 1
        StrCpy $1 $TgOnH${_i}
      ${EndIf}
    ${Else}
      StrCpy $1 $TgOff${_i}
      ${If} $TgF${_i} = 1
        StrCpy $1 $TgOffH${_i}
      ${EndIf}
    ${EndIf}
    ${If} $TgD${_i} <> 0
      SendMessage $TgD${_i} ${STM_SETIMAGE} ${IMAGE_BITMAP} $1
    ${EndIf}
  ${EndIf}
!macroend

!macro LimaToggleFocusOne _i
  ${If} $TgN${_i} <> 0
    StrCpy $0 0
    ${If} $9 = $TgN${_i}
      StrCpy $0 1
    ${EndIf}
    ${If} $0 <> $TgF${_i}
      StrCpy $TgF${_i} $0
      !insertmacro LimaToggleDraw "${_i}"
    ${EndIf}
  ${EndIf}
!macroend

!macro LimaTogglesFocus
  !insertmacro LimaToggleFocusOne 1
  !insertmacro LimaToggleFocusOne 2
  !insertmacro LimaToggleFocusOne 3
  !insertmacro LimaToggleFocusOne 4
!macroend

!macro LimaToggleChangedCore
  Pop $0
  !insertmacro LimaToggleDraw 1
  !insertmacro LimaToggleDraw 2
  !insertmacro LimaToggleDraw 3
  !insertmacro LimaToggleDraw 4
!macroend

!macro LimaTogglePeerHit _i
  ${If} $0 = $TgD${_i}
  ${OrIf} $0 = $TgL${_i}
    SendMessage $TgN${_i} ${LIMA_BM_CLICK} 0 0
  ${EndIf}
!macroend

!macro LimaTogglePeerCore
  Pop $0
  !insertmacro LimaTogglePeerHit 1
  !insertmacro LimaTogglePeerHit 2
  !insertmacro LimaTogglePeerHit 3
  !insertmacro LimaTogglePeerHit 4
!macroend

!macro LimaDialogToggle _slot _i _kind _x _y _w _text
  StrCpy $TgX ${_x}
  StrCpy $TgY ${_y}
  StrCpy $TgW ${_w}
  StrCpy $TgText "${_text}"
  IntOp $2 $RingWidth + $RingWidth
  IntOp $3 $TgX + $2
  IntOp $2 $TgY + $2
  IntOp $4 $CheckSize - $RingWidth
  IntOp $4 $4 - $RingWidth
  IntOp $4 $4 - $RingWidth
  IntOp $4 $4 - $RingWidth
  !if "${_kind}" == "radio"
    ${NSD_CreateRadioButton} $3 $2 $4 $4 ""
  !else
    ${NSD_CreateCheckbox} $3 $2 $4 $4 ""
  !endif
  Pop $TgN${_i}
  !insertmacro LimaClipStyle $TgN${_i} ${LIMA_WS_CLIPSIBLINGS}
  StrCpy $TgK${_i} "${_kind}"
  StrCpy $TgF${_i} 0
  StrCpy $FcH${_slot} $TgN${_i}
  StrCpy $FcA${_slot} 0
  StrCpy $FcK${_slot} 3
  System::Call 'uxtheme::SetWindowTheme(p $TgN${_i}, w "", w "")'
  !if "${_i}" == "1"
    ${NSD_AddStyle} $TgN${_i} ${LIMA_WS_GROUP}
  !endif
  ${NSD_OnClick} $TgN${_i} ${LIMA_SELF}ToggleChanged
  !if "${_kind}" == "radio"
    StrCpy $TgR $CheckSize
    StrCpy $TgG "$DotGlyph"
    StrCpy $TgGF $FontDotC
  !else
    IntOp $TgR ${LIMA_RADIUS_BADGE} * 2
    StrCpy $TgG "$CheckGlyph"
    StrCpy $TgGF $FontGlyphC
  !endif
  !insertmacro LimaRoundBitmap $CheckSize $CheckSize $TgR ${LIMA_COLOR_CONTROL} ${LIMA_COLOR_WINDOW} "" 0 0 $TgOff${_i}
  !insertmacro LimaRoundBitmap $CheckSize $CheckSize $TgR ${LIMA_COLOR_CONTROL_HOVER} ${LIMA_COLOR_WINDOW} "" 0 0 $TgOffH${_i}
  !insertmacro LimaRoundBitmap $CheckSize $CheckSize $TgR ${LIMA_COLOR_ACCENT} ${LIMA_COLOR_WINDOW} "$TgG" ${LIMA_COLOR_ON_ACCENT} $TgGF $TgOn${_i}
  !insertmacro LimaRoundBitmap $CheckSize $CheckSize $TgR ${LIMA_COLOR_ACCENT_HOVER} ${LIMA_COLOR_WINDOW} "$TgG" ${LIMA_COLOR_ON_ACCENT} $TgGF $TgOnH${_i}
  ${NSD_CreateBitmap} $TgX $TgY $CheckSize $CheckSize ""
  Pop $TgD${_i}
  SendMessage $TgD${_i} ${STM_SETIMAGE} ${IMAGE_BITMAP} $TgOff${_i}
  ${NSD_OnClick} $TgD${_i} ${LIMA_SELF}TogglePeer
  !insertmacro LimaRaiseWindow $TgD${_i}
  IntOp $0 $TgX + $CheckSize
  IntOp $0 $0 + $CheckGap
  IntOp $1 $TgW - $CheckGap
  IntOp $1 $1 - $CheckSize
  IntOp $2 $CheckSize - $LineH
  IntOp $2 $2 / 2
  IntOp $2 $2 + $TgY
  ${NSD_CreateLabel} $0 $2 $1 $LineH "$TgText"
  Pop $TgL${_i}
  !insertmacro LimaClipStyle $TgL${_i} ${LIMA_EXTRA_CENTER}
  SetCtlColors $TgL${_i} ${LIMA_COLOR_BODY} transparent
  SendMessage $TgL${_i} ${LIMA_WM_SETFONT} $FontText 1
  ${NSD_OnClick} $TgL${_i} ${LIMA_SELF}TogglePeer
  !insertmacro LimaToggleDraw "${_i}"
!macroend

!macro LimaToggleDisabled _i
  EnableWindow $TgN${_i} 0
  SetCtlColors $TgL${_i} ${LIMA_COLOR_MUTED} transparent
!macroend

!macro LimaPathField _x _y _w _text _out _slot _readonly
  ${NSD_CreateText} ${_x} ${_y} ${_w} $FieldH "${_text}"
  Pop ${_out}
  System::Call 'user32::GetWindowLongW(p ${_out}, i ${LIMA_GWL_STYLE}) i.r5'
  IntOp $5 $5 & 0xFF7FFFFF
  System::Call 'user32::SetWindowLongW(p ${_out}, i ${LIMA_GWL_STYLE}, i r5)'
  System::Call 'user32::GetWindowLongW(p ${_out}, i ${LIMA_GWL_EXSTYLE}) i.r5'
  IntOp $5 $5 & 0xFFFFFDFF
  System::Call 'user32::SetWindowLongW(p ${_out}, i ${LIMA_GWL_EXSTYLE}, i r5)'
  IntOp $5 $FieldPadX << 16
  IntOp $5 $5 | $FieldPadX
  SendMessage ${_out} ${LIMA_EM_SETMARGINS} 3 $5
  !if "${_readonly}" == "1"
    SendMessage ${_out} ${LIMA_EM_SETREADONLY} 1 0
  !endif
  System::Call 'user32::SetWindowPos(p ${_out}, p 0, i 0, i 0, i 0, i 0, i ${LIMA_SWP_FRAME})'
  SendMessage ${_out} ${LIMA_WM_SETFONT} $FontText 1
  SetCtlColors ${_out} ${LIMA_COLOR_TEXT} ${LIMA_COLOR_CONTROL}
  !insertmacro LimaRoundCorners ${_out} ${_w} $FieldH ${LIMA_RADIUS_INPUT}
  !if "${_slot}" != "0"
    StrCpy $FcH${_slot} ${_out}
    StrCpy $FcA${_slot} 0
    !insertmacro LimaTrackFocus "${_slot}" 4
  !endif
!macroend

!macro LimaOverlayLabel _extra _y _h _text _color _font _out
  !insertmacro LimaCreateStatic ${LIMA_STYLE_CHILD} $ContentX ${_y} $ContentW ${_h} ${_out}
  !insertmacro LimaSetText ${_out} "${_text}"
  !if "${_extra}" != "0"
    !insertmacro LimaClipStyle ${_out} ${_extra}
  !endif
  SetCtlColors ${_out} ${LIMA_COLOR_${_color}} ${LIMA_COLOR_WINDOW}
  SendMessage ${_out} ${LIMA_WM_SETFONT} ${_font} 1
!macroend

!macro LimaAdoptStatus
  System::Call 'user32::GetWindowLongW(p $OvItem, i ${LIMA_GWL_STYLE}) i.r5'
  IntOp $5 $5 & 0xFF7EFFFF
  IntOp $5 $5 | 0x00008000
  System::Call 'user32::SetWindowLongW(p $OvItem, i ${LIMA_GWL_STYLE}, i r5)'
  System::Call 'user32::GetWindowLongW(p $OvItem, i ${LIMA_GWL_EXSTYLE}) i.r5'
  IntOp $5 $5 & 0xFFFFFDFF
  System::Call 'user32::SetWindowLongW(p $OvItem, i ${LIMA_GWL_EXSTYLE}, i r5)'
  System::Call 'user32::SetParent(p $OvItem, p $FrameHost)'
  SetCtlColors $OvItem ${LIMA_COLOR_MUTED} ${LIMA_COLOR_WINDOW}
  SendMessage $OvItem ${LIMA_WM_SETFONT} $FontSub 1
  System::Call 'user32::SetWindowPos(p $OvItem, p 0, i $ContentX, i $ItemY, i $ContentW, i $LineH, i 0x0070)'
!macroend

!macro LimaAdoptBar
  System::Call 'uxtheme::SetWindowTheme(p $OvBar, w "", w "")'
  System::Call 'user32::SetParent(p $OvBar, p $FrameHost)'
  SendMessage $OvBar ${LIMA_PBM_SETBKCOLOR} 0 ${LIMA_COLOR_TRACK_REF}
  SendMessage $OvBar ${LIMA_PBM_SETBARCOLOR} 0 ${LIMA_COLOR_ACCENT_REF}
  System::Call 'user32::SetWindowPos(p $OvBar, p 0, i $ContentX, i $BodyTop, i $ContentW, i $BarH, i 0x0050)'
  System::Call 'user32::InvalidateRect(p $OvBar, p 0, i 1)'
!macroend

!macro LimaFindInstDialog
  StrCpy $Inner 0
  System::Call 'user32::GetWindow(p $HWNDPARENT, i 5) p.r0'
  ${Do}
    ${If} $0 = 0
      ${Break}
    ${EndIf}
    ${If} $0 <> $DIALOG
      System::Call 'user32::GetClassNameW(p r0, w .r1, i 256)'
      ${If} $1 S== "#32770"
        GetDlgItem $2 $0 1004
        ${If} $2 <> 0
          StrCpy $Inner $0
        ${EndIf}
      ${EndIf}
    ${EndIf}
    System::Call 'user32::GetWindow(p r0, i 2) p.r0'
  ${Loop}
!macroend

!macro LimaAdoptProgress _adoptStatus
  StrCpy $OvBar 0
  StrCpy $OvItem 0
  !insertmacro LimaFindInstDialog
  ${If} $Inner <> 0
    System::Call 'user32::ShowWindow(p $Inner, i 0)'
    GetDlgItem $OvBar $Inner 1004
    !if "${_adoptStatus}" == "1"
      GetDlgItem $OvItem $Inner 1006
    !endif
  ${EndIf}
  ${If} $OvItem <> 0
    !insertmacro LimaAdoptStatus
  ${EndIf}
  ${If} $OvBar <> 0
    !insertmacro LimaAdoptBar
    !if "${_adoptStatus}" == "0"
      System::Call 'user32::GetWindowLongW(p $OvBar, i ${LIMA_GWL_STYLE}) i.r0'
      IntOp $0 $0 & 0xFFFFFFF7
      System::Call 'user32::SetWindowLongW(p $OvBar, i ${LIMA_GWL_STYLE}, i r0)'
      SendMessage $OvBar ${LIMA_PBM_SETRANGE32} 0 100
      SendMessage $OvBar ${LIMA_PBM_SETPOS} 0 0
    !endif
  ${EndIf}
!macroend

!macro LimaDestroyFrame
  !insertmacro LimaDestroyControl $SideBg
  !insertmacro LimaDestroyControl $SideLine
  !insertmacro LimaDestroyControl $StepBg1
  !insertmacro LimaDestroyControl $StepBg2
  !insertmacro LimaDestroyControl $StepBg3
  !insertmacro LimaDestroyControl $StepBg4
  !insertmacro LimaDestroyControl $StepNum1
  !insertmacro LimaDestroyControl $StepNum2
  !insertmacro LimaDestroyControl $StepNum3
  !insertmacro LimaDestroyControl $StepNum4
  !insertmacro LimaDestroyControl $StepLabel1
  !insertmacro LimaDestroyControl $StepLabel2
  !insertmacro LimaDestroyControl $StepLabel3
  !insertmacro LimaDestroyControl $StepLabel4
  !insertmacro LimaDestroyControl $LogoName
  !insertmacro LimaDestroyControl $LogoAuthor
  !insertmacro LimaDestroyControl $LogoBox
!macroend

!macro LimaProgressBegin _active _title _sub _phase _adoptStatus
  Call ${LIMA_SELF}ShellApply
  !insertmacro LimaProgressEnd
  !insertmacro LimaHideNavButtons
  ${If} $OvReuse = 1
    StrCpy $OvReuse 0
    StrCpy $OvKeepDialog 1
    StrCpy $FrameHost $DIALOG
    !insertmacro LimaHidePageContent
    System::Call 'user32::SetWindowPos(p $DIALOG, p 0, i 0, i 0, i $WinW, i $WinH, i ${LIMA_SWP_SHOW_FRAME})'
    System::Call 'user32::RedrawWindow(p $DIALOG, p 0, p 0, i ${LIMA_REPAINT})'
  ${Else}
    StrCpy $OvKeepDialog 0
    StrCpy $DIALOG 0
    StrCpy $FrameHost $HWNDPARENT
    !insertmacro LimaHideOtherDialogs 0
    Call ${LIMA_SELF}CreateFrame
  ${EndIf}
  !insertmacro LimaSidebarActivate "${_active}"
  StrCpy $OvBar 0
  StrCpy $OvItem 0
  !insertmacro LimaFindInstDialog
  ${If} $Inner <> 0
    !if "${_adoptStatus}" == "1"
      GetDlgItem $OvItem $Inner 1006
    !endif
  ${EndIf}
  !insertmacro LimaOverlayLabel 0 $PadT $H1H "${_title}" TEXT $FontH1 $OvTitle
  !insertmacro LimaOverlayLabel ${LIMA_EXTRA_ELLIPSIS} $SubY $SubH "${_sub}" MUTED $FontSub $OvSub
  !insertmacro LimaOverlayLabel 0 $PhaseY $LineH "${_phase}" BODY $FontText $OvPhase
  ${If} $OvItem = 0
    !insertmacro LimaOverlayLabel ${LIMA_EXTRA_ELLIPSIS} $ItemY $LineH "" MUTED $FontSub $OvItem
  ${Else}
    StrCpy $OvItem 0
  ${EndIf}
  !insertmacro LimaOuterPill 2 "Отмена" 0
  System::Call 'user32::RedrawWindow(p $HWNDPARENT, p 0, p 0, i ${LIMA_REPAINT})'
!macroend

!macro LimaProgressEnd
  !insertmacro LimaDestroyControl $OvTitle
  !insertmacro LimaDestroyControl $OvSub
  !insertmacro LimaDestroyControl $OvPhase
  !insertmacro LimaDestroyControl $OvItem
  !insertmacro LimaDestroyControl $OvBar
  !insertmacro LimaDestroyControl $Pill2
  ${If} $OvKeepDialog = 0
    !insertmacro LimaDestroyFrame
  ${Else}
    StrCpy $OvKeepDialog 0
  ${EndIf}
  System::Call 'user32::RedrawWindow(p $HWNDPARENT, p 0, p 0, i ${LIMA_REPAINT})'
!macroend

!macro LimaProgressSet _pct
  ${If} $OvBar <> 0
    SendMessage $OvBar ${LIMA_PBM_SETPOS} ${_pct} 0
  ${EndIf}
!macroend

!macro LimaPumpMessages
  StrCpy $8 1
  ${While} $8 = 1
    System::Call '*(p 0, i 0, i 0, p 0, p 0, i 0, i 0, i 0, i 0) p.r7'
    System::Call 'user32::PeekMessageW(p r7, p 0, i 0, i 0, i 1) i.r8'
    ${If} $8 = 0
      System::Free $7
    ${Else}
      System::Call '*$7(i, i .r9)'
      ${If} $9 = ${LIMA_WM_QUIT}
        System::Call 'user32::PostQuitMessage(i 0)'
        StrCpy $PumpAbort 1
        StrCpy $8 0
      ${Else}
        System::Call 'user32::TranslateMessage(p r7)'
        System::Call 'user32::DispatchMessageW(p r7)'
      ${EndIf}
      System::Free $7
    ${EndIf}
  ${EndWhile}
!macroend

!endif
