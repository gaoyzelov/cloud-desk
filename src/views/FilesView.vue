<script setup lang="ts">
import {
  ChevronDown,
  CloudOff,
  FolderOpen,
  FolderPlus,
  RefreshCw,
  Trash2,
  Upload,
} from "@lucide/vue";
import { NButton, useDialog, useMessage } from "naive-ui";
import { computed, defineAsyncComponent, onMounted, ref, watch } from "vue";
import { useRouter } from "vue-router";
import CreateFolderModal from "../components/CreateFolderModal.vue";
import EmptyState from "../components/EmptyState.vue";
import ErrorState from "../components/ErrorState.vue";
import FileBreadcrumb from "../components/FileBreadcrumb.vue";
import FileDetailsDrawer from "../components/FileDetailsDrawer.vue";
import FileTable from "../components/FileTable.vue";
import PageHeader from "../components/PageHeader.vue";
import UploadConfirmModal from "../components/UploadConfirmModal.vue";
import { useFileFilter } from "../composables/useFileFilter";
import { api, asApiError } from "../services/tauri";
import { useConnectionStore } from "../stores/connection";
import { useFilesStore } from "../stores/files";
import type { ConflictInfo, FileEntry, LocalFileInfo } from "../types/contracts";
import { toMessage } from "../utils/errorMessages";
import { describeDeleteFailures } from "../utils/deleteSummary";
import { describePickedFiles } from "../utils/pickSummary";
import { filterByName } from "../utils/filter";
import { notifyError } from "../utils/notifyError";

const FilePreviewModal = defineAsyncComponent(() => import("../components/FilePreviewModal.vue"));

const connection = useConnectionStore();
const files = useFilesStore();
const router = useRouter();
const message = useMessage();
const dialog = useDialog();

const showCreateFolder = ref(false);
const showDetails = ref(false);
const detailsEntry = ref<FileEntry | null>(null);
const showPreview = ref(false);
const previewEntry = ref<FileEntry | null>(null);
const selectedKey = ref<string | null>(null);
const selectedKeys = ref<string[]>([]);
const deleting = ref(false);
const showUpload = ref(false);
const uploadFiles = ref<LocalFileInfo[]>([]);
const uploadConflicts = ref<ConflictInfo[]>([]);
const uploadPrefix = ref("");
const uploading = ref(false);
const fileFilter = useFileFilter();
const hasBucket = computed(() => Boolean(connection.summary?.bucket));
const visibleEntries = computed(() => filterByName(files.sortedEntries, fileFilter.value));

watch(fileFilter, () => {
  selectedKey.value = null;
  selectedKeys.value = [];
});

watch(
  () => files.prefix,
  () => {
    fileFilter.value = "";
    selectedKey.value = null;
    selectedKeys.value = [];
  },
);

function ensureLoaded() {
  if (!connection.isConnected || !hasBucket.value || files.loading) {
    return;
  }
  // Reload on page entry so uploads that finished on another page are reflected.
  void files.load(files.prefix);
}

onMounted(ensureLoaded);
watch(() => connection.isConnected, ensureLoaded);
watch(
  () => connection.summary?.bucket,
  (bucket) => {
    showPreview.value = false;
    previewEntry.value = null;
    showDetails.value = false;
    detailsEntry.value = null;
    showUpload.value = false;
    selectedKey.value = null;
    selectedKeys.value = [];
    if (!bucket) {
      files.clear();
      return;
    }
    void files.load("");
  },
);

function handleOpen(entry: FileEntry) {
  selectedKey.value = entry.key;
  if (entry.kind === "directory") {
    void files.enter(entry.name);
    selectedKey.value = null;
    selectedKeys.value = [];
  } else {
    openDetails(entry);
  }
}

function openDetails(entry: FileEntry) {
  detailsEntry.value = entry;
  showDetails.value = true;
}

function handlePreview(entry: FileEntry) {
  previewEntry.value = entry;
  showPreview.value = true;
}

function handlePreviewDownload() {
  if (previewEntry.value) {
    void handleDownload(previewEntry.value);
  }
}

async function handleDownload(entry: FileEntry) {
  try {
    const target = await api.pickDownloadPath(entry.name);
    if (!target) {
      return;
    }
    await api.enqueueDownload(entry.key, target.path, target.targetExists);
    message.success("已加入传输列表");
  } catch (cause) {
    const error = asApiError(cause);
    notifyError(message, error.code, toMessage(error.code, "下载任务创建失败").title);
  }
}

function toggleSelect(key: string) {
  if (selectedKeys.value.includes(key)) {
    selectedKeys.value = selectedKeys.value.filter((item) => item !== key);
  } else {
    selectedKeys.value = [...selectedKeys.value, key];
  }
}

function toggleSelectAll(checked: boolean) {
  selectedKeys.value = checked
    ? visibleEntries.value.filter((entry) => entry.kind === "file").map((entry) => entry.key)
    : [];
}

function requestDelete(keys: string[]) {
  if (keys.length === 0 || deleting.value) {
    return;
  }
  const entries = files.entries.filter((entry) => keys.includes(entry.key));
  const names = entries.map((entry) => entry.name);
  const directoryOnly =
    entries.length === keys.length && entries.every((entry) => entry.kind === "directory");
  const preview = names.slice(0, 3).join("、") + (names.length > 3 ? ` 等 ${names.length} 个` : "");

  if (directoryOnly) {
    dialog.warning({
      title: "删除目录",
      content: `仅能删除空目录：删除前会检查目录「${preview || "所选目录"}」中是否还有文件。此操作不可恢复。`,
      positiveText: "删除",
      negativeText: "取消",
      onPositiveClick: () => {
        void performDelete(keys);
      },
    });
    return;
  }

  dialog.warning({
    title: "删除文件",
    content: `将永久删除 ${keys.length} 个文件：${preview || "所选文件"}。此操作不可恢复。`,
    positiveText: "删除",
    negativeText: "取消",
    onPositiveClick: () => {
      void performDelete(keys);
    },
  });
}

async function performDelete(keys: string[]) {
  if (deleting.value) {
    return;
  }
  const singleDirectory = keys.length === 1 && keys[0].endsWith("/");
  deleting.value = true;
  try {
    const result = await api.deleteObjects(keys);
    if (result.deleted.length > 0) {
      message.success(singleDirectory ? "已删除目录" : `已删除 ${result.deleted.length} 个文件`);
    }
    if (result.failed.length > 0) {
      const detail = describeDeleteFailures(result.failed);
      message.error(
        singleDirectory
          ? `目录删除失败：${detail}`
          : `${result.failed.length} 个文件删除失败：${detail}`,
      );
    }
    selectedKeys.value = [];
    selectedKey.value = null;
    await files.refresh();
  } catch (cause) {
    const error = asApiError(cause);
    notifyError(message, error.code, toMessage(error.code, "删除文件失败").title);
  } finally {
    deleting.value = false;
  }
}

function handleDeleteEntry(entry: FileEntry) {
  requestDelete([entry.key]);
}

function handleNavigate(prefix: string) {
  selectedKey.value = null;
  selectedKeys.value = [];
  void files.navigateTo(prefix);
}

async function handleRefresh() {
  selectedKey.value = null;
  selectedKeys.value = [];
  await files.refresh();
}

async function handleCreated() {
  message.success("文件夹创建成功");
  await files.refresh();
}

async function handleUpload() {
  try {
    const picked = await api.pickUploadFiles();
    if (picked.rejected.length > 0) {
      message.warning(describePickedFiles(picked.rejected));
    }
    if (picked.files.length === 0) {
      return;
    }
    const conflicts = await api.checkUploadConflicts(
      files.prefix,
      picked.files.map((file) => file.name),
    );
    uploadFiles.value = picked.files;
    uploadConflicts.value = conflicts;
    uploadPrefix.value = files.prefix;
    showUpload.value = true;
  } catch (cause) {
    const error = asApiError(cause);
    notifyError(message, error.code, toMessage(error.code, "无法选择上传文件").title);
  }
}

async function handleUploadConfirm(overwriteNames: string[]) {
  uploading.value = true;
  try {
    const result = await api.enqueueUploads(
      uploadFiles.value.map((file) => file.path),
      uploadPrefix.value,
      overwriteNames,
    );
    if (result.taskIds.length > 0) {
      message.success("已加入传输列表");
    }
    if (result.skipped.length > 0) {
      message.info(`${result.skipped.length} 个文件已跳过`);
    }
    if (result.failed.length > 0) {
      const first = result.failed[0];
      const detail = first.message || toMessage(first.code, "无法加入队列").title;
      message.warning(`${result.failed.length} 个文件未能加入队列，例如 ${first.name}：${detail}`);
    }
    showUpload.value = false;
  } catch (cause) {
    const error = asApiError(cause);
    notifyError(message, error.code, toMessage(error.code, "上传任务创建失败").title);
  } finally {
    uploading.value = false;
  }
}

function handleErrorRetry() {
  void files.refresh();
}

function clearFilter() {
  fileFilter.value = "";
}
</script>

<template>
  <section class="files-page page">
    <PageHeader title="全部文件" subtitle="双击或 Enter 预览，右键查看更多操作" />

    <div v-if="!connection.isConnected" class="panel state-panel">
      <EmptyState
        title="尚未连接存储空间"
        description="配置存储连接和访问密钥后即可浏览文件。"
        action-label="配置连接"
        @action="router.push('/connections')"
      >
        <template #icon><CloudOff :size="24" /></template>
      </EmptyState>
    </div>

    <div v-else-if="!hasBucket" class="panel state-panel">
      <EmptyState
        title="请选择存储桶"
        description="选择一个 Bucket 后即可浏览其中的目录与文件。"
        action-label="前往选择存储桶"
        @action="router.push('/buckets')"
      >
        <template #icon><FolderOpen :size="24" /></template>
      </EmptyState>
    </div>

    <template v-else>
      <div class="toolbar">
        <FileBreadcrumb :prefix="files.prefix" @navigate="handleNavigate" />
        <div class="toolbar-actions">
          <n-button
            v-if="selectedKeys.length > 0"
            type="error"
            secondary
            :loading="deleting"
            :disabled="deleting"
            @click="requestDelete(selectedKeys)"
          >
            <template #icon><Trash2 :size="16" /></template>
            删除选中 ({{ selectedKeys.length }})
          </n-button>
          <n-button type="primary" @click="handleUpload">
            <template #icon><Upload :size="16" /></template>
            上传文件
          </n-button>
          <n-button @click="showCreateFolder = true">
            <template #icon><FolderPlus :size="16" /></template>
            新建文件夹
          </n-button>
          <n-button
            quaternary
            circle
            aria-label="刷新文件列表"
            title="刷新"
            :loading="files.loading"
            @click="handleRefresh"
          >
            <template #icon><RefreshCw :size="16" /></template>
          </n-button>
        </div>
      </div>

      <div v-if="files.error && !files.loading" class="panel state-panel">
        <ErrorState
          title="文件列表加载失败"
          :description="toMessage(files.error.code, files.error.message).advice"
          @retry="handleErrorRetry"
        />
      </div>

      <div v-else-if="files.loading" class="panel state-panel skeleton-panel" aria-busy="true">
        <div class="skeleton-head">
          <span class="skeleton-bar name" />
          <span class="skeleton-bar small" />
          <span class="skeleton-bar medium" />
          <span class="skeleton-bar medium" />
        </div>
        <div v-for="row in 6" :key="row" class="skeleton-row">
          <span class="skeleton-bar name" />
          <span class="skeleton-bar small" />
          <span class="skeleton-bar medium" />
          <span class="skeleton-bar medium" />
        </div>
      </div>

      <div v-else-if="files.sortedEntries.length === 0" class="panel state-panel">
        <EmptyState title="这里还没有文件" description="上传文件或新建文件夹开始整理当前目录。">
          <template #icon><FolderOpen :size="24" /></template>
          <template #actions>
            <n-button type="primary" @click="handleUpload">
              <template #icon><Upload :size="16" /></template>
              上传文件
            </n-button>
            <n-button @click="showCreateFolder = true">
              <template #icon><FolderPlus :size="16" /></template>
              新建文件夹
            </n-button>
          </template>
        </EmptyState>
      </div>

      <div v-else-if="visibleEntries.length === 0" class="panel state-panel">
        <EmptyState
          title="没有匹配的文件"
          description="换个关键词，或清除筛选查看全部已加载文件。"
          action-label="清除筛选"
          @action="clearFilter"
        >
          <template #icon><FolderOpen :size="24" /></template>
        </EmptyState>
      </div>

      <template v-else>
        <FileTable
          :entries="visibleEntries"
          :sort-mode="files.sortMode"
          :selected-key="selectedKey"
          :selected-keys="selectedKeys"
          @update:sort-mode="files.setSortMode($event)"
          @toggle-select="toggleSelect"
          @toggle-select-all="toggleSelectAll"
          @select="selectedKey = $event.key"
          @open="handleOpen"
          @preview="handlePreview"
          @download="handleDownload"
          @details="openDetails"
          @delete="handleDeleteEntry"
        />
        <div class="table-footer">
          <span>
            <template v-if="fileFilter.trim()">
              筛选 {{ visibleEntries.length }} / 已加载 {{ files.entries.length }} 项
            </template>
            <template v-else> 已加载 {{ files.entries.length }} 项 </template>
            · 仅对已加载项目排序
          </span>
          <n-button
            v-if="files.nextToken"
            size="small"
            :loading="files.loadingMore"
            :disabled="files.loadingMore"
            @click="files.loadMore()"
          >
            加载更多
            <template #icon><ChevronDown :size="14" /></template>
          </n-button>
        </div>
      </template>
    </template>

    <CreateFolderModal
      v-model:show="showCreateFolder"
      :parent-prefix="files.prefix"
      @created="handleCreated"
    />
    <UploadConfirmModal
      v-model:show="showUpload"
      :target-prefix="uploadPrefix"
      :files="uploadFiles"
      :conflicts="uploadConflicts"
      :submitting="uploading"
      @confirm="handleUploadConfirm"
    />
    <FileDetailsDrawer
      v-model:show="showDetails"
      :entry="detailsEntry"
      :bucket="connection.summary?.bucket ?? ''"
    />
    <FilePreviewModal
      v-if="showPreview"
      v-model:show="showPreview"
      :entry="previewEntry"
      @download="handlePreviewDownload"
    />
  </section>
</template>

<style scoped>
.files-page {
  display: flex;
  flex-direction: column;
  min-height: 100%;
}

.skeleton-panel {
  padding: 0 16px;
}

.skeleton-head {
  display: flex;
  align-items: center;
  gap: 18px;
  height: 38px;
  border-bottom: 1px solid var(--color-border);
}

.skeleton-row {
  display: flex;
  align-items: center;
  gap: 18px;
  height: 42px;
  border-bottom: 1px solid var(--color-row-border);
}

.skeleton-row:last-child {
  border-bottom: 0;
}

.skeleton-bar {
  height: 10px;
  background: linear-gradient(
    90deg,
    var(--color-skeleton-base),
    var(--color-skeleton-highlight),
    var(--color-skeleton-base)
  );
  background-size: 200% 100%;
  border-radius: 999px;
  animation: shimmer 1.2s ease-in-out infinite;
}

.skeleton-bar.name {
  width: 34%;
}

.skeleton-bar.small {
  width: 10%;
}

.skeleton-bar.medium {
  width: 18%;
}

@keyframes shimmer {
  0% {
    background-position: 200% 0;
  }
  100% {
    background-position: -200% 0;
  }
}

.table-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 10px 2px 0;
  color: var(--color-text-muted);
  font-size: var(--font-size-muted);
}
</style>
