<script setup lang="ts">
import { NAlert, NButton, NInput, NModal, type InputInst } from "naive-ui";
import { nextTick, ref, watch } from "vue";
import { asApiError } from "../services/tauri";
import { useBucketsStore } from "../stores/buckets";
import { bucketNameError } from "../utils/bucket";
import { toMessage } from "../utils/errorMessages";

const props = defineProps<{ show: boolean }>();
const emit = defineEmits<{
  "update:show": [value: boolean];
  created: [name: string];
}>();

const store = useBucketsStore();
const name = ref("");
const error = ref("");
const loading = ref(false);
const inputRef = ref<InputInst | null>(null);

watch(
  () => props.show,
  (show) => {
    if (!show) {
      return;
    }
    name.value = "";
    error.value = "";
    void nextTick(() => inputRef.value?.focus());
  },
);

function close() {
  if (!loading.value) {
    emit("update:show", false);
  }
}

async function submit() {
  if (loading.value) {
    return;
  }
  error.value = bucketNameError(name.value);
  if (error.value) {
    return;
  }

  loading.value = true;
  try {
    const result = await store.create(name.value);
    emit("created", result.bucket.name);
    emit("update:show", false);
  } catch (cause) {
    const apiError = asApiError(cause);
    error.value =
      apiError.code === "ACCESS_DENIED"
        ? apiError.message
        : toMessage(apiError.code, apiError.message).title;
  } finally {
    loading.value = false;
  }
}
</script>

<template>
  <n-modal
    :show="show"
    preset="card"
    title="新建 Bucket"
    :style="{ width: '480px' }"
    :mask-closable="!loading"
    :close-on-esc="!loading"
    @update:show="emit('update:show', $event)"
  >
    <div class="field">
      <label class="field-label" for="bucket-name">Bucket 名称</label>
      <n-input
        id="bucket-name"
        ref="inputRef"
        v-model:value="name"
        placeholder="例如：clouddesk-test"
        :disabled="loading"
        @keyup.enter="submit"
      />
      <p v-if="error" class="field-error">{{ error }}</p>

      <n-alert type="warning" :bordered="false" class="permission-hint">
        需要在服务端创建存储桶（s3:CreateBucket 权限）。若名称已存在且归当前账号所有，会直接选中。
        无权限时可取消并手动输入已有 Bucket。
      </n-alert>
    </div>

    <template #footer>
      <div class="footer">
        <n-button :disabled="loading" @click="close">取消</n-button>
        <n-button type="primary" :loading="loading" :disabled="loading" @click="submit">
          创建并选中
        </n-button>
      </div>
    </template>
  </n-modal>
</template>

<style scoped>
.field {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.field-label {
  color: var(--color-text-muted);
  font-size: var(--font-size-muted);
}

.field-error {
  margin: 0;
  color: var(--color-danger);
  font-size: var(--font-size-muted);
}

.permission-hint {
  margin-top: 4px;
}

.footer {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}
</style>
