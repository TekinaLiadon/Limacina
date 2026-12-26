!ifndef LIMA_CLEANUP_NSH
!define LIMA_CLEANUP_NSH

Var RootPath0
Var RootPath1
Var RootPath2
Var RootPath3
Var RootPath4
Var RootCount0
Var RootCount1
Var RootCount2
Var RootCount3
Var RootCount4
Var TreeDepth
Var TreeDirs
Var TreeFiles
Var TreeDone
Var TreeGrand
Var TreeFailFiles
Var TreeFailDirs
Var TreeSample
Var TreeFolder
Var TreePhase
Var TreeRefresh
Var TreeRootBit
Var TreeRootBase
Var TreeRootTotal
Var TreeRootLen
Var UnDataPath
Var UnConfigDir
Var UnCredentials
Var UnDataWanted
Var UnDataFound
Var UnRootFails
Var UnLeftovers

!macro LimaFileAttrs _path _out
  System::Call 'kernel32::GetFileAttributesW(w "${_path}") i.${_out}'
!macroend

!macro LimaLongPath _path _out
  StrCpy ${_out} "${_path}"
  StrCpy $1 ${_out} 4
  ${If} $1 != "${LIMA_LONGPATH}"
    StrCpy $1 ${_out} 2
    ${If} $1 == "\\"
      StrCpy ${_out} "${LIMA_LONGPATH}UNC\${_out}"
    ${Else}
      StrCpy ${_out} "${LIMA_LONGPATH}${_out}"
    ${EndIf}
  ${EndIf}
  StrLen $1 ${_out}
  ${If} $1 > 4
    StrCpy $2 ${_out} 1 -1
    ${If} $2 == "\"
      StrCpy ${_out} ${_out} -1
    ${EndIf}
  ${EndIf}
!macroend

!macro LimaStripLong _path _out
  StrCpy ${_out} "${_path}"
  StrCpy $0 ${_out} 8
  ${If} $0 == "${LIMA_LONGPATH}UNC\"
    StrCpy ${_out} ${_out} "" 8
    StrCpy ${_out} "\\${_out}"
  ${Else}
    StrCpy $0 ${_out} 4
    ${If} $0 == "${LIMA_LONGPATH}"
      StrCpy ${_out} ${_out} "" 4
    ${EndIf}
  ${EndIf}
!macroend

!macro LimaUnsafeIf _path _special
  StrLen $2 "${_path}"
  ${If} $2 > 0
    StrCpy $3 "${_special}" $2
    ${If} $3 == "${_path}"
      StrLen $4 "${_special}"
      ${If} $4 == $2
        StrCpy $0 0
      ${Else}
        StrCpy $5 "${_special}" 1 $2
        ${If} $5 == "\"
          StrCpy $0 0
        ${EndIf}
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend

!macro LimaSafeRoot _path
  StrCpy $0 0
  ${If} "${_path}" != ""
    StrCpy $0 1
    StrLen $1 "${_path}"
    ${If} $1 < 4
      StrCpy $0 0
    ${EndIf}
    !insertmacro LimaUnsafeIf "${_path}" "$PROFILE"
    !insertmacro LimaUnsafeIf "${_path}" "$WINDIR"
    !insertmacro LimaUnsafeIf "${_path}" "$PROGRAMFILES"
    !insertmacro LimaUnsafeIf "${_path}" "$PROGRAMFILES64"
    !insertmacro LimaUnsafeIf "${_path}" "$APPDATA"
    !insertmacro LimaUnsafeIf "${_path}" "$LOCALAPPDATA"
    !insertmacro LimaUnsafeIf "${_path}" "$DESKTOP"
    !insertmacro LimaUnsafeIf "${_path}" "$DOCUMENTS"
    !insertmacro LimaUnsafeIf "${_path}" "$TEMP"
    !insertmacro LimaUnsafeIf "${_path}" "$SMPROGRAMS"
    !insertmacro LimaUnsafeIf "${_path}" "$STARTMENU"
    ${If} $0 = 1
      ${IfNot} ${FileExists} "${_path}\*.*"
        StrCpy $0 0
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend

!macro LimaCollectRoot _index _path
  StrCpy $RootPath${_index} ""
  !insertmacro LimaSafeRoot "${_path}"
  ${If} $0 = 1
    !insertmacro LimaLongPath "${_path}" $RootPath${_index}
  ${EndIf}
!macroend

!macro LimaCountRefresh
  IntOp $0 $TreeFiles + $TreeDirs
  !insertmacro LimaSetText $OvPhase "Подготовка · найдено $0 элементов"
  !insertmacro LimaPumpMessages
!macroend

!macro LimaDrainStack
  ${While} $TreeDepth > 0
    Pop $1
    IntOp $TreeDepth $TreeDepth - 1
  ${EndWhile}
!macroend

!macro LimaTreeCount _index
  StrCpy $TreeRefresh 0
  StrCpy $TreeDepth 1
  Push "$RootPath${_index}"
  ${Do}
    ${If} $TreeDepth = 0
      ${Break}
    ${EndIf}
    ${If} $PumpAbort = 1
      ${Break}
    ${EndIf}
    Pop $1
    IntOp $TreeDepth $TreeDepth - 1
    ClearErrors
    FindFirst $2 $3 "$1\*"
    ${While} $3 != ""
      ${If} $3 != "."
      ${AndIf} $3 != ".."
        !insertmacro LimaFileAttrs "$1\$3" $4
        ${If} $4 <> -1
          ${If} $4 & ${LIMA_FILE_ATTRIBUTE_DIRECTORY}
            ${If} $4 & ${LIMA_FILE_ATTRIBUTE_REPARSE_POINT}
              IntOp $TreeFiles $TreeFiles + 1
            ${Else}
              IntOp $TreeDirs $TreeDirs + 1
              Push "$1\$3"
              IntOp $TreeDepth $TreeDepth + 1
            ${EndIf}
          ${Else}
            IntOp $TreeFiles $TreeFiles + 1
          ${EndIf}
        ${EndIf}
      ${EndIf}
      IntOp $TreeRefresh $TreeRefresh + 1
      ${If} $TreeRefresh >= 256
        StrCpy $TreeRefresh 0
        !insertmacro LimaCountRefresh
      ${EndIf}
      ClearErrors
      FindNext $2 $3
      ${If} ${Errors}
        ${Break}
      ${EndIf}
    ${EndWhile}
    FindClose $2
  ${Loop}
  !insertmacro LimaDrainStack
  IntOp $0 $TreeFiles + $TreeDirs
  StrCpy $RootCount${_index} $0
!macroend

!macro LimaTreeItem _path
  StrCpy $R8 "${_path}" "" $TreeRootLen
  StrCpy $R9 $R8 1
  ${If} $R9 == "\"
    StrCpy $R8 $R8 "" 1
  ${EndIf}
  !insertmacro LimaSetText $OvItem "$R8"
!macroend

!macro LimaTreeRefresh _path
  IntOp $0 $TreeDone - $TreeRootBase
  !insertmacro LimaSetText $OvPhase "$TreePhase · $0 из $TreeRootTotal"
  ${If} $OvBar <> 0
    StrCpy $0 90
    ${If} $TreeGrand > 0
      IntOp $0 $TreeDone * 80
      IntOp $0 $0 / $TreeGrand
      IntOp $0 $0 + 10
    ${EndIf}
    SendMessage $OvBar ${LIMA_PBM_SETPOS} $0 0
  ${EndIf}
  !if "${_path}" != ""
    !insertmacro LimaTreeItem "${_path}"
  !endif
  !insertmacro LimaPumpMessages
!macroend

!macro LimaTreeTick _path
  IntOp $TreeDone $TreeDone + 1
  IntOp $TreeRefresh $TreeRefresh + 1
  ${If} $TreeRefresh >= 32
    StrCpy $TreeRefresh 0
    !insertmacro LimaTreeRefresh "${_path}"
  ${EndIf}
!macroend

!macro LimaRememberSample _path
  ${If} $TreeSample == ""
    !insertmacro LimaStripLong "${_path}" $TreeSample
    ${GetParent} "$TreeSample" $TreeFolder
  ${EndIf}
!macroend

!macro LimaTreeFailedFile _path
  ${If} ${Errors}
    IntOp $TreeFailFiles $TreeFailFiles + 1
    IntOp $UnRootFails $UnRootFails | $TreeRootBit
    !insertmacro LimaRememberSample "${_path}"
  ${EndIf}
!macroend

!macro LimaTreeFailedDir _path
  ${If} ${Errors}
    IntOp $TreeFailDirs $TreeFailDirs + 1
    IntOp $UnRootFails $UnRootFails | $TreeRootBit
    !insertmacro LimaRememberSample "${_path}"
  ${EndIf}
!macroend

!macro LimaTreeDelete _index
  StrCpy $TreeRefresh 0
  StrCpy $TreePhase "Удаление файлов"
  StrLen $TreeRootLen "$RootPath${_index}"
  IntOp $TreeRootBit 1 << ${_index}
  StrCpy $TreeRootBase $TreeDone
  IntOp $TreeRootTotal $RootCount${_index} - $TreeDone
  StrCpy $TreeDepth 2
  Push "R$RootPath${_index}"
  Push "D$RootPath${_index}"
  ${Do}
    ${If} $TreeDepth = 0
      ${Break}
    ${EndIf}
    ${If} $PumpAbort = 1
      ${Break}
    ${EndIf}
    Pop $1
    IntOp $TreeDepth $TreeDepth - 1
    StrCpy $5 $1 1
    StrCpy $1 $1 "" 1
    ${If} $5 == "R"
      !insertmacro LimaStripLong "$1" $8
      ClearErrors
      RMDir "$8"
      !insertmacro LimaTreeFailedDir "$1"
      !insertmacro LimaTreeTick ""
    ${Else}
      !insertmacro LimaTreeRefresh "$1"
      ClearErrors
      FindFirst $2 $3 "$1\*"
      ${While} $3 != ""
        ${If} $3 != "."
        ${AndIf} $3 != ".."
          StrCpy $4 "$1\$3"
          !insertmacro LimaFileAttrs "$4" $6
          ${If} $6 = -1
            !insertmacro LimaTreeTick "$4"
          ${ElseIf} $6 & ${LIMA_FILE_ATTRIBUTE_DIRECTORY}
            ${If} $6 & ${LIMA_FILE_ATTRIBUTE_REPARSE_POINT}
              !insertmacro LimaStripLong "$4" $8
              ClearErrors
              RMDir "$8"
              !insertmacro LimaTreeFailedFile "$4"
              !insertmacro LimaTreeTick "$4"
            ${Else}
              Push "R$4"
              Push "D$4"
              IntOp $TreeDepth $TreeDepth + 2
              !insertmacro LimaTreeTick ""
            ${EndIf}
          ${Else}
            ClearErrors
            Delete "$4"
            ${If} ${Errors}
              ClearErrors
              SetFileAttributes "$4" NORMAL
              Delete "$4"
            ${EndIf}
            !insertmacro LimaTreeFailedFile "$4"
            !insertmacro LimaTreeTick "$4"
          ${EndIf}
        ${EndIf}
        ${If} $PumpAbort = 1
          ${Break}
        ${EndIf}
        ClearErrors
        FindNext $2 $3
        ${If} ${Errors}
          ${Break}
        ${EndIf}
      ${EndWhile}
      FindClose $2
    ${EndIf}
  ${Loop}
  !insertmacro LimaDrainStack
  !insertmacro LimaTreeRefresh ""
!macroend

!macro LimaDeleteCredentials
  ${If} $UnCredentials != ""
    StrCpy $1 $UnCredentials
    ${Do}
      ${UnStrLoc} $2 $1 "|" ">"
      ${If} $2 = -1
        StrCpy $3 $1
        StrCpy $1 ""
      ${Else}
        StrCpy $3 $1 $2
        IntOp $2 $2 + 1
        StrCpy $1 $1 "" $2
      ${EndIf}
      System::Call 'advapi32::CredDeleteW(w "$3", i 1, i 0) i.r4'
      ${If} $1 == ""
        ${Break}
      ${EndIf}
    ${Loop}
  ${EndIf}
!macroend

!macro LimaCountRoot _index
  ${If} $RootPath${_index} != ""
    !insertmacro LimaTreeCount ${_index}
  ${EndIf}
!macroend

!macro LimaDeleteRoot _index
  ${If} $RootPath${_index} != ""
    !insertmacro LimaStripLong "$RootPath${_index}" $R8
    !insertmacro LimaSetText $OvSub "$R8"
    !insertmacro LimaTreeDelete ${_index}
  ${EndIf}
!macroend

!macro LimaRetryMask _index
  IntOp $0 1 << ${_index}
  IntOp $0 $R7 & $0
!macroend

!macro LimaRetryCount _index
  !insertmacro LimaRetryMask ${_index}
  ${If} $0 <> 0
    !insertmacro LimaTreeCount ${_index}
  ${EndIf}
!macroend

!macro LimaRetryDelete _index
  !insertmacro LimaRetryMask ${_index}
  ${If} $0 <> 0
    !insertmacro LimaDeleteRoot ${_index}
  ${EndIf}
!macroend

!endif
