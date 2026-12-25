import React from "react";

interface WaveformProps {
  active: boolean;
  compact?: boolean;
}

const CARD_HEIGHTS = [10, 16, 24, 34, 20, 40, 48, 30, 52, 36, 46, 28, 38, 22, 32, 18, 12];
const PILL_HEIGHTS = [8, 14, 22, 16, 26, 18, 24, 14, 18, 10, 14, 8];

export const Waveform: React.FC<WaveformProps> = ({ active, compact = false }) => {
  const heights = compact ? PILL_HEIGHTS : CARD_HEIGHTS;
  const mid = (heights.length - 1) / 2;

  return (
    <div
      className={`flex items-center justify-center ${compact ? "gap-[3px] h-7" : "gap-[5px] h-14"}`}
      aria-hidden="true"
    >
      {heights.map((h, i) => {
        const dist = Math.abs(i - mid) / mid; // 0 at center -> 1 at tips
        const color = dist < 0.35 ? "#1764FF" : dist < 0.7 ? "#2596FF" : "#38BDF8";
        const barHeight = active ? h : Math.max(6, Math.round(h * 0.42));
        return (
          <span
            key={i}
            className={`rounded-full transition-all duration-300 ${
              compact ? "w-[3px]" : "w-[4px]"
            } ${active ? "wave-bar-live" : ""}`}
            style={{
              height: `${barHeight}px`,
              backgroundColor: color,
              opacity: active ? 0.96 : 0.72,
              animationDelay: `${(i % 6) * 110}ms`,
            }}
          />
        );
      })}
    </div>
  );
};
