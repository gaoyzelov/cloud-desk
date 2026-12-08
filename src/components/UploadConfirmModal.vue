<script setup lang="ts">
import { NButton, NModal, NRadio, NRadioGroup, NTag } from "naive-ui";
import { computed, ref, watch } from "vue";
import type { ConflictInfo, LocalFileInfo } from "../types/contracts";
import { formatBytes } from "../utils/format";

const props = defineProps<{
  show: boolean;
  targetPrefix: string;
  files: LocalFileInfo[];
  conflicts: ConflictInfo[];
  submitting: boolean;
}>();

const emit = defineEmits<{
  "update:show": [value: boolean];
  confirm: [overwriteNames: string[]];
}>();

const overwrite = ref<Set<string>>(new Set());

watch(
  () => [props.show, props.conflicts] as const,
  () => {
    if (props.show) {
      overwrite.value = new Set();
    }
  },
  { immediate: true },
);

const conflictNames = computed(
  () => new Set(props.conflicts.filter((item) => item.exists).map((item) => item.name)),
);

const conflictingCount = computed(() => conflictNames.value.size);

const skippedConflicts = computed(
  () => [...conflictNames.value].filter((name) => !overwrite.value.has(name)).length,
);

const uploadCount = computed(() => props.files.length - skippedConflicts.value);

function setPolicy(name: string, policy: string) {
  const next = new Set(overwrite.value);
  if (policy === "overwrite") {
    next.add(name);
  } else {
    next.delete(name);
  }
  overwrite.value = next;
}

function setAll(overwriteAll: boolean) {
  overwrite.value = overwriteAll ? new Set(conflictNames.value) : new Set<string>();
}

function close() {
  if (!props.submitting) {
    emit("update:show", false);
  }
}

function submit() {
  if (props.submitting || uploadCount.value === 0) {
    return;
  }
  const names = [...overwrite.value].filter((name) => conflictNames.value.has(name));
  emit("confirm", names);
}
</script>

<template>
  <n-modal
    :show="show"
    preset="card"
    title="确认上传"
    :style="{ width: '620px' }"
    :mask-closable="!submitting"
    :close-on-esc="!submitting"
    @update:show="emit('update:show', $event)"
  >
    <div class="upload-body" @keyup.enter="submit">
      <p class="target">
        目标目录：<span class="mono">{{ targetPrefix || "/" }}</span>
      </p>

      <div v-if="conflictingCount > 0" class="bulk-actions">
        <span class="bulk-hint">{{ conflictingCount }} 个同名文件</span>
        <n-button size="tiny" @click="setAll(false)">全部跳过</n-button>
        <n-button size="tiny" type="primary" secondary @click="setAll(true)"> 全部覆盖 </n-button>
      </div>

      <div class="file-list">
        <div v-for="file in files" :key="file.path" class="file-row">
          <div class="file-main">
            <span class="file-name" :title="file.name">{{ file.name }}</span>
            <span class="file-size">{{ formatBytes(file.sizeBytes) }}</span>
          </div>

          <div v-if="conflictNames.has(file.name)" class="conflict-actions">
            <n-tag size="small" type="warning" :bordered="false"> 同名文件已存在 </n-tag>
            <n-radio-group
              size="small"
              :value="overwrite.has(file.name) ? 'overwrite' : 'skip'"
              @update:value="setPolicy(file.name, $event)"
            >
              <n-radio value="skip">跳过</n-radio>
              <n-radio value="overwrite">覆盖</n-radio>
            </n-radio-group>
          </div>
          <div v-else class="conflict-actions">
            <n-tag size="small" type="success" :bordered="false">新文件</n-tag>
          </div>
        </div>
      </div>
    </div>

    <template #footer>
      <div class="footer">
        <n-button :disabled="submitting" @click="close">取消</n-button>
        <n-button
          type="primary"
          :loading="submitting"
          :disabled="submitting || uploadCount === 0"
          @click="submit"
        >
          开始上传 ({{ uploadCount }})
        </n-button>
      </div>
    </template>
  </n-modal>
</template>

<style scoped>
.upload-body {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.target {
  margin: 0;
  color: var(--color-text-muted);
  font-size: var(--font-size-muted);
}

.bulk-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}

.bulk-hint {
  margin-right: auto;
  color: var(--color-warning);
  font-size: var(--font-size-muted);
}

.file-list {
  max-height: 320px;
  overflow: auto;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
}

.file-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  min-height: 48px;
  padding: 8px 12px;
  border-bottom: 1px solid var(--color-border);
}

.file-row:last-child {
  border-bottom: 0;
}

.file-main {
  display: flex;
  min-width: 0;
  flex-direction: column;
}

.file-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.file-size {
  color: var(--color-text-muted);
  font-size: var(--font-size-muted);
}

.conflict-actions {
  display: flex;
  flex: none;
  align-items: center;
  gap: 10px;
}

.footer {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}
</style>
