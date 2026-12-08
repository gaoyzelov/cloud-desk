import { computed, ref } from "vue";

export type ThemeMode = "light" | "dark";

// Historical key: keep it stable so existing users do not lose their theme.
const STORAGE_KEY = "miniodesk.theme";

function readInitialMode(): ThemeMode {
  try {
    const stored = window.localStorage.getItem(STORAGE_KEY);
    if (stored === "light" || stored === "dark") {
      return stored;
    }
  } catch {
    // A blocked storage must not break the theme switch.
  }
  try {
    return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  } catch {
    return "light";
  }
}

const mode = ref<ThemeMode>(readInitialMode());

function applyMode(next: ThemeMode) {
  mode.value = next;
  document.documentElement.dataset.theme = next;
  try {
    window.localStorage.setItem(STORAGE_KEY, next);
  } catch {
    // Persisting the preference is optional.
  }
}

if (typeof document !== "undefined") {
  document.documentElement.dataset.theme = mode.value;
}

export function useTheme() {
  return {
    mode,
    isDark: computed(() => mode.value === "dark"),
    toggle() {
      applyMode(mode.value === "dark" ? "light" : "dark");
    },
  };
}
