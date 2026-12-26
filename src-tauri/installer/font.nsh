; The Tauri template selects Unicode before loading this hook.
!ifndef NSIS_UNICODE
  !error "Rainydive requires a Unicode installer"
!endif
SetFont "Segoe UI" 9
!define MUI_WELCOMEPAGE_TITLE "Rainydive суулгацад тавтай морилно уу"
!define MUI_WELCOMEPAGE_TEXT "Монгол хэлний дуут туслахыг компьютерт тань суулгана.$\\r$\\n$\\r$\\nҮргэлжлүүлэхийн өмнө нээлттэй байгаа Rainydive програмыг хаана уу."
!define MUI_FINISHPAGE_TITLE "Rainydive суулгаж дууслаа"
!define MUI_FINISHPAGE_TEXT "Өөрийн микрофоныг тохируулаад монголоор команд өгөөрэй."
