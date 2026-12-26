# RAINYDIVE v2.4.0

[![Version](https://img.shields.io/badge/version-2.4.0-0f172a?style=flat-square)](https://github.com/ssboroo/Rainydive)
[![License](https://img.shields.io/badge/license-Apache--2.0-2563eb?style=flat-square)](./LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-0ea5e9?style=flat-square)](#windows-суулгагч-exe--msi-бүтээх-ба-release-гаргах)
[![Stack](https://img.shields.io/badge/stack-Tauri%20v2%20%C2%B7%20Rust%20%C2%B7%20React%2019-16a34a?style=flat-square)](#архитектур-ба-хөгжүүлэлт)

**Монгол хэл дээрх офлайн тэргүүн дуут удирдлага, хос тархит ярианы туслах ба ухаалаг Windows десктоп агент** — **RAINY STUDIO**-ийн бүтээл.

Интернет, API түлхүүр, гаднын сервер шаардахгүйгээр **суулгасан даруйдаа монголоор сонсож, монголоор ярьж, компьютер дээрх үйлдлүүдийг гүйцэтгэнэ**. Хүсвэл **Cloud AI API** эсвэл **Офлайн Ollama** холбоод чөлөөт монгол ярилцлага хийж, **Telegram Ботоор** гар утаснаасаа алсаас удирдах боломжтой.

---


## 3 хоногийн үнэгүй туршилт ба Лиценз (`v2.4.0`)

- **3 хоногийн үнэгүй туршилт (72 цаг):** Анх асаахад компьютерын давтагдашгүй техник хангамжийн танигчаар (Windows `MachineGuid` SHA-256) Cloudflare Worker + D1 сервер дээр 72 цагийн туршилт автоматаар эхэлнэ.
- **`RAINY-XXXX-XXXX-XXXX` лицензийн түлхүүр:** Туршилтын үед эсвэл хугацаа дууссаны дараа **«Лиценз оруулах»** хэсэгт түлхүүрээ оруулж идэвхжүүлнэ.
- **Офлайн Ed25519 хамгаалалт:** Баталгаажсан лицензийн токен Windows DPAPI шифрлэлттэй хадгалагдаж, интернэтгүй үед ч 14 хоногийн офлайн хугацаанд хэвийн ажиллана (цаг ухраах хамгаалалттай).
- **Лиценз авах болон дэмжлэг:** RAINY STUDIO — `business@rainy.studio` · `90220101`

## Гол боломжууд (`v2.4.0`)

| Чиглэл | Тайлбар |
| :--- | :--- |
| **Офлайн монгол яриа таних (STT)** | Суулгагчид бэлэн багтсан монгол хэл дээр тусгайлан сургасан Whisper загвар (**`Blgn94/whisper-small-mn-v3`**, GGML Q5_0, ~167 MB). Сонголтоор **`orgilj/moonshine-mn`** int8 ONNX хөдөлгүүр (`ort`, Python runtime шаардахгүй). WASAPI **Silero VAD** (байхгүй бол RMS нөөц), **400 мс pre-roll**, 48 kHz → 16 kHz anti-aliased хөрвүүлэлт, DC-offset арилгах ба дууны түвшин автоматаар тэгшитгэх системтэй. |
| **RAINY Хоолой (Офлайн монгол TTS)** | **100% офлайн ONNX монгол дуут хөдөлгүүр** — нийт **6 монгол хоолой** (3 эмэгтэй, 3 эрэгтэй). Шуурхай хоолой (`RAINY Хоолой 1`, ~135 мс) суулгагчтай хамт бэлэн орсон бөгөөд Тохиргооноос үлдсэн бүх 6 хоолойг 1 товшилтоор татаж сонгоно. Нөөцөөр Edge Neural болон Windows SAPI5 дэмжинэ. |
| **100+ Программ ба Бүх Үйлдлийн Удирдлага** | 10 ангиллын **100 үндсэн программ** (Оффис, Хөтөч, Харилцаа, Дизайн, Видео/Аудио, 3D/CAD, Хөгжүүлэлт, Систем, Аюулгүй байдал, AI) + Start Menu сканнераар дурын суулгасан программыг 5 шатлалаар нээх/шилжих/хаах, бүх нийтийн 34 товчны хослол (`Ctrl+C/V/S/Z/T/W`, медиа, хурал, IDE, дэлгэц авах, гүйлгэх), өдөр тутмын команд (**YouTube/дуу тавих**, **шууд цаг агаар**, **имэйл бэлдэх**, **цаг/огноо**, вэб сайтууд) болон **«100+ Программ»** UI лавлах. |
| **Тархигүйгээр офлайн компьютер удирдлага** | Ямар ч API түлхүүр эсвэл интернетгүйгээр шууд ажиллана (<10 мс): Тооны машин нээгээд бодох (тоо болон ярианы монгол тоо, жнь: *«хорин тав дээр далан тавыг нэм»*), Тэмдэглэл нээгээд бичих/хадгалах, Google/YouTube хайлт, апп нээх, дуу чангалах/багасгах, цонх зүүн/баруун наах, **олон алхамт командууд** (`... нээгээд ...`, `... тэгээд ...`), Файл шүүлтүүр ба Excel нэгтгэл, **«Миний хоолой»** (Windows DPAPI шифрлэлттэй). |
| **RAINY Ярилцах горим (Dual-Brain Voice Chat)** | Үндсэн картын **«Ярилцах»** горимоор чөлөөт монгол харилцан яриа хийнэ. **Cloud AI API** (OpenAI, Groq, Gemini, Custom — түлхүүрийг Windows DPAPI-аар шифрлэж хадгална) болон **Офлайн Ollama** (`http://127.0.0.1:11434`, суусан загваруудыг автоматаар илрүүлнэ) хоёуланг нь дэмжинэ. Чиглүүлэлтийн горимууд: `Auto`, `CloudOnly`, `OllamaOnly`. |
| **Telegram Бот алсын удирдлага** | Тохиргоонд `@BotFather` токеноо DPAPI нууцлалтай хадгалаад идэвхжүүлэхэд гар утаснаасаа `/start` илгээж автоматаар эзэмшигчээр холбогдоно. Текст мессежээрээ компьютер дээрээ шууд команд гүйцэтгэж, хариу авна. |
| **RAINY STUDIO дизайн** | **3 цонхны горим:** Frameless frosted-glass үндсэн карт (`380×420`), жижигрүүлсэн доод хар `#111827` capsule pill (`320×60`), болон Тохиргоо/Хэрэгслийн цонх (`960×640`). |
| **Аюулгүй байдал ба Нууцлал** | Windows DPAPI (`CryptProtectData`) шифрлэгдсэн нууцлалын сан, алхмын хязгаар, давталтын хамгаалалт, Dry-Run горим, эрсдэлтэй үйлдлийн зөвшөөрлийн карт, глобал `Ctrl+Alt+Pause` яаралтай зогсоолт, ганц хувь ажиллах хамгаалалт (Named Mutex). |

---

## Офлайн монгол ярианы хөдөлгүүр (STT & TTS)

### 1. Офлайн Whisper STT (`rainydive-speech.exe`)
- Windows суулгагч (`.exe` / `.msi`) нь албан ёсны **`ggml-org/whisper.cpp` `b5907`** хувилбарын `whisper-cli.exe`-г `rainydive-speech.exe` нэрээр, шаардлагатай DLL сангууд болон монгол хэл дээр сургасан **`ggml-whisper-small-mn-q5_0.bin`** (`Blgn94/whisper-small-mn-v3`, Q5_0, ~167 MB) загварын хамт бэлэн багцална.
- **Шууд сонсох горим:** «Сонсох» товч дарсан даруйд бүх монгол яриаг танина (`wake_word_enabled` анхдагчаар `false`, хуучин `v2.0`/`v2.1`/`v2.2.0` суулгалтаас шинэчлэхэд автоматаар шилжинэ). Хүсвэл Тохиргооноос «Рэйни» сэрээх үгийн горимыг асааж болно.
- Хөдөлгүүрийг дараах дарааллаар илрүүлнэ: `RAINYDIVE_SPEECH_BIN` → аппын хажууд → `bin/` → `%LOCALAPPDATA%\RainyStudio\Rainydive\bin\` → `PATH`.
- Сонголт: **Moonshine MN** (`orgilj/moonshine-mn`, Apache-2.0) int8 ONNX encoder/decoder + `mn_bpe.model` (vocab 2003). Экспорт: `python scripts/export-moonshine-mn-onnx.py`. Загвар эсвэл `onnxruntime.dll` байхгүй бол Whisper руу шилжинэ.
- Микрофоны яриа илрүүлэлт: **Silero VAD** (`silero_vad.onnx`, 16 kHz). Загвар эсвэл ONNX Runtime байхгүй бол хуучин RMS (`>= 0.012`) руу автоматаар буцна.

### 2. RAINY Хоолой (Офлайн ONNX TTS)
- `ort` (`load-dynamic`, `onnxruntime.dll` v1.22.0) дээр суурилсан 100% офлайн монгол дуут нийлэгжүүлэлт.
- **6 монгол хоолой:** `RAINY Хоолой 1 (Шуурхай · Эмэгтэй)` … `RAINY Хоолой 6 (Эрэгтэй)`.
- Суулгагчид `RAINY Хоолой 1` шууд багтсан; Тохиргоо → **RAINY Хоолой** хэсгээс бүх 6 хоолойг нэг товшилтоор татаж ашиглана.

---

## Архитектур ба Хөгжүүлэлт

Төслийн бүтэц (дэлгэрэнгүйг [ARCHITECTURE.md](./ARCHITECTURE.md)-ээс үзнэ үү):

```text
Rainydive/
├── crates/
│   ├── rainydive-core/      # Монгол intent parser, Whisper STT, Dual-Brain Chat, Telegram, DPAPI/PersonalStore, Excel/Files
│   └── rainydive-windows/   # WASAPI микрофон (VAD + 400ms pre-roll + gain), RAINY Хоолой ONNX TTS, UIA, VK Calculator, Window snap
├── src-tauri/               # Tauri v2 backend, IPC командууд, hybrid voice/chat pipeline, tray & shortcuts
├── src/                     # React 19 + TypeScript + Tailwind CSS (Үндсэн карт, Капсул, Тохиргоо & Хэрэгсэл)
├── scripts/                 # build-mongolian-whisper-ggml.py (zero-PyTorch GGML хөрвүүлэгч), sidecar & ONNX татагч
└── .github/workflows/       # v2-release.yml — Windows .exe (NSIS) & .msi (WiX) автомат бүтээлт
```

### Локал шалгалт ба тестүүд

```bash
# Фронтенд төрөл шалгах ба build хийх
npm ci
npm run typecheck && npm run build

# Бүх Rust crate-уудын тест ба clippy шалгалт
cargo test --workspace --locked
cargo clippy --workspace --all-targets -- -D warnings
```

---

## Windows суулгагч (.exe / .msi) бүтээх ба Release гаргах

RAINY STUDIO брэндтэй `icon.ico` болон PNG дүрсүүдийг `src-tauri/build.rs` нь build бүрийн өмнө автоматаар үүсгэнэ.

### Локал Windows компьютер дээр

```powershell
npm ci
npm run build
npx @tauri-apps/cli@latest build --bundles nsis,msi
```

Суулгагчид `target/release/bundle/nsis/*.exe` (NSIS) болон `target/release/bundle/msi/*.msi` (WiX) хавтсанд үүснэ.

### GitHub Actions-аар автомат бүтээх (`.github/workflows/v2-release.yml`)

- **Workflow Dispatch:** GitHub → **Actions** → **Rainydive v2 Windows Release** → **Run workflow** (`release_tag`, жнь: `v2.4.0`) сонгоход:
  1. `whisper.cpp b5907` Windows sidecar + `onnxruntime.dll` + `RAINY Хоолой` загваруудыг татаж шалгана.
  2. `Blgn94/whisper-small-mn-v3` загварыг `scripts/build-mongolian-whisper-ggml.py`-ээр GGML Q5_0 болгон хөрвүүлж багцална.
  3. Windows `.exe` (NSIS), `.msi` (WiX) суулгагчид болон `SHA256SUMS.txt` файлыг бүтээж artifact болгон хадгална.
  4. `release_tag` өгсөн бол тухайн tag-ийн GitHub Release-ийг үүсгэж (эсвэл шинэчилж) суулгагчдыг нийтэлнэ. `agent.rainy.studio` татах товч энэ хамгийн сүүлийн release-ийг авна.
- **Tag Release:** `git tag v2.4.0 && git push origin v2.4.0` хийхэд GitHub Release дээр автоматаар нийтэлнэ.

---

## Лиценз ба Холбоо барих

- **Лиценз:** [Apache License 2.0](./LICENSE) — Copyright © 2026 **RAINY STUDIO**
- **Брэнд:** RAINY STUDIO
- **Имэйл:** business@rainy.studio
- **Утас:** 90220101
