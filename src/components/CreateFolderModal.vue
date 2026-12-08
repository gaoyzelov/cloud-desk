<script setup lang="ts">
import { NButton, NInput, NModal, type InputInst } from "naive-ui";
import { nextTick, ref, watch } from "vue";
import { api, asApiError } from "../services/tauri";
import { toMessage } from "../utils/errorMessages";

const props = defineProps<{
  show: boolean;
  parentPrefix: string;
}>();

const emit = defineEmits<{
  "update:show": [value: boolean];
  created: [];
}>();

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
  if (loading.value) {
    return;
  }
  emit("update:show", false);
}

function validate(value: string): string {
  if (!value) {
    return "请填写文件夹名称";
  }
  if (value === "." || value === "..") {
    return "文件夹名称不能为 . 或 ..";
  }
  if (value.includes("/") || value.includes("\\")) {
    return "文件夹名称不能包含 / 或 \\";
  }
  if ([...value].some((char) => char.charCodeAt(0) < 32)) {
    return "文件夹名称不能包含控制字符";
  }
  if (value.length > 1024) {
    return "文件夹名称过长";
  }
  return "";
}

async function submit() {
  if (loading.value) {
    return;
  }
  error.value = validate(name.value);
  if (error.value) {
    return;
  }

  loading.value = true;
  try {
    await api.createDirectory(props.parentPrefix, name.value);
    emit("created");
    emit("update:show", false);
  } catch (cause) {
    const apiError = asApiError(cause);
    error.value =
      apiError.code === "OBJECT_CONFLICT"
        ? "当前目录已存在同名文件夹"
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
    title="新建文件夹"
    class="create-folder-modal"
    :style="{ width: '420px' }"
    :mask-closable="!loading"
    :close-on-esc="!loading"
    @update:show="emit('update:show', $event)"
  >
    <div class="field">
      <label class="field-label" for="folder-name">文件夹名称</label>
      <n-input
        id="folder-name"
        ref="inputRef"
        v-model:value="name"
        placeholder="例如：项目资料"
        :disabled="loading"
        @keyup.enter="submit"
      />
      <p v-if="error" class="field-error">{{ error }}</p>
    </div>

    <template #footer>
      <div class="footer">
        <n-button :disabled="loading" @click="close">取消</n-button>
        <n-button type="primary" :loading="loading" :disabled="loading" @click="submit">
          创建
        </n-button>
      </div>
    </template>
  </n-modal>
</template>

<style scoped>
.field {
  display: flex;
  flex-direction: column;
  gap: 6px;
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

.footer {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}
</style>
