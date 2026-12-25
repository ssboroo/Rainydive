/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        obsidian: {
          950: "#090C12",
          900: "#0E131D",
          850: "#121826",
          800: "#182133",
        },
      },
      fontFamily: {
        sans: [
          "Inter",
          "-apple-system",
          "BlinkMacSystemFont",
          "Segoe UI",
          "Roboto",
          "Noto Sans",
          "sans-serif",
        ],
      },
      animation: {
        "orb-pulse": "orbPulse 3.2s ease-in-out infinite",
        "orb-listen": "orbListen 1.4s ease-in-out infinite",
        "ring-spin": "spin 14s linear infinite",
      },
      keyframes: {
        orbPulse: {
          "0%, 100%": { transform: "scale(1)", opacity: "0.85" },
          "50%": { transform: "scale(1.06)", opacity: "1" },
        },
        orbListen: {
          "0%, 100%": { transform: "scale(1)", boxShadow: "0 0 42px rgba(56,189,248,0.45)" },
          "50%": { transform: "scale(1.09)", boxShadow: "0 0 72px rgba(99,102,241,0.72)" },
        },
      },
    },
  },
  plugins: [],
};
