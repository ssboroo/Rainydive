use rainydive::{*, intent::{self, Task}};
use std::{io, env};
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
    let dir = directory();
    let output = dir.join("Rainydive-report.xlsx");
    let mut files = vec![];
    if task.listing() || matches!(task, Task::Merge | Task::Folder) {
        println!("{}", dir.display());
        if !dir.is_absolute() || !dir.is_dir() { return Err("RAINY_DIR замыг шалгана уу".into()); }
        if task != Task::Folder {
            files = documents(&dir, task)?;
            for f in &files { println!("{}", f.display()); }
            println!("Нийт {} файл", files.len());
            if task.listing() || files.is_empty() { return Ok(()); }
            println!("Үр дүн → {}. Зөвхөн утгыг хуулна.", output.display());
        }
    }
    println!("Гүйцэтгэх бол ТИЙМ эсвэл tiim гэж бичнэ үү.");
    if !matches!(line()?.to_lowercase().as_str(), "тийм" | "tiim") { return Ok(()); }
    if task == Task::Merge {
        let n = merge(&files, &output)?;
        println!("{n} мөр хадгаллаа.");
    } else {
        launch(task, &dir)?;
        println!("Нээх хүсэлт илгээлээ.");
    }
    Ok(())
}

