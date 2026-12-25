import React from "react";

interface WaveformProps {
  active: boolean;
  compact?: boolean;
  bars?: number[];
}

const CARD_HEIGHTS = [10, 16, 24, 34, 20, 40, 48, 30, 52, 36, 46, 28, 38, 22, 32, 18, 12];
const PILL_HEIGHTS = [8, 14, 22, 16, 26, 18, 24, 14, 18, 10, 14, 8];

export const Waveform: React.FC<WaveformProps> = ({ active, compact = false, bars }) => {
  const hasLiveEnergy = Boolean(bars && bars.length > 0 && bars.some((v) => v > 0.02));
  const count = compact ? PILL_HEIGHTS.length : hasLiveEnergy ? Math.min(24, bars!.length) : CARD_HEIGHTS.length;
  const mid = (count - 1) / 2;

  return (
    <div
      className={`flex items-center justify-center ${compact ? "gap-[3px] h-7" : "gap-[4px] h-14"}`}
      aria-hidden="true"
    >
      {Array.from({ length: count }).map((_, i) => {
        const dist = Math.abs(i - mid) / Math.max(1, mid);
        const color = dist < 0.35 ? "#1764FF" : dist < 0.7 ? "#2596FF" : "#38BDF8";

        let barHeight: number;
        if (hasLiveEnergy && bars) {
          const idx = Math.min(bars.length - 1, Math.floor((i / count) * bars.length));
          const maxPx = compact ? 24 : 48;
          barHeight = Math.max(5, Math.round(bars[idx] * maxPx));
        } else {
          const base = compact ? PILL_HEIGHTS[i] : CARD_HEIGHTS[i];
          barHeight = active ? base : Math.max(6, Math.round(base * 0.42));
        }

        return (
          <span
            key={i}
            className={`rounded-full transition-all duration-150 ${
              compact ? "w-[3px]" : "w-[3.5px]"
            } ${active && !hasLiveEnergy ? "wave-bar-live" : ""}`}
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
