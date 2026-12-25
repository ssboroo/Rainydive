import React from "react";
import { Maximize2, Pause, Play } from "lucide-react";
import { RainyLogo } from "./RainyLogo";
import { Waveform } from "./Waveform";

interface MinimizedPillProps {
  listening: boolean;
  bars?: number[];
  onExpandToCard: () => void;
  onToggleListen: (e: React.MouseEvent) => void;
}

/**
 * Frameless dark #111827 rounded-full glass capsule (320x60).
 * Drag anywhere on the center waveform/capsule body; click brand/expand to open Main Card.
 */
export const MinimizedPill: React.FC<MinimizedPillProps> = ({
  listening,
  bars,
  onExpandToCard,
  onToggleListen,
}) => {
  return (
    <div
      data-tauri-drag-region
      className="dark-pill w-[320px] h-[60px] rounded-full px-3.5 flex items-center justify-between gap-2.5 select-none hover:border-white/30 transition cursor-grab active:cursor-grabbing"
    >
      {/* Left: Clickable RainyLogo + Рэйни to expand to Main Card */}
      <button
        type="button"
        onClick={onExpandToCard}
        title="Дарж Rainydive картыг нээнэ үү"
        className="flex items-center gap-2 shrink-0 rounded-full py-1 px-1.5 hover:bg-white/10 transition cursor-pointer"
      >
        <RainyLogo variant="white-drop" size={24} />
        <span className="w-px h-4 bg-white/15" />
        <span className="text-[13.5px] font-medium text-white tracking-tight">Рэйни</span>
      </button>

      {/* Center: Draggable horizontal waveform */}
      <div
        data-tauri-drag-region
        onDoubleClick={onExpandToCard}
        title="Чирж зөөх · Давхар дарж нээх"
        className="flex-1 h-full flex items-center justify-center overflow-hidden"
      >
        <Waveform active={listening} compact bars={bars} />
      </div>

      {/* Right: Expand + Pause/Play */}
      <div className="flex items-center gap-1.5 shrink-0">
        <button
          type="button"
          onClick={onExpandToCard}
          title="Карт нээх"
          className="w-7 h-7 rounded-full bg-white/5 hover:bg-white/15 flex items-center justify-center text-white/80 hover:text-white transition"
        >
          <Maximize2 className="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          onClick={onToggleListen}
          title={listening ? "Түр зогсоох" : "Сонсож эхлэх"}
          className="w-8 h-8 rounded-full bg-white/10 hover:bg-white/20 flex items-center justify-center text-white shrink-0 transition"
        >
          {listening ? (
            <Pause className="w-3.5 h-3.5 fill-white" />
          ) : (
            <Play className="w-3.5 h-3.5 fill-white ml-0.5" />
          )}
        </button>
      </div>
    </div>
  );
};
