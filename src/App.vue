<script setup lang="ts">
import {
  NConfigProvider,
  NDialogProvider,
  NMessageProvider,
  darkTheme,
  dateZhCN,
  zhCN,
  type GlobalThemeOverrides,
} from "naive-ui";
import { computed } from "vue";
import AppShell from "./components/AppShell.vue";
import { useTheme } from "./composables/useTheme";

const { isDark } = useTheme();

const themeOverrides = computed<GlobalThemeOverrides>(() => ({
  common: {
    primaryColor: isDark.value ? "#3B82F6" : "#2563EB",
    primaryColorHover: isDark.value ? "#60A5FA" : "#1D4ED8",
    primaryColorPressed: isDark.value ? "#2563EB" : "#1E40AF",
    primaryColorSuppl: isDark.value ? "#3B82F6" : "#2563EB",
    successColor: isDark.value ? "#22C55E" : "#16A34A",
    warningColor: isDark.value ? "#F59E0B" : "#D97706",
    errorColor: isDark.value ? "#F87171" : "#DC2626",
    borderRadius: "8px",
    fontFamily: '-apple-system, BlinkMacSystemFont, "Segoe UI", "Microsoft YaHei", sans-serif',
    fontSize: "14px",
    ...(isDark.value
      ? {}
      : {
          textColorBase: "#111827",
          textColor2: "#111827",
          borderColor: "#E5E7EB",
        }),
  },
  Button: {
    heightMedium: "34px",
    heightSmall: "28px",
    ...(isDark.value
      ? {
          textColorPrimary: "#FFFFFF",
          textColorPrimaryHover: "#FFFFFF",
          textColorPrimaryPressed: "#FFFFFF",
          textColorPrimaryFocus: "#FFFFFF",
          textColorError: "#FFFFFF",
          textColorErrorHover: "#FFFFFF",
          textColorErrorPressed: "#FFFFFF",
          textColorErrorFocus: "#FFFFFF",
          borderPrimary: "transparent",
          borderError: "transparent",
        }
      : {}),
  },
  Input: {
    heightMedium: "34px",
  },
}));
</script>

<template>
  <n-config-provider
    :locale="zhCN"
    :date-locale="dateZhCN"
    :theme="isDark ? darkTheme : undefined"
    :theme-overrides="themeOverrides"
  >
    <n-message-provider>
      <n-dialog-provider>
        <AppShell />
      </n-dialog-provider>
    </n-message-provider>
  </n-config-provider>
</template>
