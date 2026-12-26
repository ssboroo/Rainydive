import React from "react";

interface WaveformProps {
  active: boolean;
  compact?: boolean;
  bars?: number[];
}

export const Waveform: React.FC<WaveformProps> = ({ active, compact = false, bars }) => {
  const count = compact ? 12 : 24;
  const mid = (count - 1) / 2;

  return (
    <div
      className={`flex items-center justify-center ${compact ? "gap-[3px] h-7" : "gap-[4px] h-14"}`}
      aria-hidden="true"
    >
      {Array.from({ length: count }).map((_, i) => {
        const dist = Math.abs(i - mid) / Math.max(1, mid);
        const color = dist < 0.35 ? "#1764FF" : dist < 0.7 ? "#2596FF" : "#38BDF8";

        const idx = Math.floor(i * (bars?.length ?? 0) / count);
        const level = active ? Math.min(1, Math.max(0, bars?.[idx] ?? 0)) : 0;
        const barHeight = 4 + Math.round(Math.sqrt(level) * (compact ? 20 : 44));

        return (
          <span
            key={i}
            className={`rounded-full transition-[height] duration-75 ${
              compact ? "w-[3px]" : "w-[3.5px]"
            }`}
            style={{
              height: `${barHeight}px`,
              backgroundColor: color,
              opacity: active ? 0.96 : 0.72,
            }}
          />
        );
      })}
    </div>
  );
};
