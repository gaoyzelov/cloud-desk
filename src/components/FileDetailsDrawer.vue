<script setup lang="ts">
import { Copy } from "@lucide/vue";
import { NButton, NDrawer, NDrawerContent, NSpin, useMessage } from "naive-ui";
import { ref, watch } from "vue";
import FileTypeIcon from "./FileTypeIcon.vue";
import { api, asApiError } from "../services/tauri";
import type { FileEntry, ObjectDetails } from "../types/contracts";
import { toMessage } from "../utils/errorMessages";
import { formatBytes, formatDateTime } from "../utils/format";

const props = defineProps<{
  show: boolean;
  entry: FileEntry | null;
  bucket: string;
}>();

const emit = defineEmits<{ "update:show": [value: boolean] }>();

const message = useMessage();
const details = ref<ObjectDetails | null>(null);
const loading = ref(false);
const fallbackReason = ref("");
let requestId = 0;

watch(
  () => [props.show, props.entry?.key] as const,
  async ([show, key]) => {
    if (!show || !key || !props.entry) {
      requestId += 1;
      return;
    }
    const currentRequest = ++requestId;
    details.value = null;
    fallbackReason.value = "";
    loading.value = true;
    try {
      const next = await api.getObjectDetails(key);
      if (currentRequest === requestId) {
        details.value = next;
      }
    } catch (cause) {
      if (currentRequest !== requestId) {
        return;
      }
      const error = asApiError(cause);
      fallbackReason.value = toMessage(error.code, "部分字段不可获取").title;
    } finally {
      if (currentRequest === requestId) {
        loading.value = false;
      }
    }
  },
  { immediate: true },
);

async function copyKey() {
  const key = details.value?.entry.key ?? props.entry?.key;
  if (!key) {
    return;
  }
  try {
    await navigator.clipboard.writeText(key);
    message.success("已复制 Object Key");
  } catch {
    message.error("复制失败，请手动选择复制");
  }
}
</script>

<template>
  <n-drawer :show="show" :width="440" placement="right" @update:show="emit('update:show', $event)">
    <n-drawer-content title="文件详情" closable>
      <n-spin :show="loading">
        <div v-if="entry" class="details">
          <div class="details-head">
            <FileTypeIcon :name="entry.name" :kind="entry.kind" :size="22" />
            <div class="details-copy">
              <strong>{{ entry.name }}</strong>
              <span>
                {{ formatBytes((details?.entry ?? entry).sizeBytes) }} ·
                {{ details?.contentType ?? "内容类型未知" }}
              </span>
            </div>
          </div>
          <dl class="detail-list">
            <div class="detail-row">
              <dt>完整路径</dt>
              <dd class="break key-block">
                <span class="mono">{{ details?.entry.key ?? entry.key }}</span>
                <n-button size="tiny" quaternary aria-label="复制 Object Key" @click="copyKey">
                  <template #icon><Copy :size="14" /></template>
                  复制
                </n-button>
              </dd>
            </div>
            <div class="detail-row">
              <dt>存储桶</dt>
              <dd>{{ details?.bucket ?? bucket }}</dd>
            </div>
            <div class="detail-row">
              <dt>大小</dt>
              <dd>{{ formatBytes((details?.entry ?? entry).sizeBytes) }}</dd>
            </div>
            <div class="detail-row">
              <dt>修改时间</dt>
              <dd>{{ formatDateTime((details?.entry ?? entry).lastModified) }}</dd>
            </div>
            <div class="detail-row">
              <dt>内容类型</dt>
              <dd>{{ details?.contentType ?? "—" }}</dd>
            </div>
            <div class="detail-row">
              <dt>ETag</dt>
              <dd class="break">
                <span class="mono">{{ details?.etag ?? entry.etag ?? "—" }}</span>
                <span class="etag-note">不一定等于 MD5</span>
              </dd>
            </div>
          </dl>

          <p v-if="fallbackReason" class="fallback-hint">
            {{ fallbackReason }}，已显示文件列表中可用的元数据。
          </p>
        </div>
      </n-spin>
    </n-drawer-content>
  </n-drawer>
</template>

<style scoped>
.details {
  padding-top: 0;
}

.details-head {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 4px 0 14px;
  border-bottom: 1px solid var(--color-border);
}

.details-copy {
  min-width: 0;
}

.details-copy strong {
  display: block;
  overflow: hidden;
  color: var(--color-text);
  font-size: var(--font-size-table);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.details-copy span {
  display: block;
  margin-top: 1px;
  color: var(--color-text-muted);
  font-size: 11px;
}

.detail-list {
  display: flex;
  flex-direction: column;
  gap: 2px;
  margin: 0;
}

.detail-row {
  display: grid;
  grid-template-columns: 88px minmax(0, 1fr);
  gap: 12px;
  padding: 10px 0;
  border-bottom: 1px solid var(--color-border);
}

.detail-row:last-child {
  border-bottom: 0;
}

dt {
  color: var(--color-text-muted);
  font-size: var(--font-size-muted);
}

dd {
  min-width: 0;
  margin: 0;
  color: var(--color-text-2);
  font-size: var(--font-size-table);
}

.break {
  overflow-wrap: anywhere;
}

.key-block {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  justify-content: space-between;
}

.etag-note {
  display: block;
  margin-top: 2px;
  color: var(--color-text-muted);
  font-size: var(--font-size-muted);
}

.fallback-hint {
  margin: 16px 0 0;
  color: var(--color-warning);
  font-size: var(--font-size-muted);
}
</style>
