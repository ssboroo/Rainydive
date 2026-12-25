import React, { useEffect, useMemo, useState } from "react";
import { ExternalLink, Globe, Play, Search } from "lucide-react";
import { bridge } from "../lib/bridge";
import type { CatalogAppDto } from "../lib/types";

const CATEGORIES: { id: string; label: string }[] = [
  { id: "all", label: "Бүгд (100)" },
  { id: "office", label: "Оффис" },
  { id: "browser", label: "Хөтөч" },
  { id: "communication", label: "Харилцаа" },
  { id: "design", label: "Дизайн" },
  { id: "media", label: "Видео/Аудио" },
  { id: "cad3d", label: "3D/CAD" },
  { id: "dev", label: "Хөгжүүлэлт" },
  { id: "system", label: "Систем" },
  { id: "security", label: "Аюулгүй байдал" },
  { id: "ai", label: "AI" },
];

export const ToolsApps: React.FC = () => {
  const [apps, setApps] = useState<CatalogAppDto[]>([]);
  const [category, setCategory] = useState<string>("all");
  const [query, setQuery] = useState<string>("");
  const [status, setStatus] = useState<string | null>(null);
  const [openingId, setOpeningId] = useState<string | null>(null);

  useEffect(() => {
    void bridge.getAppsCatalog().then(setApps);
  }, []);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return apps.filter((a) => {
      if (category !== "all" && a.category_id !== category) return false;
      if (!q) return true;
      return (
        a.name.toLowerCase().includes(q) ||
        a.purpose_mn.toLowerCase().includes(q) ||
        a.category_mn.toLowerCase().includes(q) ||
        String(a.num) === q
      );
    });
  }, [apps, category, query]);

  async function handleOpen(app: CatalogAppDto) {
    setOpeningId(app.id);
    setStatus(null);
    try {
      const msg = await bridge.openCatalogApp(app.id);
      setStatus(msg);
    } catch (e) {
      setStatus(String(e));
    } finally {
      setOpeningId(null);
    }
  }

  return (
    <div className="h-full flex flex-col p-5 gap-3.5 overflow-hidden">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-[15px] font-bold text-[#111827]">100+ Программ · Шууд удирдлага</h2>
          <p className="text-[11.5px] text-[#6B7280]">
            Дуугаар «[нэр] нээ / хаа / руу шилж» гэж хэлэх эсвэл доороос 1 товшилтоор нээнэ үү.
          </p>
        </div>
        <div className="relative w-64">
          <Search className="w-3.5 h-3.5 text-[#8E8E93] absolute left-3 top-1/2 -translate-y-1/2" />
          <input
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Программ хайх (жнь: Word, Chrome...)"
            className="w-full pl-8 pr-3 py-1.5 rounded-xl text-xs bg-white/90 border border-[#111827]/10 text-[#111827] placeholder:text-[#9CA3AF] focus:outline-none focus:ring-2 focus:ring-[#1764FF]/25"
          />
        </div>
      </div>
      <div className="flex items-center gap-1.5 overflow-x-auto pb-1 shrink-0">
        {CATEGORIES.map((c) => {
          const active = category === c.id;
          return (
            <button
              key={c.id}
              type="button"
              onClick={() => setCategory(c.id)}
              className={"px-2.5 py-1 rounded-xl text-[11px] font-semibold whitespace-nowrap transition " + (active ? "bg-[#1764FF] text-white shadow-sm" : "bg-white/80 text-[#374151] border border-[#111827]/10 hover:bg-white")}
            >
              {c.label}
            </button>
          );
        })}
      </div>
      {status && (
        <div className="px-3 py-2 rounded-xl bg-[#1764FF]/[0.08] border border-[#1764FF]/20 text-[11.5px] text-[#111827] flex items-center justify-between">
          <span>{status}</span>
          <button type="button" onClick={() => setStatus(null)} className="text-[11px] text-[#6B7280] hover:text-[#111827]">Хаах</button>
        </div>
      )}
      <div className="flex-1 min-h-0 overflow-y-auto pr-1">
        <div className="grid grid-cols-2 md:grid-cols-3 gap-2.5">
          {filtered.map((app) => (
            <div
              key={app.id}
              className="p-3 rounded-2xl bg-white/85 border border-[#111827]/[0.08] hover:border-[#1764FF]/35 transition flex items-center justify-between gap-2 shadow-[0_1px_2px_rgba(17,24,39,0.03)]"
            >
              <div className="min-w-0">
                <div className="flex items-center gap-1.5">
                  <span className="text-[10px] font-bold text-[#8E8E93] tabular-nums">#{app.num}</span>
                  <span className="text-[12.5px] font-semibold text-[#111827] truncate">{app.name}</span>
                </div>
                <div className="flex items-center gap-1.5 mt-0.5">
                  <span className="text-[11px] text-[#6B7280] truncate">{app.purpose_mn}</span>
                  {app.has_web_fallback && (
                    <span title="Вэб хувилбартай"><Globe className="w-3 h-3 text-[#1764FF]/70 shrink-0" /></span>
                  )}
                </div>
              </div>
              <button
                type="button"
                disabled={openingId === app.id}
                onClick={() => void handleOpen(app)}
                className="shrink-0 flex items-center gap-1 px-2.5 py-1.5 rounded-xl text-[11px] font-semibold bg-[#111827] text-white hover:bg-[#1764FF] disabled:opacity-50 transition"
              >
                {app.macos_only_note ? <ExternalLink className="w-3 h-3" /> : <Play className="w-3 h-3" />}
                <span>Нээх</span>
              </button>
            </div>
          ))}
        </div>
        {filtered.length === 0 && (
          <div className="text-center py-10 text-xs text-[#6B7280]">
            Тохирох программ олдсонгүй. Дуугаар дурын суулгасан программын нэрийг хэлж нээж болно.
          </div>
        )}
      </div>
    </div>
  );
};

