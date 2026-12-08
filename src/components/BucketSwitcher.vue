<script setup lang="ts">
import { Boxes, Check, ChevronDown, RefreshCw, Search, Settings } from "@lucide/vue";
import { NSpin, useMessage } from "naive-ui";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useRouter } from "vue-router";
import { useBucketSwitch } from "../composables/useBucketSwitch";
import { asApiError } from "../services/tauri";
import { useBucketsStore } from "../stores/buckets";
import { useConnectionStore } from "../stores/connection";
import { isBucketListUnavailable } from "../utils/bucket";
import { toMessage } from "../utils/errorMessages";
import { filterByName } from "../utils/filter";
import { notifyError } from "../utils/notifyError";

const router = useRouter();
const message = useMessage();
const buckets = useBucketsStore();
const connection = useConnectionStore();
const { openBucket } = useBucketSwitch();

const root = ref<HTMLElement | null>(null);
const searchInput = ref<HTMLInputElement | null>(null);
const optionsRef = ref<HTMLElement | null>(null);
const show = ref(false);
const query = ref("");

const current = computed(() => connection.summary?.bucket ?? "未选择 Bucket");
const filtered = computed(() => filterByName(buckets.buckets, query.value));
const accessDenied = computed(() => isBucketListUnavailable(buckets.error?.code));

async function refresh() {
  try {
    await buckets.refresh();
  } catch (cause) {
    const error = asApiError(cause);
    if (!isBucketListUnavailable(error.code)) {
      notifyError(message, error.code, toMessage(error.code, "获取存储桶列表失败").title);
    }
  }
}

async function toggle() {
  if (!connection.isConnected) {
    void router.push("/connections");
    return;
  }
  show.value = !show.value;
  if (!show.value) {
    return;
  }
  if (!buckets.loaded) {
    await refresh();
  }
  await nextTick();
  optionsRef.value?.querySelector(".bucket-option.current")?.scrollIntoView({ block: "nearest" });
  searchInput.value?.focus();
}

function close() {
  show.value = false;
  query.value = "";
}

function choose(name: string) {
  close();
  if (name !== current.value) {
    openBucket(name);
  }
}

function manage() {
  close();
  void router.push("/buckets");
}

function onDocumentClick(event: MouseEvent) {
  if (!show.value) {
    return;
  }
  if (!root.value?.contains(event.target as Node)) {
    close();
  }
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === "Escape") {
    close();
  }
}

watch(
  () => connection.summary?.bucket,
  () => close(),
);

onMounted(() => {
  document.addEventListener("click", onDocumentClick);
});
onBeforeUnmount(() => {
  document.removeEventListener("click", onDocumentClick);
});
</script>

<template>
  <div ref="root" class="bucket-wrap" @keydown="onKeydown">
    <button
      type="button"
      class="bucket-switcher"
      :disabled="!connection.isConnected"
      :aria-expanded="show"
      aria-haspopup="true"
      title="切换存储桶"
      @click="toggle"
    >
      <Boxes :size="15" />
      <span class="bucket-name">{{ current }}</span>
      <ChevronDown :size="14" class="chevron" />
    </button>

    <div v-if="show" class="bucket-popover">
      <label class="popover-search">
        <Search :size="14" />
        <input ref="searchInput" v-model="query" placeholder="搜索存储桶" aria-label="搜索存储桶" />
      </label>

      <n-spin :show="buckets.loading">
        <div v-if="accessDenied" class="popover-note">
          {{
            buckets.error?.code === "LIST_BUCKETS_UNSUPPORTED"
              ? "当前服务不支持列举存储桶。"
              : "当前账号没有列出存储桶的权限。"
          }}
          <button type="button" @click="manage">手动打开已有 Bucket</button>
        </div>
        <div v-else-if="filtered.length === 0" class="popover-note">
          {{ buckets.loaded ? "没有匹配的存储桶" : "暂未获取到存储桶" }}
        </div>
        <div v-else ref="optionsRef" class="bucket-options">
          <button
            v-for="bucket in filtered"
            :key="bucket.name"
            type="button"
            class="bucket-option"
            :class="{ current: bucket.name === current }"
            @click="choose(bucket.name)"
          >
            <Boxes :size="14" />
            <span>{{ bucket.name }}</span>
            <Check v-if="bucket.name === current" :size="14" class="check" />
          </button>
        </div>
      </n-spin>

      <div class="popover-footer">
        <button type="button" @click="manage">
          <Settings :size="14" />
          管理存储桶
        </button>
        <button type="button" @click="refresh">
          <RefreshCw :size="14" />
          刷新
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.bucket-wrap {
  position: relative;
  min-width: 0;
}

.bucket-switcher {
  display: flex;
  align-items: center;
  gap: 7px;
  max-width: 280px;
  height: 32px;
  padding: 0 10px;
  color: var(--color-text-muted);
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  font: inherit;
  font-size: var(--font-size-table);
  cursor: pointer;
}

.bucket-switcher:hover:not(:disabled) {
  border-color: var(--color-border-strong);
  background: var(--color-surface-muted);
}

.bucket-switcher:disabled {
  cursor: default;
  opacity: 0.62;
}

.bucket-name {
  overflow: hidden;
  color: var(--color-text);
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.chevron {
  flex: none;
}

.bucket-popover {
  position: absolute;
  top: 40px;
  left: 0;
  z-index: 30;
  width: min(300px, calc(100vw - 32px));
  padding: 10px;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-lg);
  box-shadow: var(--shadow-pop);
}

.popover-search {
  display: flex;
  align-items: center;
  gap: 7px;
  height: 32px;
  margin-bottom: 8px;
  padding: 0 10px;
  color: var(--color-text-muted);
  background: var(--color-surface-muted);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
}

.popover-search:focus-within {
  border-color: var(--color-primary);
}

.popover-search input {
  width: 100%;
  min-width: 0;
  padding: 0;
  color: var(--color-text);
  background: transparent;
  border: 0;
  outline: 0;
  font-size: var(--font-size-table);
}

.bucket-options {
  display: flex;
  flex-direction: column;
  gap: 1px;
  max-height: 260px;
  overflow: auto;
}

.bucket-option {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 34px;
  padding: 0 8px;
  color: var(--color-text-2);
  font: inherit;
  font-size: var(--font-size-table);
  text-align: left;
  background: transparent;
  border: 0;
  border-radius: var(--radius-sm);
  cursor: pointer;
}

.bucket-option:hover {
  background: var(--color-surface-muted);
}

.bucket-option span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.check {
  margin-left: auto;
  color: var(--color-primary);
}

.popover-note {
  padding: 12px 8px;
  color: var(--color-text-muted);
  font-size: var(--font-size-muted);
  line-height: 1.6;
}

.popover-note button {
  padding: 0;
  color: var(--color-primary);
  font: inherit;
  background: transparent;
  border: 0;
  cursor: pointer;
}

.popover-footer {
  display: flex;
  justify-content: space-between;
  gap: 8px;
  margin-top: 8px;
  padding-top: 8px;
  border-top: 1px solid var(--color-border);
}

.popover-footer button {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 0;
  color: var(--color-primary);
  font: inherit;
  font-size: var(--font-size-muted);
  background: transparent;
  border: 0;
  cursor: pointer;
}
</style>
