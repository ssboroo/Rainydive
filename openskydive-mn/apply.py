"""RAINYDIVE Mongolian distribution, applied only to a clean pinned openSkydive checkout."""
from pathlib import Path
import re,json,sys,subprocess,zipfile
root=Path.cwd()
overlay=Path(__file__).resolve().parent
def edit(p, pairs):
    file=root/p
    original=text=file.read_text(encoding='utf-8')
    for a,b in pairs:
        if a not in text: raise RuntimeError(f'{p}: missing {a!r}')
        text=text.replace(a,b)
    if text!=original:
        note='Modified by RAINYDIVE: Mongolian edition of openSkydive 0.3.2'
        if p.endswith(('.rs','.ts')): text='// '+note+'\n'+text
        if p.endswith('.py'): text='# '+note+'\n'+text
        file.write_text(text,encoding='utf-8')
tx=json.loads((overlay/'mn.json').read_text(encoding='utf-8'))
# Only replace literal user-interface copy. Do not translate protocol fields or user input.
def translated(text):
    for original,value in sorted(tx.items(),key=lambda kv:-len(kv[0])):
        for q in ['"',chr(96)]:
            text=text.replace(q+original+q,q+value+q)
    return text
for file in Path('src').rglob('*.ts'):
    p=file.as_posix()
    old=file.read_text(encoding='utf-8')
    text=translated(old)
    if p=='src/settings/api.ts':
        text=text.replace('export type Language = "auto"','export type Language = "mn" | "auto"')
    if p=='src/settings/settingsView.ts':
        text=text.replace('["auto", "Automatic"],','["auto", "Automatic"],\n  ["mn", "Монгол"],')
    if p=='src/settings/voicePane.ts':
        text=text.replace('dictation : CLOUD_SOURCES[id].label','dictation : deps.zh && id === "openai" ? "GPT Realtime · Дуут удирдлага" : deps.zh && id === "gpt-live" ? "GPT-Live-1.2 · Зөвхөн яриа" : CLOUD_SOURCES[id].label')
    if p=='src/ui/view.ts':
        text=text.replace('label: isLastGuide(state) ? "Done" : "Next",','label: state.uiLocale === "zh-CN" ? (isLastGuide(state) ? "Дуусгах" : "Дараах") : isLastGuide(state) ? "Done" : "Next",')
        text=text.replace('label: confirm.allow, intent:', 'label: state.uiLocale === "zh-CN" && confirm.allow === "Allow" ? "Зөвшөөрөх" : confirm.allow, intent:')
    if p=='src/ui/voice.ts':
        text=text.replace('de: "de-DE",','de: "de-DE",\n  mn: "mn-MN",')
    # Localized distribution: the alternate interface slot is Mongolian. Keep all speech locales.
    if p not in ('src/ui/voice.ts',):
        text=''.join(line if ('export type Language =' in line or '中文（简体）' in line or 'language === "zh-CN"' in line and p!='src/core/uiLocale.ts') else line.replace('"zh-CN"','"mn"') for line in text.splitlines(True))
    if p=='src/core/uiLocale.ts':
        text=text.replace('return language === "mn" ? "mn" : "en";','return language === "en" ? "en" : "mn";').replace('Opening an older profile always starts in English','Default to Mongolian').replace('["Demo", "Загвар','["Туршилт", "Загвар')
    if p=='src/core/overlayState.ts':
        text=text.replace('uiLocale: "en",','uiLocale: "mn",')
    if text!=old: edit(p,[(old,text)])
edit('index.html',[('lang="en"','lang="mn"')])
edit('src-tauri/src/language.rs',[
    ('    German,','    German,\n    #[serde(rename = "mn")]\n    Mongolian,'),
    ('Language::German => "de",','Language::German => "de",\n            Language::Mongolian => "mn",'),
    ('(Language::German, "de"),','(Language::German, "de"),\n            (Language::Mongolian, "mn"),')])
edit('src-tauri/src/settings.rs',[
    ('pub enum UiLanguage {','pub enum UiLanguage {\n    #[serde(rename = "mn")]\n    Mongolian,'),
    ('ui_language: UiLanguage::English,','ui_language: UiLanguage::Mongolian,'),
    ('language: Language::Auto,','language: Language::Mongolian,'),
    ('assert_eq!(settings.ui_language, UiLanguage::English);','assert_eq!(settings.ui_language, UiLanguage::Mongolian);'),
    ('Settings::default().language, Language::Auto','Settings::default().language, Language::Mongolian'),
    ('older.language, Language::Auto','older.language, Language::Mongolian'),
    ('unwrap()["language"], "auto"','unwrap()["language"], "mn"')])
p='src-tauri/src/app.rs'
old=Path(p).read_text(encoding='utf-8')
edit(p,[(old,translated(old).replace('crate::settings::UiLanguage::SimplifiedChinese','crate::settings::UiLanguage::Mongolian'))])
edit('bridge/openskydive_bridge/languages.py',[
    ('    "en": Language(', '    "mn": Language("Mongolian (Cyrillic)", "mn-MN", "Яригч монгол хэлээр ярьж, заримдаа англи програмын нэр хэрэглэдэг. Тооны машин, хавтас, хөтөч, товч, дэлгэц, бичвэр."),\n    "en": Language(')])
edit('bridge/openskydive_bridge/voice_decide.py',[
    ('HOLD = ("停",','HOLD = ("зогс", "түр зогс", "зогсоо", "хүлээ", "түр хүлээ", "боль", "停",'),
    ('_NEGATION = re.compile(r"[不别別勿]', '_NEGATION = re.compile(r"битгий|үгүй|цуцал|бүү|болих|боль|[不别別勿]')])
edit('bridge/openskydive_bridge/gate.py',[
    ('_RISKY_ELSEWHERE = re.compile(\n    r"\\b(?:','_RISKY_ELSEWHERE = re.compile(\n    r"\\b(?:илгээ\\w*|явуул\\w*|устга\\w*|арилга\\w*|төлөх|төлбөр\\w*|төл|худалд\\w*|нийтэл\\w*|шилжүүл\\w*|захиал\\w*|хуваалц\\w*|суулга\\w*|баталгаажуул\\w*|"\n    r"'),
    ('_CONFIRM = re.compile(\n    r"\\b(?:','_CONFIRM = re.compile(\n    r"\\b(?:тийм|батлах|батал|зөвшөөр\\w*|үргэлжлүүл\\w*|')])
for file,check in [('src/core/uiLocale.ts','Тооны машин'),('src/ui/view.ts','Сонсож байна'),('src/settings/settingsView.ts','Интерфэйсийн хэл'),('src/ui/voice.ts','mn-MN')]:
    assert check in Path(file).read_text(encoding='utf-8'),file
print('Mongolian language, speech, labels and safety vocabulary applied')

# Build target covers production sources; exercise the original suites in the pristine source separately.
Path('tsconfig.mn.json').write_text(json.dumps({"extends":"./tsconfig.json","include":["src","vite.config.ts","tests/mn.test.ts"]}))
edit('package.json',[('tsc --noEmit && vite build','tsc -p tsconfig.mn.json --noEmit && vite build')])
Path('tests/mn.test.ts').write_text((overlay/'mn.test.ts').read_text(encoding='utf8'),encoding='utf8')
Path('RAINYDIVE-MN.md').write_text((overlay/'GUIDE.md').read_text(encoding='utf8'),encoding='utf8')
# Archive tracked files, including modified ones, with no CI checkout metadata, dependencies or credentials.
with zipfile.ZipFile(root.parent/'openSkydive-MN-source.zip','w',compression=zipfile.ZIP_DEFLATED) as z:
    for p in subprocess.check_output(['git','ls-files','-z']).decode().split('\0')+['tsconfig.mn.json','tests/mn.test.ts','RAINYDIVE-MN.md']:
        if p and Path(p).is_file(): z.write(p,'openSkydive-MN/'+p)
