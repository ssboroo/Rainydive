import React, { useEffect, useState } from "react";
import {
  CheckCircle2,
  FileSpreadsheet,
  FileText,
  FolderOpen,
  Grid3X3,
  Image as ImageIcon,
  Layers,
} from "lucide-react";
import { bridge } from "../lib/bridge";
import type { ExcelMergeSummary, FileCategory, FileItem } from "../lib/types";

interface ToolsWorkbenchProps {
  onRunCommand: (cmd: string) => Promise<void>;
}

const CATEGORIES: { id: FileCategory; label: string }[] = [
  { id: "all", label: "Бүгд" },
  { id: "excel", label: "Excel" },
  { id: "pdf", label: "PDF" },
  { id: "word", label: "Word" },
  { id: "image", label: "Зураг" },
];

const GRID_CELLS = [
  { id: 1, label: "Дээд зүүн" },
  { id: 2, label: "Дээд дунд" },
  { id: 3, label: "Дээд баруун" },
  { id: 4, label: "Дунд зүүн" },
  { id: 5, label: "Төв" },
  { id: 6, label: "Дунд баруун" },
  { id: 7, label: "Доод зүүн" },
  { id: 8, label: "Доод дунд" },
  { id: 9, label: "Доод баруун" },
];

export const ToolsWorkbench: React.FC<ToolsWorkbenchProps> = ({ onRunCommand }) => {
  const [category, setCategory] = useState<FileCategory>("all");
  const [files, setFiles] = useState<FileItem[]>([]);
  const [selectedCell, setSelectedCell] = useState<number | null>(5);
  const [mergeResult, setMergeResult] = useState<ExcelMergeSummary | null>(null);
  const [merging, setMerging] = useState(false);

  useEffect(() => {
    void bridge.listFiles(null, category).then(setFiles);
  }, [category]);

  const excelFiles = files.filter((f) => ["xlsx", "xls", "csv"].includes(f.extension));

  const handleMerge = async () => {
    setMerging(true);
    try {
      const inputs =
        excelFiles.length > 0
          ? excelFiles.map((f) => f.path)
          : ["2026_01_Борлуулалт.xlsx", "2026_02_Борлуулалт.xlsx", "2026_03_Борлуулалт.xlsx"];
      const res = await bridge.mergeExcelFiles(inputs, "Нэгтгэсэн_тайлан_2026.xlsx");
      setMergeResult(res);
    } finally {
      setMerging(false);
    }
  };

  return (
    <div className="h-full overflow-y-auto px-6 py-5 space-y-4">
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
        {/* Excel Merge & File Filter */}
        <div className="lg:col-span-7 studio-surface rounded-2xl p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <FolderOpen className="w-4 h-4 text-[#1764FF]" />
              <h2 className="text-sm font-semibold text-[#111827]">Файл шүүлтүүр & Excel нэгтгэл</h2>
            </div>
            <div className="flex items-center gap-1">
              {CATEGORIES.map((c) => (
                <button
                  type="button"
                  key={c.id}
                  onClick={() => setCategory(c.id)}
                  className={`px-2.5 py-1 rounded-lg text-[11px] font-medium transition ${
                    category === c.id
                      ? "bg-[#1764FF] text-white"
                      : "bg-[#F5F7FA] text-[#8E8E93] hover:text-[#111827]"
                  }`}
                >
                  {c.label}
                </button>
              ))}
            </div>
          </div>

          <div className="space-y-1.5 max-h-56 overflow-y-auto pr-1">
            {files.map((f) => (
              <div
                key={f.path}
                className="flex items-center justify-between px-3 py-2 rounded-xl bg-[#F5F7FA]/90 border border-[#111827]/[0.06]"
              >
                <div className="flex items-center gap-2.5 min-w-0">
                  {f.extension === "xlsx" ? (
                    <FileSpreadsheet className="w-4 h-4 text-emerald-600 shrink-0" />
                  ) : f.extension === "png" || f.extension === "jpg" ? (
                    <ImageIcon className="w-4 h-4 text-violet-600 shrink-0" />
                  ) : (
                    <FileText className="w-4 h-4 text-[#1764FF] shrink-0" />
                  )}
                  <span className="text-xs font-medium text-[#111827] truncate">{f.name}</span>
                </div>
                <span className="text-[11px] font-mono text-[#8E8E93] shrink-0">
                  {(f.size_bytes / 1024).toFixed(1)} KB
                </span>
              </div>
            ))}
          </div>

          <div className="pt-2 border-t border-[#111827]/[0.07] flex items-center justify-between gap-3">
            <p className="text-[11px] text-[#8E8E93]">
              Ижил гарчигтай Excel хүснэгтүүдийг шинэ файл руу аюулгүй нэгтгэнэ.
            </p>
            <button
              type="button"
              onClick={() => void handleMerge()}
              disabled={merging}
              className="shrink-0 flex items-center gap-1.5 px-4 py-2 rounded-xl text-xs font-semibold bg-[#1764FF] text-white hover:bg-[#1252D6] transition shadow-sm"
            >
              <Layers className="w-3.5 h-3.5" />
              <span>{merging ? "Нэгтгэж байна..." : "Excel нэгтгэх"}</span>
            </button>
          </div>

          {mergeResult && (
            <div className="rounded-xl p-3 bg-emerald-500/10 border border-emerald-500/25 flex items-start gap-2.5">
              <CheckCircle2 className="w-4 h-4 text-emerald-600 shrink-0 mt-0.5" />
              <div className="text-xs text-[#111827]">
                <div className="font-semibold">
                  {mergeResult.files_merged} файл · {mergeResult.total_rows} мөр амжилттай нэгтгэлээ
                </div>
                <div className="text-[11px] text-emerald-700 mt-0.5 font-mono">
                  {mergeResult.output_path}
                </div>
              </div>
            </div>
          )}
        </div>

        {/* Interactive 3x3 Voice Grid */}
        <div className="lg:col-span-5 studio-surface rounded-2xl p-5 flex flex-col justify-between space-y-4">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <Grid3X3 className="w-4 h-4 text-[#1764FF]" />
              <h2 className="text-sm font-semibold text-[#111827]">3×3 Дуут тор</h2>
            </div>
            <span className="text-[11px] text-[#8E8E93]">Тоо хэлж чиглүүлнэ (1–9)</span>
          </div>

          <div className="grid grid-cols-3 gap-2">
            {GRID_CELLS.map((cell) => {
              const active = selectedCell === cell.id;
              return (
                <button
                  type="button"
                  key={cell.id}
                  onClick={() => {
                    setSelectedCell(cell.id);
                    void onRunCommand(`Дэлгэцийн тор ${cell.id}`);
                  }}
                  className={`h-20 rounded-xl border flex flex-col items-center justify-center transition ${
                    active
                      ? "bg-[#1764FF] border-[#1764FF] text-white shadow-[0_8px_20px_-4px_rgba(23,100,255,0.45)]"
                      : "bg-[#F5F7FA] border-[#111827]/[0.07] text-[#111827] hover:border-[#1764FF]/40"
                  }`}
                >
                  <span className="text-lg font-bold font-mono">{cell.id}</span>
                  <span className={`text-[10px] mt-0.5 ${active ? "text-white/85" : "text-[#8E8E93]"}`}>
                    {cell.label}
                  </span>
                </button>
              );
            })}
          </div>

          <p className="text-[11px] text-[#8E8E93]">
            Жишээ нь: «Рэйни, дэлгэцийн тор тав» гэхэд дэлгэцийн төв цэг рүү хулгана очиж дарна.
          </p>
        </div>
      </div>
    </div>
  );
};
