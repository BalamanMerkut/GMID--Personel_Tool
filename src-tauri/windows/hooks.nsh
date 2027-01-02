; Kaldirinca eski surumlerin (v0.388 oncesi) yazdigi gmid:// baglanti kaydi silinir.
!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegKey HKCU "Software\Classes\gmid"
!macroend
