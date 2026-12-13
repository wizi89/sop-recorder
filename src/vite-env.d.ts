/// <reference types="vite/client" />

// The brand's theme.js ships without types.
declare module "@cogniclone/brand/theme.js" {
  export function getThemePreference(): "system" | "light" | "dark";
  export function setThemePreference(
    preference: "system" | "light" | "dark",
  ): void;
}
