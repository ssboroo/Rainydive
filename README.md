# RAINYDIVE v2

**Монгол хэл дээрх офлайн тэргүүн дуут удирдлага ба ухаалаг десктоп туслах** (Tauri v2 · Rust · React 19 · Tailwind CSS).

- **Гурван цонхны горим:**
  - **Үндсэн карт (`380×420`):** Гэрэлт царцсан шилэн минимал дуут карт, долгион, команд оруулах талбар ба 3 товчлуурын док.
  - **Рэйни капсул (`320×60`):** Жижигрүүлсэн хар `#111827` хөвөгч капсул.
  - **Тохиргоо ба Хэрэгслүүд (`960×640`):** Зөвхөн Тохиргоо (⚙️) дарахад томорч нээгдэх цэвэрхэн RAINY STUDIO гэрэлт интерфэйс.
- **Офлайн тэргүүн:** Кирилл болон латин монгол командууд (<10 мс), Whisper MN офлайн яриа танилт, «Рэйни» сэрээх үг дотоод шүүлт.
- **Ухаалаг Агент:** Алхмын хязгаар, давталтын хамгаалалт, Dry-Run горим, Зөвшөөрлийн карт, бүтэцлэгдсэн Журнал, глобал `Ctrl+Alt+Pause` яаралтай зогсоолт.
- **Аюулгүй нууцлал:** Windows DPAPI (`CryptProtectData`) шифрлэгдсэн API түлхүүрийн сан ба `speaker.json`, ганц хувь ажиллах хамгаалалт (Named Mutex).

## Холбоо барих

- **Брэнд:** RAINY STUDIO
- **Имэйл:** business@rainy.studio
- **Утас:** 90220101

Дэлгэрэнгүй архитектурыг [ARCHITECTURE.md](./ARCHITECTURE.md)-ээс уншина уу.

## Windows суулгагч (.exe / .msi) бүтээх ба Release гаргах

RAINY STUDIO брэндтэй `icon.ico` болон PNG дүрсүүдийг `src-tauri/build.rs` нь build бүрийн өмнө автоматаар үүсгэдэг тул гараар бэлдэх шаардлагагүй.

**Локал Windows компьютер дээр:**

```powershell
npm ci
npm run build
npx @tauri-apps/cli@latest build --bundles nsis,msi
```

Суулгагчид `target/release/bundle/nsis/*.exe` (NSIS, зөвхөн тухайн хэрэглэгчид суулгана) болон `target/release/bundle/msi/*.msi` (WiX) хавтсанд үүснэ.

**GitHub Actions-аар Release гаргах:**

- Tag үүсгэж push хийх: `git tag v2.0.0-alpha.1 && git push origin v2.0.0-alpha.1` — `v2-release` workflow нь Windows `.exe` болон `.msi` суулгагчийг бүтээж, `SHA256SUMS.txt`-ийн хамт GitHub Release-д нийтэлнэ.
- Эсвэл GitHub → Actions → **Rainydive v2 Windows Release** → **Run workflow** (`workflow_dispatch`) сонгоход суулгагчид Release үүсгэлгүйгээр workflow artifact болж хадгалагдана.
