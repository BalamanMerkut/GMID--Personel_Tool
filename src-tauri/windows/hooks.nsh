; Kaldirinca yalniz GMID Tool'un kendi gmid:// baglanti kaydi silinir.
!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegKey HKCU "Software\Classes\gmid"
!macroend
