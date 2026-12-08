<script setup lang="ts">
import { ArrowRight, Boxes, ChevronDown, Plus, RefreshCw, Search, Trash2 } from "@lucide/vue";
import { NAlert, NButton, NInput, NSpin, NTag, useDialog, useMessage } from "naive-ui";
import { computed, onMounted, ref, watch } from "vue";
import { useRouter } from "vue-router";
import CreateBucketModal from "../components/CreateBucketModal.vue";
import EmptyState from "../components/EmptyState.vue";
import ErrorState from "../components/ErrorState.vue";
import PageHeader from "../components/PageHeader.vue";
import { useBucketSwitch } from "../composables/useBucketSwitch";
import { asApiError } from "../services/tauri";
import { useBucketsStore } from "../stores/buckets";
import { useConnectionStore } from "../stores/connection";
import { bucketNameError, isBucketListUnavailable } from "../utils/bucket";
import { toMessage } from "../utils/errorMessages";
import { notifyError } from "../utils/notifyError";
import { filterByName } from "../utils/filter";

const connection = useConnectionStore();
const buckets = useBucketsStore();
const router = useRouter();
const message = useMessage();
const dialog = useDialog();
const { opening, openBucket } = useBucketSwitch();

const showCreate = ref(false);
const showManual = ref(false);
const bucketFilter = ref("");
const manualBucket = ref("");
const manualError = ref("");
const accessDenied = computed(() => isBucketListUnavailable(buckets.error?.code));
const filteredBuckets = computed(() => {
  const list = filterByName(buckets.buckets, bucketFilter.value);
  const currentName = connection.summary?.bucket;
  return [...list].sort((left, right) => {
    if (left.name === currentName) {
      return -1;
    }
    if (right.name === currentName) {
      return 1;
    }
    return 0;
  });
});

function clearBucketFilter() {
  bucketFilter.value = "";
}

watch(accessDenied, (denied) => {
  if (denied) {
    showManual.value = true;
  }
});

async function refresh() {
  if (!connection.isConnected) {
    return;
  }
  try {
    await buckets.refresh();
    manualError.value = "";
  } catch (cause) {
    const error = asApiError(cause);
    if (!isBucketListUnavailable(error.code)) {
      notifyError(message, error.code, toMessage(error.code, "获取存储桶列表失败").title);
    }
  }
}

onMounted(() => {
  void refresh();
});
watch(
  () => connection.isConnected,
  (connected) => {
    if (connected) {
      void refresh();
    }
  },
);

function removeBucket(name: string) {
  if (opening.value) {
    return;
  }
  dialog.warning({
    title: "删除 Bucket",
    content: `仅能删除空 Bucket：删除前会检查桶内是否还有对象。删除 ${name} 后不可恢复，是否继续？`,
    positiveText: "删除",
    negativeText: "取消",
    onPositiveClick: async () => {
      try {
        const summary = await buckets.remove(name);
        message.success(`已删除存储桶 ${name}`);
        if (summary) {
          message.info("当前存储桶已被删除，请重新选择");
        }
      } catch (cause) {
        const error = asApiError(cause);
        notifyError(message, error.code, toMessage(error.code, error.message).title);
      }
    },
  });
}

function openManual() {
  manualError.value = bucketNameError(manualBucket.value);
  if (manualError.value) {
    return;
  }
  openBucket(manualBucket.value);
}

async function handleCreated(name: string) {
  message.success(`存储桶 ${name} 已创建`);
  try {
    await buckets.refresh();
  } catch {
    // The newly created bucket is still selected even if the refresh fails.
  }
  openBucket(name);
}
</script>

<template>
  <section class="buckets-page page">
    <PageHeader title="存储桶" subtitle="管理当前连接下的存储桶">
      <n-button
        quaternary
        circle
        aria-label="刷新存储桶列表"
        title="刷新"
        :loading="buckets.loading"
        :disabled="!connection.isConnected"
        @click="refresh"
      >
        <template #icon><RefreshCw :size="16" /></template>
      </n-button>
      <n-button type="primary" :disabled="!connection.isConnected" @click="showCreate = true">
        <template #icon><Plus :size="16" /></template>
        新建 Bucket
      </n-button>
    </PageHeader>

    <div v-if="!connection.isConnected" class="panel state-panel">
      <EmptyState
        title="尚未连接存储空间"
        description="配置存储连接后即可查看存储桶列表。"
        action-label="配置连接"
        @action="router.push('/connections')"
      >
        <template #icon><Boxes :size="24" /></template>
      </EmptyState>
    </div>

    <template v-else>
      <n-alert v-if="accessDenied" type="warning" :bordered="false" class="bucket-alert">
        <template v-if="buckets.error?.code === 'LIST_BUCKETS_UNSUPPORTED'">
          当前服务不支持列举存储桶，请手动输入 Bucket 名称。 浏览、上传、下载等核心功能不受影响。
        </template>
        <template v-else>
          当前账号没有列出存储桶的权限，可手动输入已有 Bucket 名称。
          浏览、上传、下载等核心功能不需要 ListBuckets 权限。
        </template>
      </n-alert>

      <div class="list-toolbar">
        <label class="bucket-search">
          <Search :size="14" />
          <input v-model="bucketFilter" placeholder="筛选存储桶" aria-label="筛选存储桶" />
        </label>
      </div>

      <n-spin :show="buckets.loading">
        <div
          v-if="buckets.loaded && buckets.buckets.length === 0 && !accessDenied"
          class="panel state-panel"
        >
          <EmptyState
            title="暂无存储桶"
            description="可以新建一个 Bucket，或手动输入已有名称。"
            action-label="新建 Bucket"
            @action="showCreate = true"
          >
            <template #icon><Boxes :size="24" /></template>
          </EmptyState>
        </div>

        <div v-else-if="buckets.error && !accessDenied" class="panel state-panel">
          <ErrorState
            title="存储桶列表加载失败"
            :description="toMessage(buckets.error.code, buckets.error.message).advice"
            @retry="refresh"
          />
        </div>

        <div
          v-else-if="buckets.buckets.length > 0 && filteredBuckets.length === 0"
          class="panel state-panel"
        >
          <EmptyState
            title="没有匹配的存储桶"
            description="换个关键词，或清除筛选查看全部存储桶。"
            action-label="清除筛选"
            @action="clearBucketFilter"
          >
            <template #icon><Boxes :size="24" /></template>
          </EmptyState>
        </div>

        <div v-else-if="filteredBuckets.length > 0" class="panel bucket-list">
          <div
            v-for="bucket in filteredBuckets"
            :key="bucket.name"
            class="bucket-row"
            :class="{ current: connection.summary?.bucket === bucket.name }"
          >
            <button
              type="button"
              class="bucket-main"
              :disabled="opening"
              @click="openBucket(bucket.name)"
            >
              <span class="bucket-icon"><Boxes :size="17" /></span>
              <span class="bucket-name">{{ bucket.name }}</span>
              <n-tag
                v-if="connection.summary?.bucket === bucket.name"
                size="small"
                type="primary"
                :bordered="false"
              >
                当前
              </n-tag>
              <ArrowRight :size="14" class="bucket-open-icon" />
            </button>
            <button
              type="button"
              class="bucket-delete"
              :aria-label="`删除存储桶 ${bucket.name}`"
              title="删除空 Bucket"
              :disabled="opening"
              @click.stop="removeBucket(bucket.name)"
            >
              <Trash2 :size="15" />
            </button>
          </div>
        </div>
      </n-spin>

      <div class="manual-open">
        <button
          type="button"
          class="manual-toggle"
          :aria-expanded="showManual"
          @click="showManual = !showManual"
        >
          <ChevronDown :size="14" :class="{ open: showManual }" />
          手动打开已有 Bucket
        </button>
        <div v-if="showManual" class="manual-body">
          <n-input
            v-model:value="manualBucket"
            placeholder="输入 Bucket 名称"
            :disabled="opening"
            @keyup.enter="openManual"
          />
          <n-button :disabled="opening" @click="openManual">
            <template #icon><ArrowRight :size="14" /></template>
            打开
          </n-button>
        </div>
        <p v-if="manualError" class="manual-error">{{ manualError }}</p>
      </div>
    </template>

    <CreateBucketModal v-model:show="showCreate" @created="handleCreated" />
  </section>
</template>

<style scoped>
.bucket-alert {
  margin-bottom: 12px;
}

.list-toolbar {
  display: flex;
  align-items: center;
  justify-content: flex-start;
  margin-bottom: 12px;
}

.bucket-search {
  display: flex;
  align-items: center;
  gap: 7px;
  width: min(260px, 100%);
  height: 32px;
  padding: 0 10px;
  color: var(--color-text-muted);
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
}

.bucket-search:focus-within {
  border-color: var(--color-primary);
}

.bucket-search input {
  width: 100%;
  min-width: 0;
  padding: 0;
  color: var(--color-text);
  background: transparent;
  border: 0;
  outline: 0;
  font: inherit;
  font-size: var(--font-size-table);
}

.bucket-list {
  overflow: hidden;
}

.bucket-row {
  display: flex;
  align-items: center;
  gap: 12px;
  min-height: 52px;
  padding: 8px 12px 8px 14px;
  border-bottom: 1px solid var(--color-row-border);
}

.bucket-row:last-child {
  border-bottom: 0;
}

.bucket-row:hover {
  background: var(--color-surface-muted);
}

.bucket-row.current {
  background: var(--color-selected);
}

.bucket-main {
  display: flex;
  flex: 1;
  align-items: center;
  gap: 10px;
  min-width: 0;
  padding: 0;
  color: var(--color-text);
  font: inherit;
  text-align: left;
  background: transparent;
  border: 0;
  cursor: pointer;
}

.bucket-main:disabled {
  cursor: progress;
  opacity: 0.7;
}

.bucket-icon {
  display: grid;
  flex: none;
  place-items: center;
  width: 30px;
  height: 30px;
  color: var(--color-text-muted);
  background: var(--color-surface-muted);
  border-radius: var(--radius-sm);
}

.bucket-row.current .bucket-icon {
  color: var(--color-primary);
  background: var(--color-selected);
}

.bucket-name {
  overflow: hidden;
  font-weight: 550;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.bucket-row :deep(.n-tag) {
  flex: none;
}

.bucket-open-icon {
  flex: none;
  margin-left: auto;
  color: var(--color-text-muted);
  opacity: 0.55;
  transition:
    color 120ms ease,
    opacity 120ms ease;
}

.bucket-row:hover .bucket-open-icon {
  color: var(--color-primary);
  opacity: 1;
}

.bucket-delete {
  display: grid;
  flex: none;
  place-items: center;
  width: 32px;
  height: 32px;
  padding: 0;
  color: var(--color-text-muted);
  background: transparent;
  border: 0;
  border-radius: var(--radius-sm);
  cursor: pointer;
}

.bucket-delete:hover {
  color: var(--color-danger);
  background: var(--color-danger-soft);
}

.manual-open {
  max-width: 760px;
  margin-top: 12px;
  padding: 12px 14px;
  background: var(--color-surface);
  border: 1px dashed var(--color-border-strong);
  border-radius: var(--radius-lg);
}

.manual-toggle {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 0;
  color: var(--color-text-muted);
  font: inherit;
  font-size: var(--font-size-muted);
  background: transparent;
  border: 0;
  cursor: pointer;
}

.manual-toggle:hover {
  color: var(--color-text);
}

.manual-toggle svg {
  transition: transform 140ms ease;
}

.manual-toggle svg.open {
  transform: rotate(180deg);
}

.manual-body {
  display: flex;
  gap: 8px;
  margin-top: 10px;
}

.manual-error {
  margin: 8px 0 0;
  color: var(--color-danger);
  font-size: var(--font-size-muted);
}
</style>
