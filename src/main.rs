mod intent;
use calamine::{open_workbook_auto, Data, Reader};
use intent::Task;
use rust_xlsxwriter::Workbook;
use std::{env, fs, io::{self, Write}, path::{Path, PathBuf}, process::Command};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn inputs(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut files = vec![];
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if entry.file_type()?.is_file() && !name.starts_with("~$") &&
            !name.starts_with("rainydive-") && (name.ends_with(".xlsx") || name.ends_with(".xls")) {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

fn merge(files: &[PathBuf], output: &Path) -> Result<u32> {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    sheet.set_name("Нэгдсэн")?;
    sheet.write_string(0, 0, "Эх файл")?;
    let mut next = 1u32;
    let mut header: Option<Vec<Data>> = None;
    let mut counts = vec![];
    for path in files {
        let name = path.file_name().ok_or("Файлын нэр алга")?.to_string_lossy();
        let mut source = open_workbook_auto(path)?;
        let range = source.worksheet_range_at(0).ok_or("Хуудас алга")??;
        let mut rows = range.rows();
        let first = rows.next().ok_or("Хоосон хуудас")?;
        if let Some(expected) = &header {
            if expected.as_slice() != first { return Err(format!("{name} файлын багана зөрлөө").into()); }
        } else {
            header = Some(first.to_vec());
            for (i, cell) in first.iter().enumerate() {
                sheet.write_string(0, (i+1).try_into()?, cell.to_string())?;
            }
        }
        let start = next;
        for row in rows.filter(|r| r.iter().any(|c| *c != Data::Empty)) {
            sheet.write_string(next, 0, name.as_ref())?;
            for (i, cell) in row.iter().enumerate() {
                let col = (i+1).try_into()?;
                match cell {
                    Data::Float(n) => sheet.write_number(next, col, *n)?,
                    Data::Int(n) => sheet.write_number(next, col, *n as f64)?,
                    Data::Bool(b) => sheet.write_boolean(next, col, *b)?,
                    Data::Empty => continue,
                    _ => sheet.write_string(next, col, cell.to_string())?,
                };
            }
            next += 1;
        }
        counts.push((name.into_owned(), next-start));
    }
    if next == 1 { return Err("Өгөгдлийн мөр олдсонгүй".into()); }
    let summary = book.add_worksheet();
    summary.set_name("Тайлан")?;
    summary.write_string(0, 0, "Файл")?.write_string(0, 1, "Мөрийн тоо")?;
    for (i, (name, count)) in counts.iter().enumerate() {
        summary.write_string(i as u32+1, 0, name)?.write_number(i as u32+1, 1, *count)?;
    }
    summary.autofit();
    let bytes = book.save_to_buffer()?;
    let mut file = fs::File::create_new(output)?;
    if let Err(err) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(output);
        return Err(err.into());
    }
    Ok(next-1)
}

fn line() -> Result<String> {
    let mut s = String::new();
    io::stdin().read_line(&mut s)?;
    Ok(s.trim().to_owned())
}

fn main() -> Result<()> {
    println!("RAINYDIVE  |  Монгол командаа бичнэ үү");
    let input = line()?;
    let task = intent::parse(&input, env::var("RAINY_AI").as_deref() == Ok("1"));
    println!("{}", task.label());
    if matches!(task, Task::Stop | Task::Ask) { return Ok(()); }
    let dir = env::var_os("RAINY_DIR").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env::var_os("USERPROFILE").unwrap_or_default()).join("Downloads"));
    let output = dir.join("Rainydive-report.xlsx");
    let mut files = vec![];
    if matches!(task, Task::List | Task::Merge | Task::Folder) {
        println!("{}", dir.display());
        if !dir.is_absolute() || !dir.is_dir() { return Err("RAINY_DIR замыг шалгана уу".into()); }
        if task != Task::Folder {
            files = inputs(&dir)?;
            for f in &files { println!("{}", f.display()); }
            println!("Нийт {} файл", files.len());
            if task == Task::List || files.is_empty() { return Ok(()); }
            println!("Үр дүн → {}. Зөвхөн утгыг хуулна.", output.display());
        }
    }
    println!("Гүйцэтгэх бол ТИЙМ эсвэл tiim гэж бичнэ үү.");
    if !matches!(line()?.to_lowercase().as_str(), "тийм" | "tiim") { return Ok(()); }
    if task == Task::Merge {
        let n = merge(&files, &output)?;
        println!("{n} мөр хадгаллаа.");
    } else {
        let root = PathBuf::from(env::var_os("SystemRoot").ok_or("Windows шаардлагатай")?);
        let mut cmd = match task {
            Task::Folder => Command::new(root.join("explorer.exe")),
            Task::Calculator => Command::new(root.join("System32/calc.exe")),
            Task::Notes => Command::new(root.join("System32/notepad.exe")),
            _ => unreachable!(),
        };
        if task == Task::Folder { cmd.arg(dir); }
        cmd.spawn()?;
        println!("Нээх хүсэлт илгээлээ.");
    }
    Ok(())
}

#[test]
fn round_trip() -> Result<()> {
    let dir = env::temp_dir().join(format!("rainydive-{}", std::process::id()));
    fs::create_dir(&dir)?;
    for name in ["a.xlsx", "б.xlsx"] {
        let mut b = Workbook::new();
        b.add_worksheet().write_string(0,0,"Үнэ")?.write_number(1,0,42)?;
        b.save(dir.join(name))?;
    }
    let out = dir.join("Rainydive-report.xlsx");
    let files = inputs(&dir)?;
    assert_eq!(merge(&files, &out)?, 2);
    assert_eq!(inputs(&dir)?, files);
    assert!(merge(&files, &out).is_err());
    let mut b = open_workbook_auto(&out)?;
    assert_eq!(b.worksheet_range("Нэгдсэн")?.height(), 3);
    assert_eq!(b.worksheet_range("Тайлан")?.height(), 3);
    drop(b);
    fs::remove_dir_all(dir)?;
    Ok(())
}
