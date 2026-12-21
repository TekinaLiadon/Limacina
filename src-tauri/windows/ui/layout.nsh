!ifndef LIMA_LAYOUT_NSH
!define LIMA_LAYOUT_NSH

!include "${__FILEDIR__}\..\theme.nsh"
!include "nsDialogs.nsh"

!define LIMA_LONGPATH "\\?\"
!define LIMA_WM_SETFONT 0x0030
!define LIMA_WS_CLIPCHILDREN 0x02000000
!define LIMA_WS_CLIPSIBLINGS 0x04000000
!define LIMA_STYLE_CHILD "0x54000000"
!define LIMA_STYLE_BITMAP "0x5400000E"
!define LIMA_STYLE_BITMAP_NOTIFY "0x5400010E"
!define LIMA_STYLE_PILL "0x5401010E"
!define LIMA_SWP_SIZE "0x0014"
!define LIMA_SWP_MOVE "0x0015"
!define LIMA_SWP_RAISE "0x0013"
!define LIMA_SWP_HIDE "0x0097"
!define LIMA_SWP_FRAME "0x0037"
!define LIMA_SWP_NOZORDER "0x0004"
!define LIMA_SWP_SHOW "0x0054"
!define LIMA_SWP_SHOW_FRAME "0x0074"
!define LIMA_SHOW_NOACTIVATE 4
!define LIMA_REPAINT "0x0185"
!define LIMA_FILE_ATTRIBUTE_DIRECTORY 0x10
!define LIMA_FILE_ATTRIBUTE_REPARSE_POINT 0x400
!define LIMA_FILE_ATTRIBUTE_NORMAL 0x80
!define LIMA_CHECK_GLYPH 0xE73E
!define LIMA_DOT_GLYPH 0x2022
!define LIMA_EXTRA_END_ELLIPSIS 0x00004000
!define LIMA_EXTRA_ELLIPSIS 0x00008000
!ifndef LIMA_FONT_QUALITY
  !define LIMA_FONT_QUALITY 4
!endif

Var FrameReady
Var FontsOk
Var DPI
Var DIALOG
Var FrameHost
Var FaceBody
Var FaceMed
Var FaceDisp
Var FontH1
Var FontSub
Var FontText
Var FontBtn
Var FontSide
Var FontNum
Var FontCap
Var FontLogo
Var FontGlyph
Var FontDot
Var FontBtnC
Var FontNumC
Var FontGlyphC
Var FontDotC
Var CheckGlyph
Var DotGlyph
Var WinW
Var WinH
Var SideW
Var DialogW
Var PadT
Var PadL
Var PadR
Var FieldPadX
Var H1H
Var SubY
Var SubH
Var SubH2
Var BodyTop
Var LineH
Var LabelGap
Var FieldH
Var RowGap
Var FooterTop
Var FooterBtnY
Var BtnH
Var BtnGap
Var BtnMinW
Var BtnPadX
Var RingWidth
Var BarH
Var PhaseY
Var ItemY
Var StepTop
Var StepRow
Var StepPitch
Var StepBox
Var StepPad
Var StepGap
Var LogoPad
Var LogoIcon
Var LogoBottom
Var LogoGap
Var LogoLift
Var LogoNameH
Var LogoAuthorH
Var CheckSize
Var CheckGap
Var ContentX
Var ContentW
Var Inner
Var SideBg
Var SideLine
Var StepBg1
Var StepBg2
Var StepBg3
Var StepBg4
Var StepNum1
Var StepNum2
Var StepNum3
Var StepNum4
Var StepLabel1
Var StepLabel2
Var StepLabel3
Var StepLabel4
Var LogoBox
Var LogoBmp
Var LogoName
Var LogoAuthor
Var FcH1
Var FcH2
Var FcH3
Var FcH4
Var FcH5
Var FcH6
Var FcH7
Var FcH8
Var FcA1
Var FcA2
Var FcA3
Var FcA4
Var FcA5
Var FcA6
Var FcA7
Var FcA8
Var FcSpace
Var TgN1
Var TgN2
Var TgN3
Var TgN4
Var TgD1
Var TgD2
Var TgD3
Var TgD4
Var TgL1
Var TgL2
Var TgL3
Var TgL4
Var TgK1
Var TgK2
Var TgK3
Var TgK4
Var Pill2
Var PillW
Var H1Label
Var SubLabel
Var LineLabel
Var FootX
Var OvTitle
Var OvSub
Var OvPhase
Var OvItem
Var OvBar
Var OvReuse
Var OvKeepDialog
Var FcP1
Var FcP2
Var FcP3
Var FcP4
Var FcP5
Var FcP6
Var FcP7
Var FcP8
Var FcQ1
Var FcQ2
Var FcQ3
Var FcQ4
Var FcQ5
Var FcQ6
Var FcQ7
Var FcQ8
Var TgOff1
Var TgOff2
Var TgOff3
Var TgOff4
Var TgOffH1
Var TgOffH2
Var TgOffH3
Var TgOffH4
Var TgOn1
Var TgOn2
Var TgOn3
Var TgOn4
Var TgOnH1
Var TgOnH2
Var TgOnH3
Var TgOnH4
Var StepNumI1
Var StepNumI2
Var StepNumI3
Var StepNumI4
Var StepNumA1
Var StepNumA2
Var StepNumA3
Var StepNumA4
Var TgX
Var TgY
Var TgW
Var TgText
Var TgR
Var TgG
Var TgGF
Var PillX
Var PillY
Var RbR4
Var RbW4
Var RbH4
Var RbDCB
Var RbDCS
Var RbBmpB
Var RbBmpS
Var RbRect
Var RbBrush
Var RbT1
Var RbT2
Var RbT3

!macro LimaScale _var _px
  IntOp ${_var} ${_px} * $DPI
  IntOp ${_var} ${_var} / 96
!macroend

!macro LimaScaleLayout
  !insertmacro LimaScale $WinW 640
  !insertmacro LimaScale $WinH 440
  !insertmacro LimaScale $SideW 184
  !insertmacro LimaScale $PadT 32
  !insertmacro LimaScale $PadL 36
  !insertmacro LimaScale $PadR 32
  !insertmacro LimaScale $FieldPadX 12
  !insertmacro LimaScale $H1H 34
  !insertmacro LimaScale $SubY 74
  !insertmacro LimaScale $SubH 16
  !insertmacro LimaScale $SubH2 36
  !insertmacro LimaScale $BodyTop 112
  !insertmacro LimaScale $LineH 22
  !insertmacro LimaScale $LabelGap 6
  !insertmacro LimaScale $FieldH 40
  !insertmacro LimaScale $RowGap 14
  !insertmacro LimaScale $FooterTop 360
  !insertmacro LimaScale $BtnH 44
  !insertmacro LimaScale $BtnGap 10
  !insertmacro LimaScale $BtnMinW 96
  !insertmacro LimaScale $BtnPadX 20
  !insertmacro LimaScale $RingWidth 2
  !insertmacro LimaScale $BarH 10
  !insertmacro LimaScale $StepTop 28
  !insertmacro LimaScale $StepRow 40
  !insertmacro LimaScale $StepPitch 44
  !insertmacro LimaScale $StepBox 22
  !insertmacro LimaScale $StepPad 14
  !insertmacro LimaScale $StepGap 12
  !insertmacro LimaScale $LogoPad 22
  !insertmacro LimaScale $LogoIcon 32
  !insertmacro LimaScale $LogoBottom 24
  !insertmacro LimaScale $LogoGap 12
  !insertmacro LimaScale $LogoLift 5
  !insertmacro LimaScale $LogoNameH 26
  !insertmacro LimaScale $LogoAuthorH 16
  !insertmacro LimaScale $CheckSize 18
  !insertmacro LimaScale $CheckGap 10
  IntOp $FooterBtnY $FooterTop + $RowGap
  IntOp $DialogW $WinW - $SideW
  IntOp $ContentX $SideW + $PadL
  IntOp $ContentW $DialogW - $PadL
  IntOp $ContentW $ContentW - $PadR
  IntOp $PhaseY $BodyTop + $BarH
  IntOp $PhaseY $PhaseY + $LabelGap
  IntOp $ItemY $PhaseY + $LineH
!macroend

!macro LimaCreateFontEx _var _px _face _weight _quality
  IntOp $0 $DPI * ${_px}
  IntOp $0 $0 / 96
  IntOp $0 0 - $0
  System::Call 'gdi32::CreateFontW(i r0, i 0, i 0, i 0, i ${_weight}, i 0, i 0, i 0, i 1, i 0, i 0, i ${_quality}, i 0, w "${_face}") i.s'
  Pop ${_var}
!macroend

!macro LimaCreateFont _var _px _face _weight
  IntOp $0 $DPI * ${_px}
  IntOp $0 $0 / 96
  IntOp $0 0 - $0
  System::Call 'gdi32::CreateFontW(i r0, i 0, i 0, i 0, i ${_weight}, i 0, i 0, i 0, i 1, i 0, i 0, i ${LIMA_FONT_QUALITY}, i 0, w "${_face}") i.s'
  Pop ${_var}
!macroend

!macro LimaCreateFonts
  !insertmacro LimaCreateFont $FontH1 26 $FaceDisp 600
  !insertmacro LimaCreateFont $FontSub 12 $FaceBody 400
  !insertmacro LimaCreateFont $FontText 14 $FaceBody 400
  !insertmacro LimaCreateFont $FontBtn 14 $FaceMed 500
  !insertmacro LimaCreateFont $FontSide 13 $FaceBody 400
  !insertmacro LimaCreateFont $FontNum 11 $FaceMed 500
  !insertmacro LimaCreateFont $FontCap 11 $FaceBody 400
  !insertmacro LimaCreateFont $FontLogo 17 $FaceDisp 500
  !insertmacro LimaCreateFont $FontGlyph 11 "Segoe MDL2 Assets" 400
  !insertmacro LimaCreateFont $FontDot 13 "Segoe UI" 700
  !insertmacro LimaCreateFontEx $FontBtnC 14 $FaceMed 500 5
  !insertmacro LimaCreateFontEx $FontNumC 11 $FaceMed 500 5
  !insertmacro LimaCreateFontEx $FontGlyphC 11 "Segoe MDL2 Assets" 400 5
  !insertmacro LimaCreateFontEx $FontDotC 13 "Segoe UI" 700 5
  IntFmt $CheckGlyph "%c" ${LIMA_CHECK_GLYPH}
  IntFmt $DotGlyph "%c" ${LIMA_DOT_GLYPH}
!macroend

!macro LimaLoadWizardFonts
  StrCpy $FontsOk 0
  !if "${LIMA_FONTS_DIR}" != ""
    InitPluginsDir
    File /nonfatal "/oname=$PLUGINSDIR\logo.bmp" "${LIMA_FONTS_DIR}logo.bmp"
    File /nonfatal "/oname=$PLUGINSDIR\manrope-400.ttf" "${LIMA_FONTS_DIR}manrope-400.ttf"
    File /nonfatal "/oname=$PLUGINSDIR\manrope-500.ttf" "${LIMA_FONTS_DIR}manrope-500.ttf"
    File /nonfatal "/oname=$PLUGINSDIR\onest-500.ttf" "${LIMA_FONTS_DIR}onest-500.ttf"
    StrCpy $FontsOk 1
    System::Call 'gdi32::AddFontResourceExW(w "$PLUGINSDIR\manrope-400.ttf", i 0x10, i 0) i.r0'
    ${If} $0 = 0
      StrCpy $FontsOk 0
    ${EndIf}
    System::Call 'gdi32::AddFontResourceExW(w "$PLUGINSDIR\manrope-500.ttf", i 0x10, i 0) i.r0'
    ${If} $0 = 0
      StrCpy $FontsOk 0
    ${EndIf}
    System::Call 'gdi32::AddFontResourceExW(w "$PLUGINSDIR\onest-500.ttf", i 0x10, i 0) i.r0'
    ${If} $0 = 0
      StrCpy $FontsOk 0
    ${EndIf}
  !endif
  ${If} $FontsOk = 1
    StrCpy $FaceBody "Manrope"
    StrCpy $FaceMed "Manrope Medium"
    StrCpy $FaceDisp "Onest Medium"
  ${Else}
    StrCpy $FaceBody "Segoe UI"
    StrCpy $FaceMed "Segoe UI Semibold"
    StrCpy $FaceDisp "Segoe UI Semibold"
  ${EndIf}
!macroend

!macro LimaCreateStatic _style _x _y _w _h _out
  System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w "", i ${_style}, i ${_x}, i ${_y}, i ${_w}, i ${_h}, p $FrameHost, p 0, p 0, p 0) p.s'
  Pop ${_out}
!macroend

!macro LimaLowerWindow _hwnd
  System::Call 'user32::SetWindowPos(p ${_hwnd}, p 1, i 0, i 0, i 0, i 0, i ${LIMA_SWP_RAISE})'
!macroend

!macro LimaSetText _hwnd _text
  System::Call 'user32::SetWindowTextW(p ${_hwnd}, w "${_text}")'
!macroend

!macro LimaClipStyle _hwnd _style
  ${NSD_AddStyle} ${_hwnd} ${_style}
  System::Call 'user32::SetWindowPos(p ${_hwnd}, p 0, i 0, i 0, i 0, i 0, i ${LIMA_SWP_FRAME})'
!macroend

!macro LimaSetBitmap _hwnd _file _size _out
  IntOp $0 ${LR_LOADFROMFILE} | ${LR_CREATEDIBSECTION}
  System::Call 'user32::LoadImageW(p 0, w "${_file}", i ${IMAGE_BITMAP}, i ${_size}, i ${_size}, i r0) p.s'
  Pop ${_out}
  SendMessage ${_hwnd} ${STM_SETIMAGE} ${IMAGE_BITMAP} ${_out}
!macroend

!macro LimaRoundBitmap _w _h _radius _color _bg _text _textColor _font _out
  StrCpy $RbR4 ${_radius}
  IntOp $RbR4 $RbR4 * $DPI
  IntOp $RbR4 $RbR4 / 96
  IntOp $RbR4 $RbR4 * 4
  IntOp $RbW4 ${_w} * 4
  IntOp $RbH4 ${_h} * 4
  System::Call 'user32::GetDC(p 0) p.s'
  Pop $RbT1
  System::Call 'gdi32::CreateCompatibleDC(p $RbT1) p.s'
  Pop $RbDCB
  System::Call 'gdi32::CreateCompatibleBitmap(p $RbT1, i $RbW4, i $RbH4) p.s'
  Pop $RbBmpB
  System::Call 'gdi32::SelectObject(p $RbDCB, p $RbBmpB) p.s'
  Pop $RbT2
  System::Call 'gdi32::CreateCompatibleDC(p $RbT1) p.s'
  Pop $RbDCS
  System::Call 'gdi32::CreateCompatibleBitmap(p $RbT1, i ${_w}, i ${_h}) p.s'
  Pop $RbBmpS
  System::Call 'gdi32::SelectObject(p $RbDCS, p $RbBmpS) p.s'
  Pop $RbT2
  System::Call 'user32::ReleaseDC(p 0, p $RbT1)'
  System::Call '*(i 0, i 0, i $RbW4, i $RbH4) p.s'
  Pop $RbRect
  StrCpy $RbT1 ${_bg}
  IntOp $RbT2 $RbT1 & 0xFF
  IntOp $RbT2 $RbT2 << 16
  IntOp $RbT3 $RbT1 & 0xFF00
  IntOp $RbT2 $RbT2 | $RbT3
  IntOp $RbT1 $RbT1 >> 16
  IntOp $RbT1 $RbT1 & 0xFF
  IntOp $RbT2 $RbT2 | $RbT1
  System::Call 'gdi32::CreateSolidBrush(i $RbT2) p.s'
  Pop $RbBrush
  System::Call 'user32::FillRect(p $RbDCB, p $RbRect, p $RbBrush)'
  System::Call 'gdi32::DeleteObject(p $RbBrush)'
  System::Free $RbRect
  StrCpy $RbT1 ${_color}
  IntOp $RbT2 $RbT1 & 0xFF
  IntOp $RbT2 $RbT2 << 16
  IntOp $RbT3 $RbT1 & 0xFF00
  IntOp $RbT2 $RbT2 | $RbT3
  IntOp $RbT1 $RbT1 >> 16
  IntOp $RbT1 $RbT1 & 0xFF
  IntOp $RbT2 $RbT2 | $RbT1
  System::Call 'gdi32::CreateSolidBrush(i $RbT2) p.s'
  Pop $RbBrush
  System::Call 'gdi32::SelectObject(p $RbDCB, p $RbBrush) p.s'
  Pop $RbT2
  System::Call 'gdi32::GetStockObject(i 8) p.s'
  Pop $RbT2
  System::Call 'gdi32::SelectObject(p $RbDCB, p $RbT2) p.s'
  Pop $RbT2
  System::Call 'gdi32::RoundRect(p $RbDCB, i 0, i 0, i $RbW4, i $RbH4, i $RbR4, i $RbR4)'
  System::Call 'gdi32::SetStretchBltMode(p $RbDCS, i 4) i.s'
  Pop $RbT2
  System::Call 'gdi32::SetBrushOrgEx(p $RbDCS, i 0, i 0, p 0)'
  System::Call 'gdi32::StretchBlt(p $RbDCS, i 0, i 0, i ${_w}, i ${_h}, p $RbDCB, i 0, i 0, i $RbW4, i $RbH4, i 0x00CC0020)'
  !if "${_text}" != ""
    System::Call 'gdi32::SelectObject(p $RbDCS, p ${_font}) p.s'
    Pop $RbT2
    StrCpy $RbT1 ${_textColor}
    IntOp $RbT2 $RbT1 & 0xFF
    IntOp $RbT2 $RbT2 << 16
    IntOp $RbT3 $RbT1 & 0xFF00
    IntOp $RbT2 $RbT2 | $RbT3
    IntOp $RbT1 $RbT1 >> 16
    IntOp $RbT1 $RbT1 & 0xFF
    IntOp $RbT2 $RbT2 | $RbT1
    System::Call 'gdi32::SetTextColor(p $RbDCS, i $RbT2) i.s'
    Pop $RbT2
    System::Call 'gdi32::SetBkMode(p $RbDCS, i 1) i.s'
    Pop $RbT2
    System::Call '*(i 0, i 0, i ${_w}, i ${_h}) p.s'
    Pop $RbRect
    System::Call 'user32::DrawTextW(p $RbDCS, w "${_text}", i -1, p $RbRect, i 0x25) i.s'
    Pop $RbT2
    System::Free $RbRect
  !endif
  System::Call 'gdi32::DeleteObject(p $RbBrush)'
  System::Call 'gdi32::DeleteDC(p $RbDCB)'
  System::Call 'gdi32::DeleteDC(p $RbDCS)'
  System::Call 'gdi32::DeleteObject(p $RbBmpB)'
  StrCpy ${_out} $RbBmpS
!macroend

!macro LimaRoundCorners _hwnd _w _h _radius
  IntOp $0 ${_radius} * $DPI
  IntOp $0 $0 / 96
  IntOp $0 $0 * 2
  ${If} $0 > ${_h}
    StrCpy $0 ${_h}
  ${EndIf}
  IntOp $1 ${_w} + 1
  IntOp $2 ${_h} + 1
  System::Call 'gdi32::CreateRoundRectRgn(i 0, i 0, i $1, i $2, i $0, i $0) p.r3'
  System::Call 'user32::SetWindowRgn(p ${_hwnd}, p $3, i 1)'
!macroend

!macro LimaParkNavButton _id
  GetDlgItem $0 $HWNDPARENT ${_id}
  ${If} $0 <> 0
    System::Call 'user32::SetWindowPos(p $0, p 0, i -32000, i -32000, i 0, i 0, i ${LIMA_SWP_HIDE})'
    System::Call 'user32::GetWindowLongW(p $0, i -16) i.r1'
    IntOp $1 $1 & 0xFFFEFFFF
    System::Call 'user32::SetWindowLongW(p $0, i -16, i r1)'
  ${EndIf}
!macroend

!macro LimaHideNavButtons
  !insertmacro LimaParkNavButton 1
  !insertmacro LimaParkNavButton 2
  !insertmacro LimaParkNavButton 3
!macroend

!macro LimaDestroyNativeControl _id
  GetDlgItem $0 $HWNDPARENT ${_id}
  ${If} $0 <> 0
    System::Call 'user32::DestroyWindow(p $0)'
  ${EndIf}
!macroend

!macro LimaHideOtherDialogs _move
  System::Call 'user32::GetWindow(p $HWNDPARENT, i 5) p.r0'
  ${Do}
    ${If} $0 = 0
      ${Break}
    ${EndIf}
    System::Call 'user32::GetClassNameW(p r0, w .r1, i 256)'
    ${If} $0 <> $DIALOG
    ${AndIf} $1 S== "#32770"
      System::Call 'user32::ShowWindow(p r0, i 0)'
      !if "${_move}" == "1"
        System::Call 'user32::SetWindowPos(p r0, p 0, i -32000, i -32000, i 0, i 0, i ${LIMA_SWP_MOVE})'
      !endif
    ${EndIf}
    System::Call 'user32::GetWindow(p r0, i 2) p.r0'
  ${Loop}
!macroend

!macro LimaFrameBlock _x _y _w _h _bg _out
  !insertmacro LimaCreateStatic ${LIMA_STYLE_CHILD} ${_x} ${_y} ${_w} ${_h} ${_out}
  SetCtlColors ${_out} "" ${_bg}
!macroend

!macro LimaFrameText _x _y _w _h _text _fg _bg _font _out
  !insertmacro LimaCreateStatic ${LIMA_STYLE_CHILD} ${_x} ${_y} ${_w} ${_h} ${_out}
  !insertmacro LimaSetText ${_out} "${_text}"
  SetCtlColors ${_out} ${_fg} ${_bg}
  SendMessage ${_out} ${LIMA_WM_SETFONT} ${_font} 1
!macroend

!macro LimaCreateStep _i _text
  !if "${_text}" != ""
    IntOp $0 ${_i} - 1
    IntOp $0 $0 * $StepPitch
    IntOp $0 $0 + $StepTop
    IntOp $1 $SideW - $StepPad
    IntOp $1 $1 - $StepPad
    !insertmacro LimaFrameBlock $StepPad $0 $1 $StepRow ${LIMA_COLOR_SIDEBAR} $StepBg${_i}
    IntOp $3 $StepPad + $StepBox
    IntOp $3 $3 + $StepGap
    IntOp $3 $3 + $StepGap
    IntOp $4 $SideW - $3
    IntOp $4 $4 - $StepGap
    !insertmacro LimaFrameText $3 $0 $4 $StepRow "${_text}" ${LIMA_COLOR_MUTED} ${LIMA_COLOR_SIDEBAR} $FontSide $StepLabel${_i}
    !insertmacro LimaClipStyle $StepLabel${_i} 0x00000200
    !insertmacro LimaRoundBitmap $StepBox $StepBox 12 ${LIMA_COLOR_SIDEBAR_IDLE} ${LIMA_COLOR_SIDEBAR} "${_i}" ${LIMA_COLOR_MUTED} $FontNum $StepNumI${_i}
    !insertmacro LimaRoundBitmap $StepBox $StepBox 12 ${LIMA_COLOR_ACCENT} ${LIMA_COLOR_SIDEBAR_ACTIVE} "${_i}" ${LIMA_COLOR_ON_ACCENT} $FontNumC $StepNumA${_i}
    IntOp $2 ${_i} - 1
    IntOp $2 $2 * $StepPitch
    IntOp $2 $2 + $StepTop
    IntOp $3 $StepRow - $StepBox
    IntOp $3 $3 / 2
    IntOp $2 $2 + $3
    !insertmacro LimaCreateStatic ${LIMA_STYLE_BITMAP} $StepPad $2 $StepBox $StepBox $StepNum${_i}
    SendMessage $StepNum${_i} ${STM_SETIMAGE} ${IMAGE_BITMAP} $StepNumI${_i}
  !endif
!macroend

!macro LimaStepColors _i _active
  ${If} $StepBg${_i} <> 0
    ${If} "${_active}" == "${_i}"
      SetCtlColors $StepBg${_i} "" ${LIMA_COLOR_SIDEBAR_ACTIVE}
      SendMessage $StepNum${_i} ${STM_SETIMAGE} ${IMAGE_BITMAP} $StepNumA${_i}
      SetCtlColors $StepLabel${_i} ${LIMA_COLOR_TEXT} ${LIMA_COLOR_SIDEBAR_ACTIVE}
    ${Else}
      SetCtlColors $StepBg${_i} "" ${LIMA_COLOR_SIDEBAR}
      SendMessage $StepNum${_i} ${STM_SETIMAGE} ${IMAGE_BITMAP} $StepNumI${_i}
      SetCtlColors $StepLabel${_i} ${LIMA_COLOR_MUTED} ${LIMA_COLOR_SIDEBAR}
    ${EndIf}
  ${EndIf}
!macroend

!macro LimaSidebarActivate _active
  !insertmacro LimaStepColors 1 "${_active}"
  !insertmacro LimaStepColors 2 "${_active}"
  !insertmacro LimaStepColors 3 "${_active}"
  !insertmacro LimaStepColors 4 "${_active}"
!macroend

!macro LimaCreateFrame _t1 _t2 _t3 _t4
  !insertmacro LimaFrameBlock 0 0 $SideW $WinH ${LIMA_COLOR_SIDEBAR} $SideBg
  !insertmacro LimaFrameBlock $SideW 0 1 $WinH ${LIMA_COLOR_SIDEBAR_LINE} $SideLine
  !insertmacro LimaCreateStep 1 "${_t1}"
  !insertmacro LimaCreateStep 2 "${_t2}"
  !insertmacro LimaCreateStep 3 "${_t3}"
  !insertmacro LimaCreateStep 4 "${_t4}"
  IntOp $0 $WinH - $LogoIcon
  IntOp $0 $0 - $LogoBottom
  IntOp $0 $0 - $LogoLift
  IntOp $1 $LogoPad + $LogoIcon
  IntOp $1 $1 + $LogoGap
  IntOp $2 $SideW - $1
  IntOp $2 $2 - $StepGap
  !insertmacro LimaFrameText $1 $0 $2 $LogoNameH "${PRODUCTNAME}" ${LIMA_COLOR_TEXT} ${LIMA_COLOR_SIDEBAR} $FontLogo $LogoName
  !insertmacro LimaClipStyle $LogoName ${LIMA_EXTRA_END_ELLIPSIS}
  IntOp $0 $0 + $LogoNameH
  !insertmacro LimaFrameText $1 $0 $2 $LogoAuthorH "Автор: ${MANUFACTURER}" ${LIMA_COLOR_MUTED} ${LIMA_COLOR_SIDEBAR} $FontCap $LogoAuthor
  !insertmacro LimaClipStyle $LogoAuthor ${LIMA_EXTRA_END_ELLIPSIS}
  ${If} $FontsOk = 1
    IntOp $0 $WinH - $LogoIcon
    IntOp $0 $0 - $LogoBottom
    !insertmacro LimaCreateStatic ${LIMA_STYLE_BITMAP} $LogoPad $0 $LogoIcon $LogoIcon $LogoBox
    !insertmacro LimaSetBitmap $LogoBox "$PLUGINSDIR\logo.bmp" $LogoIcon $LogoBmp
    System::Call 'user32::ShowWindow(p $LogoBox, i ${LIMA_SHOW_NOACTIVATE})'
  ${EndIf}
  !insertmacro LimaRaiseWindow $StepBg1
  !insertmacro LimaRaiseWindow $StepBg2
  !insertmacro LimaRaiseWindow $StepBg3
  !insertmacro LimaRaiseWindow $StepBg4
  !insertmacro LimaRaiseWindow $SideLine
  !insertmacro LimaRaiseWindow $StepLabel1
  !insertmacro LimaRaiseWindow $StepNum1
  !insertmacro LimaRaiseWindow $StepLabel2
  !insertmacro LimaRaiseWindow $StepNum2
  !insertmacro LimaRaiseWindow $StepLabel3
  !insertmacro LimaRaiseWindow $StepNum3
  !insertmacro LimaRaiseWindow $StepLabel4
  !insertmacro LimaRaiseWindow $StepNum4
  !insertmacro LimaRaiseWindow $LogoName
  !insertmacro LimaRaiseWindow $LogoAuthor
  !insertmacro LimaRaiseWindow $LogoBox
!macroend

!macro LimaFrameMatch _var _hit
  ${If} $0 = ${_var}
    StrCpy ${_hit} 1
  ${EndIf}
!macroend

!macro LimaIsFrame _hit
  StrCpy ${_hit} 0
  !insertmacro LimaFrameMatch $SideBg ${_hit}
  !insertmacro LimaFrameMatch $SideLine ${_hit}
  !insertmacro LimaFrameMatch $StepBg1 ${_hit}
  !insertmacro LimaFrameMatch $StepBg2 ${_hit}
  !insertmacro LimaFrameMatch $StepBg3 ${_hit}
  !insertmacro LimaFrameMatch $StepBg4 ${_hit}
  !insertmacro LimaFrameMatch $StepNum1 ${_hit}
  !insertmacro LimaFrameMatch $StepNum2 ${_hit}
  !insertmacro LimaFrameMatch $StepNum3 ${_hit}
  !insertmacro LimaFrameMatch $StepNum4 ${_hit}
  !insertmacro LimaFrameMatch $StepLabel1 ${_hit}
  !insertmacro LimaFrameMatch $StepLabel2 ${_hit}
  !insertmacro LimaFrameMatch $StepLabel3 ${_hit}
  !insertmacro LimaFrameMatch $StepLabel4 ${_hit}
  !insertmacro LimaFrameMatch $LogoName ${_hit}
  !insertmacro LimaFrameMatch $LogoAuthor ${_hit}
  !insertmacro LimaFrameMatch $LogoBox ${_hit}
!macroend

!macro LimaPageContentToggle _show
  System::Call 'user32::GetWindow(p $DIALOG, i 5) p.r0'
  ${Do}
    ${If} $0 = 0
      ${Break}
    ${EndIf}
    !insertmacro LimaIsFrame $1
    ${If} $1 = 0
      !if "${_show}" == "1"
        System::Call 'user32::ShowWindow(p r0, i ${LIMA_SHOW_NOACTIVATE})'
      !else
        System::Call 'user32::ShowWindow(p r0, i 0)'
      !endif
    ${EndIf}
    System::Call 'user32::GetWindow(p r0, i 2) p.r0'
  ${Loop}
!macroend

!macro LimaHidePageContent
  !insertmacro LimaPageContentToggle 0
!macroend

!macro LimaShowPageContent
  !insertmacro LimaPageContentToggle 1
!macroend

!macro LimaApplyShell
  ${If} $FrameReady = 1
    Return
  ${EndIf}
  StrCpy $FrameReady 1
  !insertmacro LimaInitControls
  System::Call 'user32::GetDpiForWindow(p $HWNDPARENT) i.r0'
  ${If} $0 <= 0
    StrCpy $DPI 96
  ${Else}
    StrCpy $DPI $0
  ${EndIf}
  !insertmacro LimaScaleLayout
  !insertmacro LimaCreateFonts
  SetCtlColors $HWNDPARENT "" ${LIMA_COLOR_WINDOW}
  System::Call 'user32::GetWindowLongW(p $HWNDPARENT, i -16) i.r1'
  IntOp $1 $1 | ${LIMA_WS_CLIPCHILDREN}
  System::Call 'user32::SetWindowLongW(p $HWNDPARENT, i -16, i r1)'
  System::Call 'user32::SetWindowPos(p $HWNDPARENT, p 0, i 0, i 0, i 0, i 0, i ${LIMA_SWP_FRAME})'
  !insertmacro LimaDestroyNativeControl 1028
  !insertmacro LimaDestroyNativeControl 1256
  ${For} $1 1034 1039
    GetDlgItem $0 $HWNDPARENT $1
    ${If} $0 <> 0
      System::Call 'user32::DestroyWindow(p $0)'
    ${EndIf}
  ${Next}
  System::Call '*(i 0, i 0, i $WinW, i $WinH) p.r1'
  System::Call 'user32::GetWindowLongW(p $HWNDPARENT, i -16) i.r2'
  System::Call 'user32::GetWindowLongW(p $HWNDPARENT, i -20) i.r3'
  System::Call 'user32::AdjustWindowRectEx(p r1, i r2, i 0, i r3)'
  System::Call '*$1(i .r4, i .r5, i .r6, i .r7)'
  System::Free $1
  IntOp $8 $6 - $4
  IntOp $9 $7 - $5
  System::Call '*(i 0, i 0, i 0, i 0) p.r1'
  System::Call 'user32::GetWindowRect(p $HWNDPARENT, p r1)'
  System::Call '*$1(i .r2, i .r3, i .r4, i .r5)'
  System::Free $1
  IntOp $6 $4 - $2
  IntOp $7 $5 - $3
  IntOp $0 $6 - $8
  IntOp $0 $0 / 2
  IntOp $2 $2 + $0
  IntOp $0 $7 - $9
  IntOp $0 $0 / 2
  IntOp $3 $3 + $0
  System::Call 'user32::SetWindowPos(p $HWNDPARENT, p 0, i $2, i $3, i $8, i $9, i ${LIMA_SWP_NOZORDER})'
  !insertmacro LimaHideNavButtons
!macroend

!endif
