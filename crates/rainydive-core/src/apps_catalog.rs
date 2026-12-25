use serde::{Deserialize, Serialize};

/// One entry in RAINYDIVE's 100-program Windows desktop catalog.
#[derive(Debug, Clone, Serialize)]
pub struct CatalogApp {
    pub num: u16,
    pub id: &'static str,
    pub category_id: &'static str,
    pub category_mn: &'static str,
    pub name: &'static str,
    pub purpose_mn: &'static str,
    pub aliases: &'static [&'static str],
    pub exe_names: &'static [&'static str],
    pub uri_scheme: Option<&'static str>,
    pub web_url: Option<&'static str>,
    pub window_hints: &'static [&'static str],
    pub macos_only_note: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogAppDto {
    pub num: u16,
    pub id: String,
    pub category_id: String,
    pub category_mn: String,
    pub name: String,
    pub purpose_mn: String,
    pub has_web_fallback: bool,
    pub macos_only_note: bool,
}

impl From<&CatalogApp> for CatalogAppDto {
    fn from(a: &CatalogApp) -> Self {
        Self {
            num: a.num,
            id: a.id.to_string(),
            category_id: a.category_id.to_string(),
            category_mn: a.category_mn.to_string(),
            name: a.name.to_string(),
            purpose_mn: a.purpose_mn.to_string(),
            has_web_fallback: a.web_url.is_some(),
            macos_only_note: a.macos_only_note,
        }
    }
}

macro_rules! app {
    ($num:expr, $id:expr, $cid:expr, $cmn:expr, $name:expr, $purp:expr, $aliases:expr, $exes:expr, $uri:expr, $web:expr, $hints:expr, $mac:expr) => {
        CatalogApp {
            num: $num,
            id: $id,
            category_id: $cid,
            category_mn: $cmn,
            name: $name,
            purpose_mn: $purp,
            aliases: $aliases,
            exe_names: $exes,
            uri_scheme: $uri,
            web_url: $web,
            window_hints: $hints,
            macos_only_note: $mac,
        }
    };
}

/// Complete 100-program catalog across 10 categories.
pub static APPS_CATALOG: &[CatalogApp] = &[
    // 1. Оффис, бичиг баримт (1–10)
    app!(1, "microsoft-word", "office", "Оффис, бичиг баримт", "Microsoft Word", "Бичиг баримт",
        &["microsoft word", "ms word", "word", "ворд", "вөрд", "бичиг баримт"],
        &["WINWORD.EXE", "winword.exe"], Some("ms-word:"), Some("https://www.office.com/launch/word"), &["Word", "WINWORD"], false),
    app!(2, "microsoft-excel", "office", "Оффис, бичиг баримт", "Microsoft Excel", "Тооцоолол",
        &["microsoft excel", "ms excel", "excel", "эксел", "эксэл", "хүснэгт"],
        &["EXCEL.EXE", "excel.exe"], Some("ms-excel:"), Some("https://www.office.com/launch/excel"), &["Excel", "EXCEL"], false),
    app!(3, "microsoft-powerpoint", "office", "Оффис, бичиг баримт", "Microsoft PowerPoint", "Танилцуулга",
        &["microsoft powerpoint", "powerpoint", "ppt", "пауэрпойнт", "паверпойнт", "слайд", "танилцуулга"],
        &["POWERPNT.EXE", "powerpnt.exe"], Some("ms-powerpoint:"), Some("https://www.office.com/launch/powerpoint"), &["PowerPoint", "POWERPNT"], false),
    app!(4, "microsoft-outlook", "office", "Оффис, бичиг баримт", "Microsoft Outlook", "Имэйл",
        &["microsoft outlook", "outlook", "аутлук", "оутлук"],
        &["OUTLOOK.EXE", "olk.exe", "outlook.exe"], Some("mailto:"), Some("https://outlook.live.com"), &["Outlook", "OUTLOOK"], false),
    app!(5, "microsoft-onenote", "office", "Оффис, бичиг баримт", "Microsoft OneNote", "Тэмдэглэл",
        &["microsoft onenote", "onenote", "уанноут", "ванноут"],
        &["ONENOTE.EXE", "onenote.exe"], Some("onenote:"), Some("https://www.onenote.com"), &["OneNote", "ONENOTE"], false),
    app!(6, "microsoft-access", "office", "Оффис, бичиг баримт", "Microsoft Access", "Өгөгдлийн сан",
        &["microsoft access", "ms access", "access", "аксесс", "аксес"],
        &["MSACCESS.EXE", "msaccess.exe"], Some("ms-access:"), None, &["Access", "MSACCESS"], false),
    app!(7, "adobe-acrobat-reader", "office", "Оффис, бичиг баримт", "Adobe Acrobat Reader", "PDF унших",
        &["adobe acrobat reader", "acrobat reader", "adobe reader", "акробат ридер", "пдф уншигч"],
        &["AcroRd32.exe", "Acrobat.exe"], None, None, &["Acrobat Reader", "Adobe Acrobat"], false),
    app!(8, "adobe-acrobat-pro", "office", "Оффис, бичиг баримт", "Adobe Acrobat Pro", "PDF засварлах",
        &["adobe acrobat pro", "acrobat pro", "adobe acrobat", "акробат про", "акробат"],
        &["Acrobat.exe"], None, None, &["Adobe Acrobat"], false),
    app!(9, "wps-office", "office", "Оффис, бичиг баримт", "WPS Office", "Оффис",
        &["wps office", "wps", "впс оффис", "впс"],
        &["ksolaunch.exe", "wps.exe"], None, None, &["WPS Office", "WPS"], false),
    app!(10, "libreoffice", "office", "Оффис, бичиг баримт", "LibreOffice", "Үнэгүй оффис",
        &["libreoffice", "libre office", "либре оффис", "либреоффис"],
        &["soffice.exe"], None, None, &["LibreOffice"], false),

    // 2. Интернэт хөтөч (11–18)
    app!(11, "google-chrome", "browser", "Интернэт хөтөч", "Google Chrome", "Интернэт",
        &["google chrome", "chrome", "хром", "гүүгл хром", "кром"],
        &["chrome.exe"], None, Some("https://www.google.com"), &["Google Chrome", "Chrome"], false),
    app!(12, "microsoft-edge", "browser", "Интернэт хөтөч", "Microsoft Edge", "Интернэт",
        &["microsoft edge", "ms edge", "edge", "эдж", "эйдж"],
        &["msedge.exe"], Some("microsoft-edge:"), Some("https://www.bing.com"), &["Edge", "Microsoft Edge"], false),
    app!(13, "mozilla-firefox", "browser", "Интернэт хөтөч", "Mozilla Firefox", "Интернэт",
        &["mozilla firefox", "firefox", "файрфокс", "мозилла"],
        &["firefox.exe"], None, None, &["Firefox", "Mozilla Firefox"], false),
    app!(14, "opera", "browser", "Интернэт хөтөч", "Opera", "Интернэт",
        &["opera browser", "opera gx", "opera", "опера"],
        &["opera.exe", "launcher.exe"], None, None, &["Opera"], false),
    app!(15, "brave", "browser", "Интернэт хөтөч", "Brave", "Интернэт",
        &["brave browser", "brave", "брэйв", "брейв"],
        &["brave.exe"], None, None, &["Brave"], false),
    app!(16, "safari", "browser", "Интернэт хөтөч", "Safari", "Интернэт",
        &["safari", "сафари"],
        &["Safari.exe"], None, Some("https://www.apple.com/safari/"), &["Safari"], true),
    app!(17, "vivaldi", "browser", "Интернэт хөтөч", "Vivaldi", "Интернэт",
        &["vivaldi", "вивальди", "вивалди"],
        &["vivaldi.exe"], None, None, &["Vivaldi"], false),
    app!(18, "tor-browser", "browser", "Интернэт хөтөч", "Tor Browser", "Нууцлалтай интернэт",
        &["tor browser", "тор хөтөч", "тор браузер"],
        &["firefox.exe", "tor.exe"], None, Some("https://www.torproject.org"), &["Tor Browser"], false),

    // 3. Харилцаа холбоо (19–28)
    app!(19, "facebook-messenger", "communication", "Харилцаа холбоо", "Facebook Messenger", "Чат",
        &["facebook messenger", "messenger", "мессенжер", "фэйсбүүк мессенжер"],
        &["Messenger.exe"], Some("messenger:"), Some("https://www.messenger.com"), &["Messenger"], false),
    app!(20, "telegram", "communication", "Харилцаа холбоо", "Telegram", "Чат",
        &["telegram desktop", "telegram", "телеграм", "тэлэграм"],
        &["Telegram.exe"], Some("tg:"), Some("https://web.telegram.org"), &["Telegram"], false),
    app!(21, "whatsapp", "communication", "Харилцаа холбоо", "WhatsApp", "Чат, дуудлага",
        &["whatsapp", "ватсап", "вотсап", "ватсапп"],
        &["WhatsApp.exe"], Some("whatsapp:"), Some("https://web.whatsapp.com"), &["WhatsApp"], false),
    app!(22, "viber", "communication", "Харилцаа холбоо", "Viber", "Чат, дуудлага",
        &["viber", "вайбер", "вайбэр"],
        &["Viber.exe"], Some("viber:"), None, &["Viber"], false),
    app!(23, "discord", "communication", "Харилцаа холбоо", "Discord", "Чат, групп",
        &["discord", "дискорд"],
        &["Discord.exe", "Update.exe"], Some("discord:"), Some("https://discord.com/app"), &["Discord"], false),
    app!(24, "zoom", "communication", "Харилцаа холбоо", "Zoom", "Видео хурал",
        &["zoom workplace", "zoom", "зүүм", "зум"],
        &["Zoom.exe"], Some("zoommtg:"), Some("https://zoom.us/join"), &["Zoom"], false),
    app!(25, "microsoft-teams", "communication", "Харилцаа холбоо", "Microsoft Teams", "Байгууллагын харилцаа",
        &["microsoft teams", "ms teams", "teams", "тимс", "тиймс"],
        &["ms-teams.exe", "Teams.exe"], Some("msteams:"), Some("https://teams.microsoft.com"), &["Microsoft Teams", "Teams"], false),
    app!(26, "slack", "communication", "Харилцаа холбоо", "Slack", "Багийн ажиллагаа",
        &["slack", "слак", "слэк"],
        &["slack.exe"], Some("slack:"), Some("https://app.slack.com"), &["Slack"], false),
    app!(27, "wechat", "communication", "Харилцаа холбоо", "WeChat", "Чат",
        &["wechat", "вичат", "вийчат"],
        &["WeChat.exe"], Some("weixin:"), None, &["WeChat"], false),
    app!(28, "signal", "communication", "Харилцаа холбоо", "Signal", "Нууцлалтай чат",
        &["signal desktop", "signal", "сигнал"],
        &["Signal.exe"], Some("sgnl:"), None, &["Signal"], false),

    // 4. График дизайн, зураг (29–40)
    app!(29, "adobe-photoshop", "design", "График дизайн, зураг", "Adobe Photoshop", "Зураг засвар",
        &["adobe photoshop", "photoshop", "фотошоп"],
        &["Photoshop.exe"], None, None, &["Adobe Photoshop", "Photoshop"], false),
    app!(30, "adobe-illustrator", "design", "График дизайн, зураг", "Adobe Illustrator", "Вектор дизайн",
        &["adobe illustrator", "illustrator", "иллюстратор"],
        &["Illustrator.exe"], None, None, &["Adobe Illustrator", "Illustrator"], false),
    app!(31, "adobe-lightroom", "design", "График дизайн, зураг", "Adobe Lightroom", "Фото зураг",
        &["adobe lightroom", "lightroom", "лайтрүүм", "лайтрум"],
        &["Lightroom.exe"], None, None, &["Lightroom"], false),
    app!(32, "adobe-indesign", "design", "График дизайн, зураг", "Adobe InDesign", "Ном, сэтгүүл",
        &["adobe indesign", "indesign", "индизайн"],
        &["InDesign.exe"], None, None, &["InDesign"], false),
    app!(33, "coreldraw", "design", "График дизайн, зураг", "CorelDRAW", "График дизайн",
        &["coreldraw", "corel draw", "corel", "корел", "корелдрав"],
        &["CorelDRW.exe"], None, None, &["CorelDRAW"], false),
    app!(34, "canva", "design", "График дизайн, зураг", "Canva", "Дизайн",
        &["canva", "канва"],
        &["Canva.exe"], None, Some("https://www.canva.com"), &["Canva"], false),
    app!(35, "figma", "design", "График дизайн, зураг", "Figma", "UI/UX дизайн",
        &["figma", "фигма"],
        &["Figma.exe"], Some("figma:"), Some("https://www.figma.com"), &["Figma"], false),
    app!(36, "gimp", "design", "График дизайн, зураг", "GIMP", "Зураг засвар",
        &["gimp", "гимп"],
        &["gimp-2.10.exe", "gimp-3.0.exe", "gimp.exe"], None, None, &["GIMP"], false),
    app!(37, "krita", "design", "График дизайн, зураг", "Krita", "Дижитал зураг",
        &["krita", "крита"],
        &["krita.exe"], None, None, &["Krita"], false),
    app!(38, "paint-net", "design", "График дизайн, зураг", "Paint.NET", "Зураг засвар",
        &["paint.net", "paintnet", "пэйнт нет"],
        &["paintdotnet.exe"], None, None, &["paint.net", "Paint.NET"], false),
    app!(39, "inkscape", "design", "График дизайн, зураг", "Inkscape", "Вектор зураг",
        &["inkscape", "инкскэйп", "инкскейп"],
        &["inkscape.exe"], None, None, &["Inkscape"], false),
    app!(40, "microsoft-paint", "design", "График дизайн, зураг", "Microsoft Paint", "Энгийн зураг",
        &["microsoft paint", "ms paint", "mspaint", "пэйнт", "зургийн самбар"],
        &["mspaint.exe"], None, None, &["Paint"], false),

    // 5. Видео, аудио (41–55)
    app!(41, "adobe-premiere-pro", "media", "Видео, аудио", "Adobe Premiere Pro", "Видео монтаж",
        &["adobe premiere pro", "premiere pro", "premiere", "премьер про", "премьер"],
        &["Adobe Premiere Pro.exe"], None, None, &["Premiere Pro"], false),
    app!(42, "adobe-after-effects", "media", "Видео, аудио", "Adobe After Effects", "Анимаци, эффект",
        &["adobe after effects", "after effects", "афтер эффект", "афтер эффектс"],
        &["AfterFX.exe"], None, None, &["After Effects"], false),
    app!(43, "davinci-resolve", "media", "Видео, аудио", "DaVinci Resolve", "Видео монтаж",
        &["davinci resolve", "davinci", "давинчи", "да винчи"],
        &["Resolve.exe"], None, None, &["DaVinci Resolve"], false),
    app!(44, "capcut", "media", "Видео, аудио", "CapCut", "Видео засвар",
        &["capcut", "cap cut", "капкат", "кэпкат"],
        &["CapCut.exe"], None, Some("https://www.capcut.com"), &["CapCut"], false),
    app!(45, "filmora", "media", "Видео, аудио", "Filmora", "Видео монтаж",
        &["wondershare filmora", "filmora", "филмора"],
        &["Wondershare Filmora.exe", "Filmora.exe"], None, None, &["Filmora"], false),
    app!(46, "final-cut-pro", "media", "Видео, аудио", "Final Cut Pro", "Видео монтаж",
        &["final cut pro", "final cut", "файнал кат"],
        &[], None, Some("https://www.apple.com/final-cut-pro/"), &["Final Cut Pro"], true),
    app!(47, "obs-studio", "media", "Видео, аудио", "OBS Studio", "Дэлгэц бичлэг, стрийм",
        &["obs studio", "obs", "обс студио", "обс"],
        &["obs64.exe", "obs32.exe"], None, None, &["OBS"], false),
    app!(48, "vlc-media-player", "media", "Видео, аудио", "VLC Media Player", "Видео тоглуулагч",
        &["vlc media player", "vlc", "влс", "ви эл си"],
        &["vlc.exe"], None, None, &["VLC"], false),
    app!(49, "kmplayer", "media", "Видео, аудио", "KMPlayer", "Видео тоглуулагч",
        &["kmplayer", "km player", "км плэйер", "кмплэйер"],
        &["KMPlayer.exe", "KMPlayer64.exe"], None, None, &["KMPlayer"], false),
    app!(50, "potplayer", "media", "Видео, аудио", "PotPlayer", "Видео тоглуулагч",
        &["potplayer", "pot player", "потплэйер", "пот плэйер"],
        &["PotPlayerMini64.exe", "PotPlayerMini.exe", "PotPlayer.exe"], None, None, &["PotPlayer"], false),
    app!(51, "audacity", "media", "Видео, аудио", "Audacity", "Дуу засвар",
        &["audacity", "аудасити", "одасити"],
        &["Audacity.exe"], None, None, &["Audacity"], false),
    app!(52, "fl-studio", "media", "Видео, аудио", "FL Studio", "Хөгжим бүтээх",
        &["fl studio", "фл студио", "эф эл студио"],
        &["FL64.exe", "FL.exe"], None, None, &["FL Studio"], false),
    app!(53, "adobe-audition", "media", "Видео, аудио", "Adobe Audition", "Аудио засвар",
        &["adobe audition", "audition", "аудишн", "одишн"],
        &["Adobe Audition.exe"], None, None, &["Audition"], false),
    app!(54, "spotify", "media", "Видео, аудио", "Spotify", "Хөгжим сонсох",
        &["spotify", "спотифай", "спотифи"],
        &["Spotify.exe"], Some("spotify:"), Some("https://open.spotify.com"), &["Spotify"], false),
    app!(55, "ableton-live", "media", "Видео, аудио", "Ableton Live", "Хөгжим бүтээх",
        &["ableton live", "ableton", "эйблтон", "аблетон"],
        &["Ableton Live 12 Suite.exe", "Ableton Live 11 Suite.exe", "Ableton Live.exe"], None, None, &["Ableton Live"], false),

    // 6. Архитектур, инженерчлэл, 3D (56–67)
    app!(56, "autocad", "cad3d", "Архитектур, инженерчлэл, 3D", "AutoCAD", "Инженерийн зураг",
        &["autocad", "auto cad", "автокад", "аутокад"],
        &["acad.exe"], None, None, &["AutoCAD"], false),
    app!(57, "autodesk-revit", "cad3d", "Архитектур, инженерчлэл, 3D", "Autodesk Revit", "Барилгын зураг",
        &["autodesk revit", "revit", "ревит", "рэвит"],
        &["Revit.exe"], None, None, &["Revit"], false),
    app!(58, "sketchup", "cad3d", "Архитектур, инженерчлэл, 3D", "SketchUp", "3D загвар",
        &["sketchup", "sketch up", "скетчап", "скэтчап"],
        &["SketchUp.exe"], None, Some("https://app.sketchup.com"), &["SketchUp"], false),
    app!(59, "blender", "cad3d", "Архитектур, инженерчлэл, 3D", "Blender", "3D, анимаци",
        &["blender", "блендер", "блэндэр"],
        &["blender.exe"], None, None, &["Blender"], false),
    app!(60, "autodesk-3ds-max", "cad3d", "Архитектур, инженерчлэл, 3D", "Autodesk 3ds Max", "3D загвар",
        &["autodesk 3ds max", "3ds max", "3d max", "3д макс", "три дэ макс"],
        &["3dsmax.exe"], None, None, &["3ds Max"], false),
    app!(61, "autodesk-maya", "cad3d", "Архитектур, инженерчлэл, 3D", "Autodesk Maya", "3D анимаци",
        &["autodesk maya", "maya", "маяа"],
        &["maya.exe"], None, None, &["Maya"], false),
    app!(62, "solidworks", "cad3d", "Архитектур, инженерчлэл, 3D", "SolidWorks", "Механик инженерчлэл",
        &["solidworks", "solid works", "солидворкс"],
        &["SLDWORKS.exe"], None, None, &["SOLIDWORKS", "SolidWorks"], false),
    app!(63, "autodesk-fusion", "cad3d", "Архитектур, инженерчлэл, 3D", "Autodesk Fusion", "3D инженерчлэл",
        &["autodesk fusion", "fusion 360", "fusion", "фьюжн"],
        &["Fusion360.exe", "FusionLauncher.exe"], None, None, &["Fusion"], false),
    app!(64, "archicad", "cad3d", "Архитектур, инженерчлэл, 3D", "Archicad", "Архитектур",
        &["archicad", "архикад", "арчикад"],
        &["Archicad.exe", "ARCHICAD.exe"], None, None, &["Archicad", "ARCHICAD"], false),
    app!(65, "lumion", "cad3d", "Архитектур, инженерчлэл, 3D", "Lumion", "Архитектурын дүрслэл",
        &["lumion", "лумион", "люмион"],
        &["Lumion.exe"], None, None, &["Lumion"], false),
    app!(66, "matlab", "cad3d", "Архитектур, инженерчлэл, 3D", "MATLAB", "Математик, инженерчлэл",
        &["matlab", "матлаб"],
        &["matlab.exe"], None, None, &["MATLAB"], false),
    app!(67, "cinema-4d", "cad3d", "Архитектур, инженерчлэл, 3D", "Cinema 4D", "3D график",
        &["cinema 4d", "cinema4d", "c4d", "синема 4д"],
        &["Cinema 4D.exe"], None, None, &["Cinema 4D"], false),

    // 7. Программ хөгжүүлэлт (68–79)
    app!(68, "visual-studio-code", "dev", "Программ хөгжүүлэлт", "Visual Studio Code", "Код бичих",
        &["visual studio code", "vs code", "vscode", "ви эс код", "вс код"],
        &["Code.exe", "code.cmd"], Some("vscode:"), None, &["Visual Studio Code"], false),
    app!(69, "visual-studio", "dev", "Программ хөгжүүлэлт", "Visual Studio", "Программ хөгжүүлэх",
        &["visual studio", "вижуал студио"],
        &["devenv.exe"], None, None, &["Microsoft Visual Studio", "Visual Studio"], false),
    app!(70, "notepad-plus-plus", "dev", "Программ хөгжүүлэлт", "Notepad++", "Текст, код",
        &["notepad++", "notepad plus plus", "ноутпад плас плас"],
        &["notepad++.exe"], None, None, &["Notepad++"], false),
    app!(71, "intellij-idea", "dev", "Программ хөгжүүлэлт", "IntelliJ IDEA", "Java хөгжүүлэлт",
        &["intellij idea", "intellij", "интеллиж"],
        &["idea64.exe", "idea.exe"], None, None, &["IntelliJ IDEA"], false),
    app!(72, "pycharm", "dev", "Программ хөгжүүлэлт", "PyCharm", "Python хөгжүүлэлт",
        &["pycharm", "пайчарм"],
        &["pycharm64.exe", "pycharm.exe"], None, None, &["PyCharm"], false),
    app!(73, "android-studio", "dev", "Программ хөгжүүлэлт", "Android Studio", "Android хөгжүүлэлт",
        &["android studio", "андроид студио"],
        &["studio64.exe", "studio.exe"], None, None, &["Android Studio"], false),
    app!(74, "github-desktop", "dev", "Программ хөгжүүлэлт", "GitHub Desktop", "Кодын удирдлага",
        &["github desktop", "гитхаб десктоп", "гитхаб"],
        &["GitHubDesktop.exe"], Some("x-github-client:"), Some("https://github.com"), &["GitHub Desktop"], false),
    app!(75, "docker-desktop", "dev", "Программ хөгжүүлэлт", "Docker Desktop", "Контейнер",
        &["docker desktop", "docker", "докер"],
        &["Docker Desktop.exe"], None, None, &["Docker Desktop"], false),
    app!(76, "postman", "dev", "Программ хөгжүүлэлт", "Postman", "API туршилт",
        &["postman", "постмэн", "постман"],
        &["Postman.exe"], None, Some("https://web.postman.co"), &["Postman"], false),
    app!(77, "unity", "dev", "Программ хөгжүүлэлт", "Unity", "Тоглоом хөгжүүлэлт",
        &["unity hub", "unity", "юнити"],
        &["Unity Hub.exe", "Unity.exe"], None, None, &["Unity"], false),
    app!(78, "unreal-engine", "dev", "Программ хөгжүүлэлт", "Unreal Engine", "Тоглоом хөгжүүлэлт",
        &["unreal engine", "unreal", "анриал энжин", "анриал"],
        &["UnrealEditor.exe", "EpicGamesLauncher.exe"], None, None, &["Unreal Editor", "Unreal Engine"], false),
    app!(79, "godot-engine", "dev", "Программ хөгжүүлэлт", "Godot Engine", "Тоглоом хөгжүүлэлт",
        &["godot engine", "godot", "годот"],
        &["Godot.exe", "godot.exe"], None, None, &["Godot"], false),

    // 8. Файл, систем, компьютерын удирдлага (80–90)
    app!(80, "winrar", "system", "Файл, систем, компьютерын удирдлага", "WinRAR", "Файл шахах",
        &["winrar", "винрар"],
        &["WinRAR.exe"], None, None, &["WinRAR"], false),
    app!(81, "7-zip", "system", "Файл, систем, компьютерын удирдлага", "7-Zip", "Файл шахах",
        &["7-zip", "7zip", "севен зип", "долоо зип"],
        &["7zFM.exe"], None, None, &["7-Zip"], false),
    app!(82, "ccleaner", "system", "Файл, систем, компьютерын удирдлага", "CCleaner", "Систем цэвэрлэх",
        &["ccleaner", "сиклинер", "си клинер"],
        &["CCleaner64.exe", "CCleaner.exe"], None, None, &["CCleaner"], false),
    app!(83, "teamviewer", "system", "Файл, систем, компьютерын удирдлага", "TeamViewer", "Алсын удирдлага",
        &["teamviewer", "тимвьюер", "тимвьер"],
        &["TeamViewer.exe"], None, None, &["TeamViewer"], false),
    app!(84, "anydesk", "system", "Файл, систем, компьютерын удирдлага", "AnyDesk", "Алсын удирдлага",
        &["anydesk", "энидеск", "анидеск"],
        &["AnyDesk.exe"], None, None, &["AnyDesk"], false),
    app!(85, "rustdesk", "system", "Файл, систем, компьютерын удирдлага", "RustDesk", "Алсын удирдлага",
        &["rustdesk", "растдеск"],
        &["rustdesk.exe"], None, None, &["RustDesk"], false),
    app!(86, "internet-download-manager", "system", "Файл, систем, компьютерын удирдлага", "Internet Download Manager", "Файл татах",
        &["internet download manager", "idm", "ай ди эм"],
        &["IDMan.exe"], None, None, &["Internet Download Manager"], false),
    app!(87, "microsoft-powertoys", "system", "Файл, систем, компьютерын удирдлага", "Microsoft PowerToys", "Windows нэмэлт хэрэгсэл",
        &["microsoft powertoys", "powertoys", "пауэртойс"],
        &["PowerToys.exe"], None, None, &["PowerToys"], false),
    app!(88, "google-drive", "system", "Файл, систем, компьютерын удирдлага", "Google Drive", "Үүлэн хадгалалт",
        &["google drive", "гүүгл драйв", "гугл драйв"],
        &["GoogleDriveFS.exe"], None, Some("https://drive.google.com"), &["Google Drive"], false),
    app!(89, "microsoft-onedrive", "system", "Файл, систем, компьютерын удирдлага", "Microsoft OneDrive", "Үүлэн хадгалалт",
        &["microsoft onedrive", "onedrive", "уандрайв", "вандрайв"],
        &["OneDrive.exe"], None, Some("https://onedrive.live.com"), &["OneDrive"], false),
    app!(90, "dropbox", "system", "Файл, систем, компьютерын удирдлага", "Dropbox", "Үүлэн хадгалалт",
        &["dropbox", "дропбокс"],
        &["Dropbox.exe"], None, Some("https://www.dropbox.com"), &["Dropbox"], false),

    // 9. Аюулгүй байдал (91–95)
    app!(91, "microsoft-defender", "security", "Аюулгүй байдал", "Microsoft Defender", "Антивирус",
        &["microsoft defender", "windows defender", "windows security", "дефендер", "вирус шалгах"],
        &["MSASCuiL.exe"], Some("windowsdefender:"), None, &["Windows Security", "Defender"], false),
    app!(92, "avast-antivirus", "security", "Аюулгүй байдал", "Avast Antivirus", "Антивирус",
        &["avast antivirus", "avast", "аваст"],
        &["AvastUI.exe"], None, None, &["Avast"], false),
    app!(93, "eset-nod32", "security", "Аюулгүй байдал", "ESET NOD32", "Антивирус",
        &["eset nod32", "eset", "nod32", "эсэт", "нод32"],
        &["egui.exe"], None, None, &["ESET"], false),
    app!(94, "malwarebytes", "security", "Аюулгүй байдал", "Malwarebytes", "Хортой программ устгах",
        &["malwarebytes", "малвэйрбайтс"],
        &["mbam.exe"], None, None, &["Malwarebytes"], false),
    app!(95, "kaspersky", "security", "Аюулгүй байдал", "Kaspersky", "Антивирус",
        &["kaspersky", "касперский", "касперски"],
        &["avpui.exe"], None, None, &["Kaspersky"], false),

    // 10. Хиймэл оюун ухаан (96–100)
    app!(96, "chatgpt", "ai", "Хиймэл оюун ухаан", "ChatGPT", "AI туслах",
        &["chatgpt", "chat gpt", "чатжипити", "чат гпт", "чат жипити"],
        &["ChatGPT.exe"], None, Some("https://chatgpt.com"), &["ChatGPT"], false),
    app!(97, "claude", "ai", "Хиймэл оюун ухаан", "Claude", "AI туслах",
        &["claude desktop", "claude", "клод", "клауд"],
        &["Claude.exe"], None, Some("https://claude.ai"), &["Claude"], false),
    app!(98, "microsoft-copilot", "ai", "Хиймэл оюун ухаан", "Microsoft Copilot", "AI туслах",
        &["microsoft copilot", "copilot", "копайлот"],
        &["Copilot.exe"], Some("ms-copilot:"), Some("https://copilot.microsoft.com"), &["Copilot"], false),
    app!(99, "lm-studio", "ai", "Хиймэл оюун ухаан", "LM Studio", "Офлайн AI",
        &["lm studio", "эл эм студио"],
        &["LM Studio.exe"], None, None, &["LM Studio"], false),
    app!(100, "ollama", "ai", "Хиймэл оюун ухаан", "Ollama", "Локал AI",
        &["ollama", "оллама", "олама"],
        &["ollama app.exe", "ollama.exe"], None, None, &["Ollama"], false),
];

pub fn all_catalog_apps() -> &'static [CatalogApp] {
    APPS_CATALOG
}

pub fn catalog_dtos() -> Vec<CatalogAppDto> {
    APPS_CATALOG.iter().map(CatalogAppDto::from).collect()
}

pub fn find_catalog_app_by_id(id: &str) -> Option<&'static CatalogApp> {
    let needle = id.trim().to_lowercase();
    APPS_CATALOG.iter().find(|a| a.id == needle)
}

/// Match a normalized Mongolian or English utterance/query against all 100 catalog apps.
/// Prefers the longest matching alias so "Visual Studio Code" wins over "Visual Studio"
/// and "Adobe Acrobat Pro" wins over "Adobe Acrobat Reader".
pub fn find_catalog_app(query: &str) -> Option<&'static CatalogApp> {
    let norm = query.trim().to_lowercase();
    if norm.is_empty() {
        return None;
    }
    let mut best: Option<(&'static CatalogApp, usize)> = None;
    for app in APPS_CATALOG {
        if norm == app.id || norm == app.name.to_lowercase() {
            return Some(app);
        }
        for alias in app.aliases {
            if contains_alias(&norm, alias) {
                let score = alias.len();
                if best.map(|(_, s)| score > s).unwrap_or(true) {
                    best = Some((app, score));
                }
            }
        }
    }
    best.map(|(a, _)| a)
}

fn contains_alias(text: &str, alias: &str) -> bool {
    if alias.len() <= 3 {
        // Short aliases like "obs", "vlc", "ppt", "wps", "idm", "c4d" require word boundaries
        text.split(|c: char| !c.is_alphanumeric() && c != '+' && c != '.' && c != '-')
            .any(|tok| tok == alias)
    } else {
        text.contains(alias)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalog_has_exact_100_unique_apps_across_10_categories() {
        assert_eq!(APPS_CATALOG.len(), 100);
        let mut ids = HashSet::new();
        let mut cats = HashSet::new();
        for (idx, app) in APPS_CATALOG.iter().enumerate() {
            assert_eq!(app.num as usize, idx + 1);
            assert!(ids.insert(app.id), "duplicate id: {}", app.id);
            cats.insert(app.category_id);
        }
        assert_eq!(cats.len(), 10);
    }

    #[test]
    fn resolves_mongolian_and_english_aliases_across_all_10_categories() {
        assert_eq!(find_catalog_app("ворд нээ").unwrap().id, "microsoft-word");
        assert_eq!(find_catalog_app("хром нээ").unwrap().id, "google-chrome");
        assert_eq!(find_catalog_app("телеграм нээ").unwrap().id, "telegram");
        assert_eq!(find_catalog_app("фотошоп нээ").unwrap().id, "adobe-photoshop");
        assert_eq!(find_catalog_app("спотифай нээ").unwrap().id, "spotify");
        assert_eq!(find_catalog_app("автокад нээ").unwrap().id, "autocad");
        assert_eq!(find_catalog_app("vs code нээ").unwrap().id, "visual-studio-code");
        assert_eq!(find_catalog_app("visual studio нээ").unwrap().id, "visual-studio");
        assert_eq!(find_catalog_app("винрар нээ").unwrap().id, "winrar");
        assert_eq!(find_catalog_app("касперский нээ").unwrap().id, "kaspersky");
        assert_eq!(find_catalog_app("чатжипити нээ").unwrap().id, "chatgpt");
        assert_eq!(find_catalog_app("оллама нээ").unwrap().id, "ollama");
    }
}


