<script setup lang="ts">
import { ChevronRight, Eye, EyeOff, Plug, Save } from "@lucide/vue";
import { NAlert, NButton, NCheckbox, NForm, NFormItem, NInput, NSelect, useDialog } from "naive-ui";
import { computed, ref, watch } from "vue";
import type { ConnectionInput, ConnectionSummary, Diagnostic, Provider } from "../types/contracts";

const props = withDefaults(
  defineProps<{
    summary: ConnectionSummary | null;
    testing: boolean;
    saving: boolean;
    saveBlocked: boolean;
    diagnostic: Diagnostic | null;
    submitLabel?: string;
    providerLocked?: boolean;
  }>(),
  {
    submitLabel: "保存并连接",
    providerLocked: false,
  },
);

const emit = defineEmits<{
  test: [input: ConnectionInput];
  save: [input: ConnectionInput];
  "invalidate-test": [];
}>();

const dialog = useDialog();
const busy = computed(() => props.testing || props.saving);

function markEdited() {
  emit("invalidate-test");
}

const endpoint = ref("");
const connectionName = ref("");
const provider = ref<Provider>("minio");
const providerOptions: Array<{ label: string; value: Provider }> = [
  { label: "MinIO", value: "minio" },
  { label: "阿里云 OSS", value: "aliyunOss" },
];
const region = ref("");
const accessKey = ref("");
const secretKey = ref("");
const allowHttp = ref(false);
const showSecret = ref(false);
const showAdvanced = ref(false);
const localError = ref("");

function onProviderChange() {
  // The region field may still hold the previous provider's value (MinIO
  // defaults to us-east-1), and the backend treats any non-empty value as
  // explicit, which would override OSS host derivation and break signing.
  region.value = "";
  markEdited();
}

watch(
  () => props.summary,
  (summary) => {
    if (!summary) {
      return;
    }
    endpoint.value = summary.endpoint;
    connectionName.value = summary.name;
    provider.value = summary.provider ?? "minio";
    region.value = summary.region;
    allowHttp.value = summary.allowInsecureHttp;
  },
  { immediate: true },
);

function buildInput(): ConnectionInput | null {
  localError.value = "";
  if (!endpoint.value.trim()) {
    localError.value = "请填写服务地址";
    return null;
  }

  const hasAccessKey = accessKey.value.trim().length > 0;
  const hasSecretKey = secretKey.value.trim().length > 0;
  if (hasAccessKey !== hasSecretKey) {
    localError.value = "Access Key 与 Secret Key 必须同时填写";
    return null;
  }

  return {
    id: props.summary?.id ?? null,
    name: connectionName.value.trim() || null,
    provider: provider.value,
    endpoint: endpoint.value.trim(),
    region: region.value.trim(),
    accessKey: hasAccessKey ? accessKey.value.trim() : null,
    secretKey: hasSecretKey ? secretKey.value.trim() : null,
    allowInsecureHttp: allowHttp.value,
  };
}

function submit(mode: "test" | "save") {
  if (busy.value) {
    return;
  }
  const input = buildInput();
  if (!input) {
    return;
  }
  if (mode === "test") {
    emit("test", input);
  } else {
    emit("save", input);
  }
}

function toggleHttp(checked: boolean) {
  if (!checked) {
    allowHttp.value = false;
    markEdited();
    return;
  }
  allowHttp.value = false;
  dialog.warning({
    title: "允许 HTTP 连接",
    content: "HTTP 会明文传输访问凭证，仅应在可信的本地开发环境中使用。",
    positiveText: "继续允许",
    negativeText: "取消",
    onPositiveClick: () => {
      allowHttp.value = true;
      markEdited();
    },
  });
}

function clearSecret() {
  secretKey.value = "";
}

defineExpose({ clearSecret });
</script>

<template>
  <n-form label-placement="top" class="connection-form" @submit.prevent>
    <div class="form-grid">
      <n-form-item label="连接名称">
        <n-input
          v-model:value="connectionName"
          :placeholder="props.summary ? props.summary.name : '例如：公司 MinIO'"
          :disabled="busy"
          autocomplete="off"
          @update:value="markEdited"
        />
      </n-form-item>

      <n-form-item label="服务商">
        <n-select
          v-model:value="provider"
          :options="providerOptions"
          :disabled="busy || providerLocked"
          :title="providerLocked ? '编辑时不能更改服务商，如需切换请新建连接' : undefined"
          @update:value="onProviderChange"
        />
      </n-form-item>

      <n-form-item label="服务地址" class="span-2">
        <n-input
          v-model:value="endpoint"
          :placeholder="
            provider === 'aliyunOss' ? 'oss-cn-shenzhen.aliyuncs.com' : 'https://minio.example.com'
          "
          :disabled="busy"
          autocomplete="off"
          @update:value="markEdited"
        />
      </n-form-item>

      <n-form-item label="Access Key">
        <n-input
          v-model:value="accessKey"
          placeholder="已保存时可留空"
          :disabled="busy"
          autocomplete="off"
          @update:value="markEdited"
        />
      </n-form-item>

      <n-form-item label="Secret Key">
        <n-input
          v-model:value="secretKey"
          :type="showSecret ? 'text' : 'password'"
          placeholder="已保存时可留空"
          :disabled="busy"
          autocomplete="new-password"
          @update:value="markEdited"
        >
          <template #suffix>
            <button
              type="button"
              class="secret-toggle"
              :aria-label="showSecret ? '隐藏 Secret Key' : '显示 Secret Key'"
              :title="showSecret ? '隐藏 Secret Key' : '显示 Secret Key'"
              @click="showSecret = !showSecret"
            >
              <EyeOff v-if="showSecret" :size="16" />
              <Eye v-else :size="16" />
            </button>
          </template>
        </n-input>
      </n-form-item>
    </div>

    <p v-if="provider === 'aliyunOss'" class="advanced-hint">
      OSS 只接受虚拟托管访问；保存时会自动把 oss-{region}.aliyuncs.com 转换为
      s3.oss-{region}.aliyuncs.com。自定义域名需配置泛域名 CNAME。
    </p>

    <button
      type="button"
      class="advanced-toggle"
      :aria-expanded="showAdvanced"
      @click="showAdvanced = !showAdvanced"
    >
      <ChevronRight :size="15" class="advanced-chevron" :class="{ open: showAdvanced }" />
      高级设置
    </button>

    <div v-if="showAdvanced" class="advanced-panel">
      <n-form-item label="Region（可选）" class="advanced-field">
        <n-input
          v-model:value="region"
          placeholder="us-east-1"
          :disabled="busy"
          autocomplete="off"
          @update:value="markEdited"
        />
      </n-form-item>
      <p class="advanced-hint">
        {{
          provider === "aliyunOss"
            ? "例如 cn-shenzhen；留空则从服务地址推导。"
            : "留空使用 us-east-1；自建 MinIO 配置了特定 Region 时请填写。"
        }}
      </p>
    </div>

    <p class="bucket-hint">保存后前往「存储桶」页面选择要打开的 Bucket。</p>

    <n-checkbox :checked="allowHttp" :disabled="busy" @update:checked="toggleHttp">
      允许 HTTP 连接（仅用于可信的本地开发环境）
    </n-checkbox>

    <p v-if="localError" class="local-error">{{ localError }}</p>

    <n-alert
      v-if="diagnostic"
      class="diagnostic"
      :type="
        diagnostic.ok
          ? diagnostic.code === 'ACCESS_DENIED' || diagnostic.code === 'LIST_BUCKETS_UNSUPPORTED'
            ? 'warning'
            : 'success'
          : 'error'
      "
      :title="diagnostic.message"
    >
      <details v-if="diagnostic.detail" class="diagnostic-detail">
        <summary>技术详情</summary>
        <pre>{{ diagnostic.detail }}</pre>
      </details>
    </n-alert>

    <div class="actions">
      <n-button :loading="testing" :disabled="busy" @click="submit('test')">
        <template #icon><Plug :size="16" /></template>
        测试连接
      </n-button>
      <n-button
        type="primary"
        :loading="saving"
        :disabled="busy || saveBlocked"
        :title="saveBlocked ? '请先测试连接，测试通过后才能保存' : undefined"
        @click="submit('save')"
      >
        <template #icon><Save :size="16" /></template>
        {{ submitLabel }}
      </n-button>
    </div>
  </n-form>
</template>

<style scoped>
.connection-form {
  display: flex;
  width: 100%;
  flex-direction: column;
  gap: 16px;
}

.form-grid {
  display: grid;
  /* minmax(0, 1fr) keeps long values (endpoints, keys) from widening a
     column and squeezing its neighbour. */
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  gap: 0 20px;
}

.span-2 {
  grid-column: span 2;
}

/* No wide-viewport column count: this form only renders inside the 560px
   connection drawer, so a viewport-based 4-column rule would crush the
   fields when the window is maximised. */
@media (max-width: 720px) {
  .form-grid {
    grid-template-columns: 1fr;
  }

  .span-2 {
    grid-column: span 1;
  }
}

.secret-toggle {
  display: grid;
  place-items: center;
  padding: 0;
  color: var(--color-text-muted);
  background: transparent;
  border: 0;
  cursor: pointer;
}

.secret-toggle:hover {
  color: var(--color-primary);
}

.advanced-toggle {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  align-self: flex-start;
  padding: 2px 0;
  color: var(--color-text-muted);
  font: inherit;
  font-size: var(--font-size-muted);
  background: transparent;
  border: 0;
  cursor: pointer;
}

.advanced-toggle:hover {
  color: var(--color-primary);
}

.advanced-chevron {
  transition: transform 140ms ease;
}

.advanced-chevron.open {
  transform: rotate(90deg);
}

.advanced-panel {
  width: 100%;
  max-width: 420px;
  padding: 14px 16px 10px;
  background: var(--color-bg);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
}

.advanced-panel :deep(.n-form-item) {
  margin-bottom: 4px;
}

.advanced-hint,
.bucket-hint {
  margin: 0;
  color: var(--color-text-muted);
  font-size: var(--font-size-muted);
}

.local-error {
  margin: 0;
  color: var(--color-danger);
  font-size: var(--font-size-muted);
}

.diagnostic {
  margin-top: 4px;
}

.diagnostic-detail {
  margin-top: 8px;
  color: var(--color-text-muted);
  font-size: var(--font-size-muted);
}

.diagnostic-detail pre {
  margin: 6px 0 0;
  overflow: auto;
  font-family: var(--font-mono);
  white-space: pre-wrap;
  word-break: break-word;
}

.actions {
  display: flex;
  align-items: center;
  gap: 12px;
  padding-top: 4px;
}
</style>
