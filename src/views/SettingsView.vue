<script setup lang="ts">
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";
import { FolderOpen, LogOut, X } from "@lucide/vue";
import { NButton, NSwitch, useDialog, useMessage } from "naive-ui";
import { onMounted, ref } from "vue";
import PageHeader from "../components/PageHeader.vue";
import { api, asApiError } from "../services/tauri";
import { useTransfersStore } from "../stores/transfers";
import type { AppSettings } from "../types/contracts";
import { toMessage } from "../utils/errorMessages";
import { notifyError } from "../utils/notifyError";

const transfers = useTransfersStore();
const message = useMessage();
const dialog = useDialog();
const appSettings = ref<AppSettings | null>(null);

onMounted(async () => {
  try {
    appSettings.value = await api.getAppSettings();
  } catch {
    // Keep the form unloaded so a snapshot of fallback defaults can never
    // overwrite real settings on save.
    appSettings.value = null;
    message.error("读取应用设置失败，请稍后重试");
  }
});

async function persistSettings(next: AppSettings) {
  try {
    appSettings.value = await api.saveAppSettings(next);
    message.success("设置已保存");
  } catch (cause) {
    const error = asApiError(cause);
    notifyError(message, error.code, toMessage(error.code, "设置保存失败").title);
  }
}

async function chooseDownloadDir() {
  if (!appSettings.value) {
    return;
  }
  try {
    const selected = await open({
      directory: true,
      multiple: false,
      title: "选择默认下载目录",
    });
    if (typeof selected !== "string") {
      return;
    }
    await persistSettings({
      defaultDownloadDir: selected,
      closeToTray: appSettings.value?.closeToTray ?? true,
    });
  } catch (cause) {
    const error = asApiError(cause);
    notifyError(message, error.code, toMessage(error.code, "无法选择下载目录").title);
  }
}

async function clearDownloadDir() {
  if (!appSettings.value) {
    return;
  }
  await persistSettings({
    defaultDownloadDir: null,
    closeToTray: appSettings.value.closeToTray,
  });
}

async function updateCloseToTaskbar(value: boolean) {
  if (!appSettings.value) {
    return;
  }
  await persistSettings({
    defaultDownloadDir: appSettings.value.defaultDownloadDir,
    closeToTray: value,
  });
}

function quitApp() {
  void getCurrentWindow().destroy();
}

function handleQuit() {
  if (transfers.counts.active > 0) {
    dialog.warning({
      title: "退出 CloudDesk",
      content: `仍有 ${transfers.counts.active} 个传输任务正在运行，退出将终止这些任务。`,
      positiveText: "退出",
      negativeText: "取消",
      onPositiveClick: quitApp,
    });
    return;
  }
  quitApp();
}
</script>

<template>
  <section class="settings-page page">
    <PageHeader title="设置" subtitle="应用偏好与退出" />

    <div class="panel panel--pad">
      <div class="setting-row">
        <div class="setting-copy">
          <div class="setting-label">默认下载路径</div>
          <div class="setting-value">
            {{
              appSettings
                ? appSettings.defaultDownloadDir || "未设置（下载时选择保存位置）"
                : "读取失败"
            }}
          </div>
        </div>
        <div class="setting-actions">
          <n-button size="small" @click="chooseDownloadDir">
            <template #icon><FolderOpen :size="14" /></template>
            选择目录
          </n-button>
          <n-button
            v-if="appSettings?.defaultDownloadDir"
            size="small"
            quaternary
            @click="clearDownloadDir"
          >
            <template #icon><X :size="14" /></template>
            清除
          </n-button>
        </div>
      </div>

      <div class="setting-row">
        <div class="setting-copy">
          <div class="setting-label">关闭窗口时最小化到托盘</div>
          <div class="setting-description">
            开启后点击关闭按钮会隐藏到系统托盘，传输任务继续运行；点击托盘图标可恢复窗口。
          </div>
        </div>
        <div class="setting-actions">
          <n-switch
            :value="appSettings?.closeToTray ?? true"
            :disabled="!appSettings"
            @update:value="updateCloseToTaskbar"
          />
        </div>
      </div>

      <div class="setting-row">
        <div class="setting-copy">
          <div class="setting-label">退出应用</div>
          <div class="setting-description">完全关闭 CloudDesk，正在进行的传输会被终止。</div>
        </div>
        <div class="setting-actions">
          <n-button size="small" type="error" secondary @click="handleQuit">
            <template #icon><LogOut :size="14" /></template>
            退出应用
          </n-button>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.settings-page {
  width: 100%;
}

.setting-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 20px;
  padding: 12px 0;
  border-bottom: 1px solid var(--color-border);
}

.setting-row:first-child {
  padding-top: 0;
}

.setting-row:last-child {
  padding-bottom: 0;
  border-bottom: 0;
}

.setting-copy {
  min-width: 0;
}

.setting-label {
  color: var(--color-text-muted);
  font-size: var(--font-size-muted);
}

.setting-value {
  margin-top: 2px;
  overflow: hidden;
  color: var(--color-text-2);
  font-size: var(--font-size-table);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.setting-description {
  margin-top: 2px;
  color: var(--color-text-muted);
  font-size: var(--font-size-muted);
  line-height: 1.5;
}

.setting-actions {
  display: flex;
  flex: none;
  gap: 8px;
}
</style>
