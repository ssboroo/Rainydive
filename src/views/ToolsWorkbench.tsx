import React, { useCallback, useEffect, useState } from "react";
import {
  AlertCircle,
  CheckCircle2,
  FileSpreadsheet,
  FileText,
  FolderOpen,
  Grid3X3,
  Image as ImageIcon,
  Layers,
  RefreshCw,
} from "lucide-react";
import { bridge } from "../lib/bridge";
import type { ExcelMergeSummary, FileCategory, FileItem, UserFolders } from "../lib/types";

interface ToolsWorkbenchProps {
  onRunCommand: (cmd: string) => Promise<string>;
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
  const [running, setRunning] = useState(false);
  const [feedback, setFeedback] = useState("");
  const [folders, setFolders] = useState<UserFolders | null>(null);
  const [currentFolder, setCurrentFolder] = useState<string>("");
  const [folderInput, setFolderInput] = useState<string>("");
  const [category, setCategory] = useState<FileCategory>("all");
  const [files, setFiles] = useState<FileItem[]>([]);
  const [listError, setListError] = useState<string | null>(null);
  const [selectedCell, setSelectedCell] = useState<number | null>(5);
  const [mergeResult, setMergeResult] = useState<ExcelMergeSummary | null>(null);
  const [mergeError, setMergeError] = useState<string | null>(null);
  const [merging, setMerging] = useState(false);

  const loadFiles = useCallback(async (folder: string | null, cat: FileCategory) => {
    setListError(null);
    try {
      const items = await bridge.listFiles(folder && folder.trim() ? folder.trim() : null, cat);
      setFiles(items);
    } catch (err) {
      setFiles([]);
      setListError(String(err));
    }
  }, []);

  useEffect(() => {
    void bridge.getUserFolders().then((f) => {
      setFolders(f);
      setCurrentFolder(f.documents);
      setFolderInput(f.documents);
      void loadFiles(f.documents, "all");
    });
  }, [loadFiles]);

  useEffect(() => {
    if (!currentFolder) return;
    void loadFiles(currentFolder, category);
  }, [currentFolder, category, loadFiles]);

  const excelFiles = files.filter((f) => ["xlsx", "xls"].includes(f.extension.toLowerCase()));
  const showMergeBar = category === "all" || category === "excel" || excelFiles.length > 0;
  const canMerge = excelFiles.length >= 2 && !merging;

  const handleOpenFolder = (path: string) => {
    const trimmed = path.trim();
    if (!trimmed) return;
    setMergeResult(null);
    setMergeError(null);
    setCurrentFolder(trimmed);
    setFolderInput(trimmed);
  };

  const handleMerge = async () => {
    if (excelFiles.length < 2) {
      setMergeError("Энэ хавтсанд нэгтгэх .xlsx файл олдсонгүй (дор хаяж 2 Excel файл хэрэгтэй).");
      return;
    }
    setMerging(true);
    setMergeError(null);
    setMergeResult(null);
    try {
      const sep = currentFolder.includes("\\") ? "\\" : "/";
      const base = currentFolder.replace(/[\\/]+$/, "");
      const outPath = `${base}${sep}Нэгтгэсэн_тайлан_2026.xlsx`;
      const inputs = excelFiles.map((f) => f.path);
      const summary = await bridge.mergeExcelFiles(inputs, outPath);
      setMergeResult(summary);
      await loadFiles(currentFolder, category);
    } catch (err) {
      setMergeError(`Excel нэгтгэхэд алдаа гарлаа: ${String(err)}`);
    } finally {
      setMerging(false);
    }
  };

  return (
    <div className="h-full overflow-y-auto px-6 py-5 space-y-4">
      <section className="studio-surface p-4 rounded-2xl space-y-2">
        <h2 className="text-sm font-semibold">Энгийн командууд</h2>
        <p className="text-xs text-gray-600">Командаа хэлэх эсвэл товчийг дарж ажиллуулна уу.</p>
        <div className="grid grid-cols-2 lg:grid-cols-4 gap-2">
          {["Word нээ", "Excel нээ", "PowerPoint нээ", "YouTube нээ",
            "Chrome нээ", "Gmail нээ", "Google нээ", "Facebook нээ",
            "Баримт хай", "PDF файл хай", "Word файл хай", "Excel файл хай",
            "Зураг хай", "Татсан хавтас нээ", "Баримтын хавтас нээ", "Ширээний хавтас нээ",
            "Тооны машин нээ", "Тэмдэглэл нээ", "Зургийн самбар нээ", "Файл хөтөч нээ",
            "Таск менежер нээ", "Дуу чангал", "Дуу багасга", "Дуу хаах горим соль"].map(label => (
            <button key={label} type="button" disabled={running}
              className="rounded-xl bg-blue-50 text-blue-800 hover:bg-blue-100 px-2 py-3 text-xs"
              onClick={async () => {
                setRunning(true);
                try { setFeedback((await onRunCommand(label)) || ""); }
                catch (error) { setFeedback(String(error)); }
                finally { setRunning(false); }
              }}>{label}</button>
          ))}
        </div>
        <p role="status" className="text-xs">{feedback}</p>
      </section>
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
        {/* File Filter + Real Excel Merger */}
        <div className="lg:col-span-7 studio-surface rounded-2xl p-5 space-y-3.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <FolderOpen className="w-4 h-4 text-[#1764FF]" />
              <h2 className="text-sm font-semibold text-[#111827]">Файл шүүлтүүр ба Excel нэгтгэл</h2>
            </div>

            {folders && (
              <div className="flex items-center gap-1.5">
                {[
                  { label: "Documents", path: folders.documents },
                  { label: "Desktop", path: folders.desktop },
                  { label: "Downloads", path: folders.downloads },
                ].map((chip) => {
                  const active = currentFolder === chip.path;
                  return (
                    <button
                      type="button"
                      key={chip.label}
                      onClick={() => handleOpenFolder(chip.path)}
                      className={`px-2.5 py-1 rounded-lg text-[11px] font-medium transition ${
                        active
                          ? "bg-[#1764FF] text-white"
                          : "bg-[#F5F7FA] text-[#111827] hover:bg-[#111827]/10"
                      }`}
                    >
                      {chip.label}
                    </button>
                  );
                })}
              </div>
            )}
          </div>

          {/* Editable folder path bar */}
          <form
            onSubmit={(e) => {
              e.preventDefault();
              handleOpenFolder(folderInput);
            }}
            className="flex items-center gap-1.5"
          >
            <input
              value={folderInput}
              onChange={(e) => setFolderInput(e.target.value)}
              placeholder="Хавтасны зам оруулах..."
              className="flex-1 min-w-0 h-8 px-3 rounded-xl bg-white border border-[#111827]/10 text-[11.5px] font-mono text-[#111827] focus:outline-none focus:border-[#1764FF]"
            />
            <button
              type="submit"
              className="h-8 px-3 rounded-xl bg-[#F5F7FA] border border-[#111827]/10 text-[11.5px] font-medium text-[#111827] hover:border-[#1764FF]/40 flex items-center gap-1 transition shrink-0"
            >
              <RefreshCw className="w-3 h-3 text-[#1764FF]" />
              <span>Шинэчлэх</span>
            </button>
          </form>

          {/* Category filter pills */}
          <div className="flex flex-wrap gap-1.5">
            {CATEGORIES.map((c) => (
              <button
                type="button"
                key={c.id}
                onClick={() => setCategory(c.id)}
                className={`px-3 py-1 rounded-full text-xs font-medium transition ${
                  category === c.id
                    ? "bg-[#1764FF] text-white shadow-sm"
                    : "bg-[#F5F7FA] text-[#8E8E93] hover:text-[#111827]"
                }`}
              >
                {c.label}
              </button>
            ))}
          </div>

          {listError && (
            <div className="px-3 py-2 rounded-xl bg-rose-500/10 border border-rose-500/20 text-xs text-rose-700 flex items-center gap-2">
              <AlertCircle className="w-4 h-4 shrink-0" />
              <span>{listError}</span>
            </div>
          )}

          {/* File list */}
          <div className="space-y-1.5 max-h-[210px] overflow-y-auto pr-1">
            {files.length === 0 && !listError && (
              <div className="text-center py-6 text-xs text-[#8E8E93]">
                Энэ хавтсанд тохирох файл олдсонгүй.
              </div>
            )}
            {files.map((f) => {
              const ext = f.extension.toLowerCase();
              const isExcel = ["xlsx", "xls", "csv"].includes(ext);
              const isImg = ["png", "jpg", "jpeg", "webp"].includes(ext);
              return (
                <div
                  key={f.path}
                  className="flex items-center justify-between px-3 py-2 rounded-xl bg-[#F5F7FA]/90 border border-[#111827]/[0.05] text-xs"
                >
                  <div className="flex items-center gap-2 min-w-0">
                    {isExcel ? (
                      <FileSpreadsheet className="w-4 h-4 text-emerald-600 shrink-0" />
                    ) : isImg ? (
                      <ImageIcon className="w-4 h-4 text-[#1764FF] shrink-0" />
                    ) : (
                      <FileText className="w-4 h-4 text-[#8E8E93] shrink-0" />
                    )}
                    <span className="truncate font-medium text-[#111827]">{f.name}</span>
                  </div>
                  <span className="text-[11px] font-mono text-[#8E8E93] shrink-0 ml-2">
                    {Math.max(1, Math.round(f.size_bytes / 1024))} KB
                  </span>
                </div>
              );
            })}
          </div>

          {/* Excel merge action bar */}
          {showMergeBar && (
            <div className="pt-2 border-t border-[#111827]/[0.06] space-y-2">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="text-[11.5px] text-[#8E8E93]">
                  {excelFiles.length >= 2 ? (
                    <span>
                      <strong className="text-[#111827]">{excelFiles.length}</strong> ширхэг Excel файл нэгтгэхэд бэлэн
                    </span>
                  ) : (
                    <span>
                      Энэ хавтсанд нэгтгэх .xlsx файл олдсонгүй (дор хаяж 2 Excel файл хэрэгтэй)
                    </span>
                  )}
                </div>
                <button
                  type="button"
                  disabled={!canMerge}
                  onClick={() => void handleMerge()}
                  className="px-3.5 py-1.5 rounded-xl bg-[#1764FF] text-white text-xs font-semibold flex items-center gap-1.5 hover:bg-[#1252D6] disabled:opacity-45 disabled:cursor-not-allowed transition"
                >
                  <Layers className="w-3.5 h-3.5" />
                  <span>{merging ? "Нэгтгэж байна..." : "Excel нэгтгэх"}</span>
                </button>
              </div>

              {mergeError && (
                <div className="px-3 py-2 rounded-xl bg-rose-500/10 border border-rose-500/20 text-xs text-rose-700 flex items-start gap-2">
                  <AlertCircle className="w-4 h-4 shrink-0 mt-0.5" />
                  <span>{mergeError}</span>
                </div>
              )}

              {mergeResult && (
                <div className="px-3 py-2 rounded-xl bg-emerald-500/10 border border-emerald-500/25 text-xs text-emerald-800 flex items-start gap-2">
                  <CheckCircle2 className="w-4 h-4 shrink-0 mt-0.5 text-emerald-600" />
                  <div>
                    <div className="font-semibold">
                      {mergeResult.files_merged} файл · {mergeResult.total_rows} мөр амжилттай нэгтгэлээ
                    </div>
                    <div className="text-[11px] font-mono opacity-80 break-all">
                      {mergeResult.output_path}
                    </div>
                  </div>
                </div>
              )}
            </div>
          )}
        </div>

        {/* 3x3 Voice Grid */}
        <div className="lg:col-span-5 studio-surface rounded-2xl p-5 space-y-3.5">
          <div className="flex items-center gap-2">
            <Grid3X3 className="w-4 h-4 text-[#1764FF]" />
            <h2 className="text-sm font-semibold text-[#111827]">3×3 Дуут тор (Voice Grid)</h2>
          </div>
          <p className="text-xs text-[#8E8E93] leading-relaxed">
            «Тор харуул → 5 дээр дар» гэж хэлээд хулгана хүрэлгүйгээр дэлгэцийн аль ч бүсэд нарийвчлан дарна.
          </p>
          <div className="grid grid-cols-3 gap-2">
            {GRID_CELLS.map((cell) => {
              const active = selectedCell === cell.id;
              return (
                <button
                  type="button"
                  key={cell.id}
                  onClick={() => {
                    setSelectedCell(cell.id);
                    void onRunCommand(`Тор ${cell.id} дээр дар`);
                  }}
                  className={`h-16 rounded-xl border flex flex-col items-center justify-center transition ${
                    active
                      ? "bg-[#1764FF]/10 border-[#1764FF]/45 text-[#1764FF]"
                      : "bg-[#F5F7FA] border-[#111827]/[0.07] text-[#111827] hover:border-[#1764FF]/35"
                  }`}
                >
                  <span className="text-base font-bold font-mono">{cell.id}</span>
                  <span className="text-[10px] text-[#8E8E93]">{cell.label}</span>
                </button>
              );
            })}
          </div>
        </div>
      </div>
    </div>
  );
};
