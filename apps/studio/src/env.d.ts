/// <reference types="vite/client" />

type AppearancePreference = "system" | "light" | "dark";
interface Window {
  StudioAppearance: {
    preference(): AppearancePreference;
    theme(): "light" | "dark";
    set(value: AppearancePreference): void;
  };
}
