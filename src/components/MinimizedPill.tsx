import React from "react";
import { Pause, Play } from "lucide-react";
import { RainyLogo } from "./RainyLogo";
import { Waveform } from "./Waveform";

interface MinimizedPillProps {
  listening: boolean;
  bars?: number[];
  onExpandToCard: () => void;
  onToggleListen: (e: React.MouseEvent) => void;
}

/**
 * Exact minimized dark #111827 rounded-full glass capsule (320x60).
 */
export const MinimizedPill: React.FC<MinimizedPillProps> = ({
  listening,
  bars,
  onExpandToCard,
  onToggleListen,
}) => {
  return (
    <div
      role="button"
      tabIndex={0}
      onClick={onExpandToCard}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") onExpandToCard();
      }}
      title="Дарж Rainydive картыг нээнэ үү"
      className="dark-pill w-[320px] h-[60px] rounded-full px-4 flex items-center justify-between gap-3 cursor-pointer select-none hover:border-white/30 transition"
    >
      {/* Left: White raindrop-wave logo | divider | Рэйни */}
      <div className="flex items-center gap-2.5 shrink-0">
        <RainyLogo variant="white-drop" size={24} />
        <span className="w-px h-5 bg-white/15" />
        <span className="text-[14px] font-medium text-white tracking-tight">Рэйни</span>
      </div>

      {/* Center: Horizontal cyan/blue waveform */}
      <div className="flex-1 flex items-center justify-center overflow-hidden">
        <Waveform active={listening} compact bars={bars} />
      </div>

      {/* Right: White Pause / Play button */}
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
  );
};
