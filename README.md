# RAINYDIVE v2

[Tauri тохиргоо](src-tauri/tauri.conf.json) болон [package.json](package.json)-д хувилбар нь **2.0.0-alpha.1**. Release tag нь тусдаа нэршилтэй байж болно.

## Хөгжүүлэлтийн шалгалт

`npm ci`, `npm run typecheck`, `npm run build` дарааллаар веб интерфэйсийг шалгана. Windows дээр Rust болон Tauri-ийн хамаарлуудтай орчинд `cargo test --workspace --locked`, дараа нь `cargo check --workspace --locked` ажиллуулна.

`cargo test` ажиллахад `src-tauri/build.rs` нь дутуу PNG болон Windows ICO дүрсийг автоматаар үүсгэнэ. Тестэд Whisper загвар татах шаардлагагүй.

## Windows-д зориулсан офлайн Whisper багц

[Багц үүсгэх дарааллыг](.github/workflows/v2-release.yml) Windows x64 дээр давтахдаа төслийн үндсэн хавтаснаас PowerShell 7, Python 3.11 ашиглана. Багцыг бэлтгэх үед интернет хэрэгтэй.

```powershell
pwsh -File scripts/fetch-whisper-sidecar.ps1
if ($LASTEXITCODE) { throw "Whisper татаж чадсангүй" }
python -m pip install numpy==2.4.6 safetensors==0.8.0
if ($LASTEXITCODE) { throw "Python сангуудыг суулгаж чадсангүй" }
$bundle = "src-tauri/sidecar-bundle"
python scripts/build-mongolian-whisper-ggml.py `
  --repo Blgn94/whisper-small-mn-v3 `
  --out "$bundle/models/ggml-whisper-small-mn-q5_0.bin" `
  --quantize-bin "$bundle/tools/whisper-quantize.exe" `
  --quantize-type q5_0 `
  --verify-cli "$bundle/bin/rainydive-speech.exe"
if ($LASTEXITCODE) { throw "Whisper загварын шалгалт амжилтгүй" }
```

`--verify-cli` нь үүссэн загварыг ачаалж, 16 кГц-ийн нэг секунд чимээгүй WAV файлыг `mn` хэлээр боловсруулж шалгана. Бодит яриа таних чанар болон микрофоноос команд гүйцэтгэх ажиллагааг тусад нь туршина.

[Tauri-ийн багцын тохиргоо](src-tauri/tauri.release.conf.json) нь `bin/`, `models/`, `tts/` хавтсыг суулгагчид оруулна. `tools/` зөвхөн багц бэлтгэхэд хэрэглэгдэнэ. Програмын `2.0.0-alpha.1` хувилбарыг WiX-д `2.0.0.1` гэж тохируулсан тул хувилбар ахиулахдаа хамт шинэчилнэ.

## Үндсэн хэсгүүд

**Монгол хэл дээрх офлайн тэргүүн дуут удирдлага ба ухаалаг десктоп туслах** (Tauri v2 · Rust · React 19 · Tailwind CSS).

- **Гурван цонхны горим:**
  - **Үндсэн карт (`380×420`):** Гэрэлт царцсан шилэн минимал дуут карт, долгион, команд оруулах талбар ба 3 товчлуурын док.
  - **Рэйни капсул (`320×60`):** Жижигрүүлсэн хар `#111827` хөвөгч капсул.
  - **Тохиргоо ба Хэрэгслүүд (`960×640`):** Зөвхөн Тохиргоо (⚙️) дарахад томорч нээгдэх цэвэрхэн RAINY STUDIO гэрэлт интерфэйс.
- **Офлайн тэргүүн:** Кирилл болон латин монгол команд задлах, дууны түвшин шинжлэх, хөрвүүлсэн бичвэрээс «Рэйни» сэрээх үгийг шүүх кодтой.
- **Ухаалаг Агент:** Алхмын хязгаар, давталтын хамгаалалт, Dry-Run горим, Зөвшөөрлийн карт, бүтэцлэгдсэн Журнал, глобал `Ctrl+Alt+Pause` яаралтай зогсоолт.
- **Аюулгүй нууцлал:** Windows DPAPI (`CryptProtectData`) шифрлэгдсэн API түлхүүрийн сан ба `speaker.json`, ганц хувь ажиллах хамгаалалт (Named Mutex).

## Холбоо барих

- **Брэнд:** RAINY STUDIO
- **Имэйл:** business@rainy.studio
- **Утас:** 90220101

Дэлгэрэнгүй архитектурыг [ARCHITECTURE.md](./ARCHITECTURE.md)-ээс уншина уу.
