module.exports = {
  darkMode: ["class", '[data-theme="dark"]'],
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      fontFamily: {
        display: ['"Red Hat Display"', '"DM Sans"', "system-ui", "sans-serif"],
        ui: ['"Instrument Sans"', '"DM Sans"', "system-ui", "sans-serif"],
      },
      keyframes: {
        "order-fade-up": {
          "0%": { opacity: "0", transform: "translateY(10px)" },
          "100%": { opacity: "1", transform: "translateY(0)" },
        },
        "order-shimmer": {
          "0%": { backgroundPosition: "-200% 0" },
          "100%": { backgroundPosition: "200% 0" },
        },
        "drawer-slide-in": {
          "0%": { opacity: "0", transform: "translateX(36px)" },
          "100%": { opacity: "1", transform: "translateX(0)" },
        },
        "overlay-fade-in": {
          "0%": { opacity: "0" },
          "100%": { opacity: "1" },
        },
        "modal-pop-in": {
          "0%": { opacity: "0", transform: "scale(0.96) translateY(8px)" },
          "100%": { opacity: "1", transform: "scale(1) translateY(0)" },
        },
      },
      animation: {
        "order-fade-up": "order-fade-up 380ms cubic-bezier(0.22, 1, 0.36, 1) both",
        "order-shimmer": "order-shimmer 1.15s ease-in-out infinite",
        "drawer-slide-in": "drawer-slide-in 320ms cubic-bezier(0.22, 1, 0.36, 1) both",
        "overlay-fade-in": "overlay-fade-in 240ms ease-out both",
        "modal-pop-in": "modal-pop-in 260ms cubic-bezier(0.22, 1, 0.36, 1) both",
      },
    },
  },
  plugins: [],
};
