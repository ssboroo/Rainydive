import React from "react";

interface RainyLogoProps {
  variant?: "blue-circle" | "white-drop";
  size?: number;
  className?: string;
}

/**
 * Exact RAINY STUDIO raindrop + 3 rising diagonal soundwave bars emblem.
 */
export const RainyLogo: React.FC<RainyLogoProps> = ({
  variant = "blue-circle",
  size = 28,
  className = "",
}) => {
  if (variant === "white-drop") {
    return (
      <svg
        width={size}
        height={size}
        viewBox="0 0 32 32"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
        className={className}
      >
        <path
          d="M16 3.5C16 3.5 7 13.4 7 19.6C7 24.6 11.03 28.5 16 28.5C20.97 28.5 25 24.6 25 19.6C25 13.4 16 3.5 16 3.5Z"
          fill="#FFFFFF"
        />
        <line x1="11.6" y1="21.8" x2="14.2" y2="18.2" stroke="#111827" strokeWidth="2.1" strokeLinecap="round" />
        <line x1="14.9" y1="23.2" x2="18.7" y2="16.6" stroke="#111827" strokeWidth="2.1" strokeLinecap="round" />
        <line x1="18.9" y1="22.4" x2="21.2" y2="18.6" stroke="#111827" strokeWidth="2.1" strokeLinecap="round" />
      </svg>
    );
  }

  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 36 36"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      className={className}
    >
      <circle cx="18" cy="18" r="18" fill="#1764FF" />
      <path
        d="M18 7.5C18 7.5 10.8 15.6 10.8 20.6C10.8 24.65 14.02 27.8 18 27.8C21.98 27.8 25.2 24.65 25.2 20.6C25.2 15.6 18 7.5 18 7.5Z"
        fill="#FFFFFF"
      />
      <line x1="14.2" y1="22.1" x2="16.4" y2="19.1" stroke="#1764FF" strokeWidth="1.9" strokeLinecap="round" />
      <line x1="17.0" y1="23.3" x2="20.2" y2="17.8" stroke="#1764FF" strokeWidth="1.9" strokeLinecap="round" />
      <line x1="20.3" y1="22.6" x2="22.2" y2="19.4" stroke="#1764FF" strokeWidth="1.9" strokeLinecap="round" />
    </svg>
  );
};

export const RainyWordmark: React.FC<{ className?: string }> = ({ className = "" }) => (
  <span className={`tracking-[0.06em] text-[#111827] select-none ${className}`}>
    <span className="font-bold">RAINY</span>
    <span className="font-light">DIVE</span>
  </span>
);
