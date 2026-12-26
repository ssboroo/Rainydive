# Rainydive v2 — Архитектур (Architecture)

**Rainydive v2** нь Монгол хэл дээрх офлайн тэргүүн (offline-first) дуут удирдлага болон ухаалаг десктоп агентын шинэ үеийн архитектур юм.

## 1. Технологийн суурь (Stack)

- **Десктоп бүрхүүл:** Tauri v2 (`src-tauri`)
- **Цөм хөдөлгүүр:** Rust Workspace (`rust-version = "1.88"`, түгжигдсэн `Cargo.lock`)
  - `crates/rainydive-core` — Платформоос үл хамаарах цэвэр цөм (Монгол команд задлагч, Excel нэгтгэгч, Ухаалаг Агент, DPAPI нууцлалын сан, Cloud клиент, Хувийн тохиргоо)
  - `crates/rainydive-windows` — Windows-ийн native удирдлага (Single-instance named mutex, `Ctrl+Alt+Pause` глобал яаралтай зогсоох товч, `SendInput` монгол диктовка/хулгана, цонх удирдлага, 3×3 дуут тор, Silero/RMS VAD, Moonshine ONNX STT, RAINY Хоолой TTS)
  - `src-tauri` — Tauri v2 комманд ба real-time event гүүр (`rainydive://state`, `rainydive://audio-level`, `rainydive://journal`)
- **Интерфэйс:** React 19 + TypeScript + Vite + Tailwind CSS + Lucide Icons

## 2. Аюулгүй байдлын загвар (Safety Model)

1. **Офлайн тэргүүн чиглүүлэгч (Offline-First Router):** Тодорхой монгол командууд (Тооны машин, Notepad, Excel нэгтгэх, файл жагсаах, 3×3 тор, диктовка) < 10 мс-д ямар ч сүлжээгүйгээр дотооддоо гүйцэтгэгдэнэ. Офлайн горимд `CloudClient` бүх гадаад хүсэлтийг хатуу хориглоно.
2. **Яаралтай зогсоолт (Emergency Stop):** `EmergencyStop` нь `AtomicBool` + `AtomicU64` generation тоолууртай. Глобал `Ctrl+Alt+Pause` эсвэл дээд самбарын улаан товч дарахад идэвхтэй `CancelToken` бүр шууд цуцлагдах ба дараагийн даалгаварт `reset()` хийсэн ч хуучин токен хэзээ ч буцаж асахгүй.
3. **Агентын хамгаалалтын хашлага (Safety Rails):**
   - Алхмын дээд хязгаар (анхдагч 12)
   - Давталт илрүүлэгч (ижил гарын үсэгтэй алхам давтагдахыг зогсооно)
   - Хугацааны хязгаар (timeout)
   - **Dry-Run горим**
   - Эрсдэлийн ангилагч (устгах, илгээх, төлбөр, унтраах үйлдэлд заавал **Зөвшөөрлийн карт**)
   - **Prompt-Injection шүүлтүүр** (`sanitize_untrusted_screen_text`)
4. **Нууцлал ба Шифрлэлт:** API түлхүүрүүд болон `speaker.json` хоолойн профайл Windows дээр **DPAPI (`CryptProtectData` / `CryptUnprotectData`)**-аар шифрлэгдэнэ. Журналд нууц түлхүүр, түүхий аудио, дэлгэцийн зураг хэзээ ч бичигдэхгүй.

## 3. Хөгжүүлэх ба шалгах (Build & Test)

```bash
# Frontend
npm ci
npm run typecheck
npm run build

# Rust Workspace (Linux & Windows)
cargo test --workspace --locked

# Tauri Dev
npm run tauri dev
```
