<script setup lang="ts">
import { Download, RefreshCw, Upload, X } from "@lucide/vue";
import { NButton, NTag } from "naive-ui";
import { computed, ref } from "vue";
import type { TransferTask } from "../types/contracts";
import { formatBytes } from "../utils/format";
import { formatSpeed, taskProgress, transferStatusLabel } from "../utils/transfer";

const props = defineProps<{ task: TransferTask }>();
const emit = defineEmits<{ cancel: []; retry: [] }>();

const cancelling = ref(false);

const progress = computed(() => taskProgress(props.task));
const canCancel = computed(() => props.task.status === "queued" || props.task.status === "running");
const canRetry = computed(
  () => props.task.status === "failed" || props.task.status === "cancelled",
);

function cancel() {
  if (cancelling.value) {
    return;
  }
  cancelling.value = true;
  emit("cancel");
  window.setTimeout(() => {
    cancelling.value = false;
  }, 2000);
}
</script>

<template>
  <article class="transfer-row" :class="task.status">
    <span class="direction" :class="task.kind">
      <Upload v-if="task.kind === 'upload'" :size="16" />
      <Download v-else :size="16" />
    </span>

    <div class="transfer-main">
      <div class="name-row">
        <span class="file-name" :title="task.fileName">
          {{ task.fileName }}
        </span>
        <n-tag v-if="task.attempt > 1" size="small" :bordered="false">
          第 {{ task.attempt }} 次
        </n-tag>
      </div>
      <div class="destination" :title="task.destination">
        {{ task.destination }}
      </div>
    </div>

    <div class="transfer-progress">
      <div class="progress-row">
        <div
          class="progress-track"
          role="progressbar"
          :aria-label="`${task.fileName} 传输进度`"
          :aria-valuemin="0"
          :aria-valuemax="100"
          :aria-valuenow="progress ?? undefined"
          :aria-valuetext="progress === null ? '进度未知' : `${progress}%`"
        >
          <div
            class="progress-fill"
            :class="{
              indeterminate: progress === null,
              done: task.status === 'succeeded',
              failed: task.status === 'failed',
            }"
            :style="progress === null ? undefined : { width: `${progress}%` }"
          />
        </div>
        <span class="progress-text">
          {{ progress === null ? "—" : `${progress}%` }}
        </span>
      </div>
      <div class="meta-row">
        <span>
          {{ formatBytes(task.transferredBytes) }}
          <template v-if="task.totalBytes !== null">
            / {{ formatBytes(task.totalBytes) }}
          </template>
        </span>
        <span>{{ formatSpeed(task.speedBytesPerSec) }}</span>
        <span v-if="task.status === 'failed'" class="error-text">
          {{ task.errorMessage ?? "传输失败" }}
        </span>
      </div>
    </div>

    <span class="status-pill" :class="task.status" aria-live="polite">
      {{ transferStatusLabel(task) }}
    </span>

    <div class="transfer-actions">
      <n-button v-if="canCancel" size="small" :disabled="cancelling" @click="cancel">
        <template #icon><X :size="14" /></template>
        {{ cancelling ? "正在取消" : "取消" }}
      </n-button>
      <n-button v-else-if="canRetry" size="small" @click="emit('retry')">
        <template #icon><RefreshCw :size="14" /></template>
        重试
      </n-button>
    </div>
  </article>
</template>

<style scoped>
.transfer-row {
  display: grid;
  grid-template-columns:
    34px minmax(150px, 1.35fr) minmax(190px, 1fr) 92px
    auto;
  align-items: center;
  gap: 14px;
  padding: 11px 16px;
  border-bottom: 1px solid var(--color-row-border);
}

.transfer-row:last-child {
  border-bottom: 0;
}

.transfer-row:hover {
  background: var(--color-surface-muted);
}

.direction {
  display: grid;
  place-items: center;
  width: 30px;
  height: 30px;
  color: var(--color-primary);
  background: var(--color-selected);
  border-radius: var(--radius-md);
}

.direction.download {
  color: var(--color-success);
  background: var(--color-success-soft);
}

.transfer-main {
  min-width: 0;
}

.name-row {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.file-name {
  overflow: hidden;
  color: var(--color-text);
  font-size: var(--font-size-table);
  font-weight: 550;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.destination {
  margin-top: 2px;
  overflow: hidden;
  color: var(--color-text-muted);
  font-size: 11px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.transfer-progress {
  min-width: 0;
}

.progress-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.progress-track {
  flex: 1;
  height: 4px;
  overflow: hidden;
  background: var(--color-progress-track);
  border-radius: 999px;
}

.progress-fill {
  height: 100%;
  background: var(--color-primary);
  border-radius: inherit;
  transition: width 200ms ease;
}

.progress-fill.done {
  background: var(--color-success);
}

.progress-fill.failed {
  background: var(--color-danger);
}

.progress-fill.indeterminate {
  width: 35%;
  animation: slide 1.2s ease-in-out infinite;
}

@keyframes slide {
  0% {
    transform: translateX(-100%);
  }
  100% {
    transform: translateX(300%);
  }
}

.progress-text {
  flex: none;
  min-width: 42px;
  color: var(--color-text-muted);
  font-size: 11px;
  font-variant-numeric: tabular-nums;
  text-align: right;
}

.meta-row {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
  margin-top: 5px;
  color: var(--color-text-muted);
  font-size: 11px;
  font-variant-numeric: tabular-nums;
}

.error-text {
  color: var(--color-danger);
}

.status-pill {
  display: inline-flex;
  justify-content: center;
  width: fit-content;
  padding: 3px 8px;
  color: var(--color-text-muted);
  background: var(--color-surface-muted);
  border-radius: 999px;
  font-size: 11px;
  font-weight: 600;
  white-space: nowrap;
}

.status-pill.running {
  color: var(--color-primary);
  background: var(--color-selected);
}

.status-pill.succeeded {
  color: var(--color-success);
  background: var(--color-success-soft);
}

.status-pill.failed {
  color: var(--color-danger);
  background: var(--color-danger-soft);
}

.transfer-actions {
  display: flex;
  justify-content: flex-end;
}

@media (max-width: 900px) {
  .transfer-row {
    grid-template-columns: 30px minmax(0, 1fr) auto;
    gap: 10px;
  }

  .transfer-progress {
    grid-column: 2 / -1;
  }

  .transfer-actions {
    grid-column: 3;
    grid-row: 1;
  }
}
</style>
