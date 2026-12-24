# Rainydive 0.3 · Монгол командын туршилтын хувилбар

Windows 10/11 дээр rainydive.exe цонх нээнэ. Командаа бичээд Enter дарна. Үйлдлийг шалгаж Гүйцэтгэх товч дарна. Esc нь хүлээгдэж буй сонголтыг цэвэрлэнэ. Эхэлсэн ажлыг зогсоохгүй. Терминалд rainydive-cli.exe ашиглана.

## Ажиллуулах

Rust stable, MSVC build tools суулгасан PowerShell дээр төслийн үндсэн хавтаснаас ажиллуулна.

```powershell
cargo test
cargo build --release
$env:RAINY_DIR = "$env:USERPROFILE\Downloads"
.\target\release\rainydive.exe
```

Командын жишээ

- Татсан хавтсаа нээ
- exel file-uudaa haruul
- Downloads доторх Excel файлуудыг нэгтгээд тайлан гарга
- toony mashinaa neegeed ug
- Notepad нээ

Хавтсыг RAINY_DIR-ээр сонгоно. Команд доторх замаар солихгүй. Анхны утга нь хэрэглэгчийн Downloads. Туршихдаа тусдаа хавтаст итгэлтэй файлуудын хуулбарыг хийнэ.

## Excel

Сонгосон хавтасны дээд түвшний .xls, .xlsx файлын эхний хуудасны эхний өгөгдөлтэй мөрийг гарчиг гэж үзнэ. Баганууд ижил дараалалтай байх ёстой. Эх файлын нэрийг мөр бүрд нэмнэ. Тайлан хуудсанд файл бүрийн хоосон бус өгөгдлийн мөрийн тоог гаргана. Томьёоны хадгалагдсан утгыг ашиглана. Загвар, макро, огнооны формат болон томьёог хадгалахгүй. Rainydive- болон ~$ угтвартай файлуудыг алгасна. Rainydive-report.xlsx байвал давхар бичихгүй.

## Нэмэлт AI

Үндсэн танилт нь дүрмээр ажиллана. [llama.cpp](https://github.com/ggml-org/llama.cpp)-ийн llama-server болон өөрийн сонгосон олон хэлтэй GGUF instruct загварыг тусад нь суулгана. Thinking горимгүй, богино ID буцаах загвар тохиромжтой.

```powershell
llama-server -m .\model.gguf --alias local --host 127.0.0.1 --port 8080
```

Өөр PowerShell цонхонд

```powershell
$env:RAINY_AI = "1"
.\target\release\rainydive.exe
```

Танигдаагүй командын текстийг зөвхөн энэ горимд localhost серверт илгээнэ. Итгэлтэй сервер ашиглаарай. Файлын агуулгыг загварт өгөхгүй. Загвараас зөвхөн жагсаалтад буй үйлдлийн ID авна. Холболт эсвэл формат алдагдвал тодруулга хүсээд гарна. Монгол хэлний бодит нарийвчлал сонгосон загвараас хамаарна.

[Calamine](https://github.com/tafia/calamine) · [rust_xlsxwriter](https://github.com/jmcnamara/rust_xlsxwriter) · [ureq](https://github.com/algesten/ureq) · [serde_json](https://github.com/serde-rs/json)
