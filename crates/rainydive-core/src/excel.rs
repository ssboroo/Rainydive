use std::fs;
use std::path::{Path, PathBuf};

use calamine::{open_workbook_auto, Data, Reader};
use rust_xlsxwriter::Workbook;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ExcelError {
    #[error("Оролтын Excel файл олдсонгүй")]
    NoInputFiles,
    #[error("Гаралтын файл аль хэдийн байна (дарж бичихгүй): {0}")]
    OutputAlreadyExists(String),
    #[error("Баганын гарчиг таарсангүй ({file}): хүлээгдсэн {expected:?}, олдсон {found:?}")]
    HeaderMismatch {
        file: String,
        expected: Vec<String>,
        found: Vec<String>,
    },
    #[error("Excel файл уншихад алдаа гарлаа ({file}): {message}")]
    ReadFailed { file: String, message: String },
    #[error("Excel файл бичихэд алдаа гарлаа: {0}")]
    WriteFailed(String),
    #[error("Хоосон хүснэгт байна: {0}")]
    EmptyWorkbook(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExcelInspectSummary {
    pub path: String,
    pub sheet_name: String,
    pub headers: Vec<String>,
    pub row_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExcelMergeSummary {
    pub output_path: String,
    pub input_files: Vec<String>,
    pub headers: Vec<String>,
    pub total_rows: usize,
    pub files_merged: usize,
}

fn cell_to_string(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::String(s) => s.trim().to_string(),
        Data::Float(f) => {
            if f.fract() == 0.0 {
                format!("{:.0}", f)
            } else {
                f.to_string()
            }
        }
        Data::Int(i) => i.to_string(),
        Data::Bool(b) => b.to_string(),
        Data::Error(e) => format!("{:?}", e),
        Data::DateTime(dt) => dt.to_string(),
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
    }
}

/// Inspect the first worksheet of an Excel file and return headers + data row count.
pub fn inspect_excel(path: &Path) -> Result<ExcelInspectSummary, ExcelError> {
    let mut wb = open_workbook_auto(path).map_err(|e| ExcelError::ReadFailed {
        file: path.display().to_string(),
        message: e.to_string(),
    })?;

    let sheet_name = wb
        .sheet_names()
        .first()
        .cloned()
        .ok_or_else(|| ExcelError::EmptyWorkbook(path.display().to_string()))?;

    let range = wb
        .worksheet_range(&sheet_name)
        .map_err(|e| ExcelError::ReadFailed {
            file: path.display().to_string(),
            message: e.to_string(),
        })?;

    let mut rows = range.rows();
    let header_row = rows
        .next()
        .ok_or_else(|| ExcelError::EmptyWorkbook(path.display().to_string()))?;

    let headers: Vec<String> = header_row.iter().map(cell_to_string).collect();
    let row_count = rows
        .filter(|r| r.iter().any(|c| !matches!(c, Data::Empty)))
        .count();

    Ok(ExcelInspectSummary {
        path: path.display().to_string(),
        sheet_name,
        headers,
        row_count,
    })
}

/// Merge multiple Excel files into a new .xlsx file.
///
/// Safety guarantees:
/// - Validates identical column headers across all input files.
/// - Never overwrites an existing output file.
/// - Removes any partial output file if writing fails.
pub fn merge_excel_files(
    inputs: &[PathBuf],
    output_path: &Path,
) -> Result<ExcelMergeSummary, ExcelError> {
    if inputs.is_empty() {
        return Err(ExcelError::NoInputFiles);
    }
    if output_path.exists() {
        return Err(ExcelError::OutputAlreadyExists(
            output_path.display().to_string(),
        ));
    }

    let mut expected_headers: Option<Vec<String>> = None;
    let mut merged_rows: Vec<Vec<String>> = Vec::new();
    let mut input_names = Vec::with_capacity(inputs.len());

    for input in inputs {
        let mut wb = open_workbook_auto(input).map_err(|e| ExcelError::ReadFailed {
            file: input.display().to_string(),
            message: e.to_string(),
        })?;

        let sheet_name = wb
            .sheet_names()
            .first()
            .cloned()
            .ok_or_else(|| ExcelError::EmptyWorkbook(input.display().to_string()))?;

        let range = wb
            .worksheet_range(&sheet_name)
            .map_err(|e| ExcelError::ReadFailed {
                file: input.display().to_string(),
                message: e.to_string(),
            })?;

        let mut rows = range.rows();
        let header_row = rows
            .next()
            .ok_or_else(|| ExcelError::EmptyWorkbook(input.display().to_string()))?;
        let headers: Vec<String> = header_row.iter().map(cell_to_string).collect();

        if let Some(ref exp) = expected_headers {
            if exp != &headers {
                return Err(ExcelError::HeaderMismatch {
                    file: input.display().to_string(),
                    expected: exp.clone(),
                    found: headers,
                });
            }
        } else {
            expected_headers = Some(headers);
        }

        for row in rows {
            if row.iter().all(|c| matches!(c, Data::Empty)) {
                continue;
            }
            merged_rows.push(row.iter().map(cell_to_string).collect());
        }
        input_names.push(input.display().to_string());
    }

    let headers = expected_headers.ok_or(ExcelError::NoInputFiles)?;

    let write_result = (|| -> Result<(), ExcelError> {
        let mut workbook = Workbook::new();
        let sheet = workbook.add_worksheet();
        sheet
            .set_name("Нэгтгэсэн")
            .map_err(|e| ExcelError::WriteFailed(e.to_string()))?;

        for (col, header) in headers.iter().enumerate() {
            sheet
                .write_string(0, col as u16, header)
                .map_err(|e| ExcelError::WriteFailed(e.to_string()))?;
        }

        for (row_idx, row) in merged_rows.iter().enumerate() {
            for (col_idx, val) in row.iter().enumerate() {
                sheet
                    .write_string((row_idx + 1) as u32, col_idx as u16, val)
                    .map_err(|e| ExcelError::WriteFailed(e.to_string()))?;
            }
        }

        workbook
            .save(output_path)
            .map_err(|e| ExcelError::WriteFailed(e.to_string()))?;
        Ok(())
    })();

    if let Err(err) = write_result {
        let _ = fs::remove_file(output_path);
        return Err(err);
    }

    Ok(ExcelMergeSummary {
        output_path: output_path.display().to_string(),
        input_files: input_names,
        headers,
        total_rows: merged_rows.len(),
        files_merged: inputs.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn make_xlsx(path: &Path, headers: &[&str], rows: &[&[&str]]) {
        let mut wb = Workbook::new();
        let sheet = wb.add_worksheet();
        for (c, h) in headers.iter().enumerate() {
            sheet.write_string(0, c as u16, *h).unwrap();
        }
        for (r, row) in rows.iter().enumerate() {
            for (c, val) in row.iter().enumerate() {
                sheet.write_string((r + 1) as u32, c as u16, *val).unwrap();
            }
        }
        wb.save(path).unwrap();
    }

    #[test]
    fn merges_matching_excel_files_and_refuses_overwrite() {
        let dir = tempdir().unwrap();
        let f1 = dir.path().join("jan.xlsx");
        let f2 = dir.path().join("feb.xlsx");
        let out = dir.path().join("merged.xlsx");

        make_xlsx(&f1, &["Нэр", "Дүн"], &[&["Болд", "1200"], &["Сараа", "2500"]]);
        make_xlsx(&f2, &["Нэр", "Дүн"], &[&["Тулга", "3100"]]);

        let summary = merge_excel_files(&[f1.clone(), f2.clone()], &out).unwrap();
        assert_eq!(summary.files_merged, 2);
        assert_eq!(summary.total_rows, 3);
        assert_eq!(summary.headers, vec!["Нэр", "Дүн"]);

        let inspected = inspect_excel(&out).unwrap();
        assert_eq!(inspected.row_count, 3);

        let err = merge_excel_files(&[f1, f2], &out).unwrap_err();
        assert!(matches!(err, ExcelError::OutputAlreadyExists(_)));
    }

    #[test]
    fn rejects_mismatched_headers() {
        let dir = tempdir().unwrap();
        let f1 = dir.path().join("a.xlsx");
        let f2 = dir.path().join("b.xlsx");
        let out = dir.path().join("out.xlsx");

        make_xlsx(&f1, &["Нэр", "Дүн"], &[&["А", "1"]]);
        make_xlsx(&f2, &["Нэр", "Огноо"], &[&["Б", "2026"]]);

        let err = merge_excel_files(&[f1, f2], &out).unwrap_err();
        assert!(matches!(err, ExcelError::HeaderMismatch { .. }));
        assert!(!out.exists());
    }
}
