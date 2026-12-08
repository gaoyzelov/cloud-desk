<script setup lang="ts">
import "@open-file-viewer/core/style.css";
import { OpenFileViewer } from "@open-file-viewer/vue";
import {
  archivePlugin,
  audioPlugin,
  emailPlugin,
  fallbackPlugin,
  imagePlugin,
  officePlugin,
  pdfPlugin,
  textPlugin,
  videoPlugin,
} from "@open-file-viewer/core";
import { convertFileSrc } from "@tauri-apps/api/core";
import { X } from "@lucide/vue";
import { NButton, NModal, NSpin } from "naive-ui";
import pdfWorkerUrl from "pdfjs-dist/build/pdf.worker.min.mjs?url";
import pdfLegacyWorkerUrl from "pdfjs-dist/legacy/build/pdf.worker.min.mjs?url";
import { computed, onUnmounted, ref, watch } from "vue";
import ErrorState from "./ErrorState.vue";
import FileTypeIcon from "./FileTypeIcon.vue";
import { mpegtsVideoPlugin } from "../preview/mpegtsVideoPlugin";
import { api, asApiError } from "../services/tauri";
import { useTheme } from "../composables/useTheme";
import type { FileEntry, PreviewResource } from "../types/contracts";
import { toMessage, type UiMessage } from "../utils/errorMessages";
import { formatBytes } from "../utils/format";
import { fitForKind, isViewerDownloadTarget, needsBlobSource } from "../utils/preview";

const props = defineProps<{
  show: boolean;
  entry: FileEntry | null;
}>();

const emit = defineEmits<{
  "update:show": [value: boolean];
  download: [];
}>();

const plugins = [
  imagePlugin(),
  mpegtsVideoPlugin(),
  videoPlugin(),
  audioPlugin(),
  textPlugin(),
  pdfPlugin({
    workerSrc: pdfWorkerUrl,
    legacyWorkerSrc: pdfLegacyWorkerUrl,
    cMapUrl: "/pdfjs/cmaps/",
    cMapPacked: true,
    standardFontDataUrl: "/pdfjs/standard_fonts/",
    wasmUrl: "/pdfjs/wasm/",
    webFallbackScripts: "never",
    compatibilityMode: "legacy",
  }),
  officePlugin(),
  archivePlugin(),
  emailPlugin(),
  fallbackPlugin(),
];

const toolbar = {
  download: false,
  print: false,
  zoom: true,
  rotate: true,
  fullscreen: true,
  search: true,
};

const viewerError: UiMessage = {
  title: "预览失败",
  advice: "请下载后使用本地应用查看",
};

const { isDark } = useTheme();
const resource = ref<PreviewResource | null>(null);
const viewerSource = ref<string | Blob>("");
const loading = ref(false);
const error = ref<UiMessage | null>(null);
const previewSize = computed(() =>
  formatBytes(resource.value?.sizeBytes ?? props.entry?.sizeBytes),
);
const viewerFit = computed(() => (resource.value ? fitForKind(resource.value.kind) : "contain"));
let requestId = 0;

async function releaseCurrent() {
  const previewId = resource.value?.previewId;
  resource.value = null;
  viewerSource.value = "";
  error.value = null;
  loading.value = false;
  if (previewId) {
    try {
      await api.releasePreview(previewId);
    } catch {
      // The cache is best-effort; a failed release must not break closing.
    }
  }
}

async function load() {
  if (!props.entry) {
    return;
  }
  const currentRequest = ++requestId;
  await releaseCurrent();
  if (currentRequest !== requestId) {
    return;
  }
  loading.value = true;
  error.value = null;

  try {
    const next = await api.preparePreview(props.entry.key);
    if (currentRequest !== requestId) {
      await api.releasePreview(next.previewId).catch(() => {});
      return;
    }
    resource.value = next;

    const assetUrl = convertFileSrc(next.filePath);
    if (needsBlobSource(next.kind)) {
      const response = await fetch(assetUrl);
      if (!response.ok) {
        throw new Error(`preview fetch failed: ${response.status}`);
      }
      const blob = await response.blob();
      if (currentRequest !== requestId) {
        return;
      }
      viewerSource.value = blob;
    } else {
      viewerSource.value = assetUrl;
    }
  } catch (cause) {
    if (currentRequest !== requestId) {
      return;
    }
    if (resource.value && needsBlobSource(resource.value.kind)) {
      error.value = viewerError;
    } else {
      const apiError = asApiError(cause);
      error.value = toMessage(apiError.code, apiError.message);
    }
  } finally {
    if (currentRequest === requestId) {
      loading.value = false;
    }
  }
}

function handleViewerClick(event: MouseEvent) {
  if (!isViewerDownloadTarget(event.target)) {
    return;
  }
  event.preventDefault();
  event.stopPropagation();
  emit("download");
}

function handleViewerError() {
  error.value = viewerError;
}

function handleViewerUnsupported() {
  error.value = toMessage("PREVIEW_UNSUPPORTED", "暂不支持预览此文件");
}

watch(
  () => [props.show, props.entry?.key] as const,
  ([show]) => {
    if (show) {
      void load();
    } else {
      requestId += 1;
      void releaseCurrent();
    }
  },
  { immediate: true },
);

onUnmounted(() => {
  requestId += 1;
  void releaseCurrent();
});
</script>

<template>
  <n-modal
    :show="show"
    preset="card"
    class="preview-modal"
    :style="{ width: 'min(1200px, 94vw)', maxWidth: '94vw' }"
    :mask-closable="false"
    :closable="false"
    @update:show="emit('update:show', $event)"
  >
    <template #header>
      <div class="preview-header">
        <div class="preview-identity">
          <FileTypeIcon :name="entry?.name ?? ''" :kind="entry?.kind ?? 'file'" :size="20" />
          <div class="preview-copy">
            <span class="preview-title" :title="entry?.name">
              {{ entry?.name }}
            </span>
            <span class="preview-meta">{{ previewSize }}</span>
          </div>
        </div>
        <div class="preview-actions">
          <n-button type="primary" size="small" @click="emit('download')"> 下载 </n-button>
          <n-button quaternary size="small" @click="emit('update:show', false)">
            <template #icon><X :size="14" /></template>
            关闭
          </n-button>
        </div>
      </div>
    </template>

    <div class="preview-body">
      <n-spin :show="loading">
        <ErrorState
          v-if="error"
          :title="error.title"
          :description="error.advice"
          retry-label="下载文件"
          @retry="emit('download')"
        />

        <div
          v-else-if="resource && viewerSource"
          class="preview-viewer"
          @click.capture="handleViewerClick"
        >
          <OpenFileViewer
            :key="resource.previewId"
            :file="viewerSource"
            :file-name="entry?.name"
            width="100%"
            height="100%"
            :fit="viewerFit"
            :theme="isDark ? 'dark' : 'light'"
            locale="zh-CN"
            :toolbar="toolbar"
            :plugins="plugins"
            @error="handleViewerError"
            @unsupported="handleViewerUnsupported"
          />
        </div>

        <div v-else class="preview-loading">正在加载预览...</div>
      </n-spin>
    </div>
  </n-modal>
</template>

<style scoped>
.preview-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
}

.preview-identity {
  display: flex;
  align-items: center;
  gap: 9px;
  min-width: 0;
}

.preview-copy {
  min-width: 0;
}

.preview-title {
  display: block;
  overflow: hidden;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.preview-meta {
  display: block;
  margin-top: 1px;
  color: var(--color-text-muted);
  font-size: 11px;
}

.preview-actions {
  display: flex;
  flex: none;
  gap: 8px;
}

.preview-body {
  height: 70vh;
  min-height: 360px;
  overflow: hidden;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
}

.preview-body :deep(.n-spin-container),
.preview-body :deep(.n-spin-content) {
  height: 100%;
}

.preview-viewer {
  height: 100%;
}

.preview-viewer :deep(.ofv-code-actions button:nth-of-type(3)) {
  display: none;
}

.preview-body :deep(.error-state) {
  height: 100%;
}

.preview-loading {
  display: grid;
  height: 100%;
  place-items: center;
  color: var(--color-text-muted);
}
</style>
