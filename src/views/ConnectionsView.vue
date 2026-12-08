<script setup lang="ts">
import {
  NAlert,
  NButton,
  NDrawer,
  NDrawerContent,
  NDropdown,
  NTag,
  useDialog,
  useMessage,
  type DropdownOption,
} from "naive-ui";
import { CloudOff, MoreHorizontal, Plus, Search } from "@lucide/vue";
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import ConnectionForm from "../components/ConnectionForm.vue";
import PageHeader from "../components/PageHeader.vue";
import { api, asApiError } from "../services/tauri";
import { useBucketsStore } from "../stores/buckets";
import { useConnectionStore } from "../stores/connection";
import { useNetworkStore } from "../stores/network";
import type { ConnectionInput, ConnectionSummary, Diagnostic } from "../types/contracts";
import { connectionStatusLabel } from "../utils/connectionStatus";
import { endpointHost } from "../utils/endpoint";
import { toMessage } from "../utils/errorMessages";
import { notifyError } from "../utils/notifyError";
import { providerDisplayName } from "../utils/provider";
import { formatRelativeTime } from "../utils/relativeTime";

const store = useConnectionStore();
const buckets = useBucketsStore();
const network = useNetworkStore();
const message = useMessage();
const dialog = useDialog();

const search = ref("");
const drawerOpen = ref(false);
const drawerWidth = ref(560);
const editing = ref<ConnectionSummary | null>(null);
const draftDiagnostic = ref<Diagnostic | null>(null);
const testing = ref(false);
const saving = ref(false);
const dirty = ref(false);
const activatingId = ref<string | null>(null);
const testingCurrent = ref(false);
const loaded = ref(false);

const activeConnection = computed(() => store.connections.find((item) => item.active) ?? null);
const filteredConnections = computed(() => {
  const query = search.value.trim().toLowerCase();
  if (!query) {
    return store.connections;
  }
  return store.connections.filter((item) =>
    [item.name, item.endpoint, item.bucket ?? ""].some((value) =>
      value.toLowerCase().includes(query),
    ),
  );
});
const saveBlocked = computed(() => draftDiagnostic.value?.ok !== true);
const drawerTitle = computed(() => (editing.value ? "编辑连接" : "新建连接"));
const submitLabel = computed(() => (editing.value ? "保存" : "保存并连接"));
const sessionLabel = computed(() =>
  connectionStatusLabel({
    isConnected: store.isConnected,
    status: store.status,
    link: network.link,
  }),
);

function updateDrawerWidth() {
  drawerWidth.value = Math.min(560, window.innerWidth);
}

onMounted(() => {
  updateDrawerWidth();
  window.addEventListener("resize", updateDrawerWidth);
  void store.loadConnections().finally(() => {
    loaded.value = true;
  });
});

onBeforeUnmount(() => {
  window.removeEventListener("resize", updateDrawerWidth);
});

function openCreate() {
  editing.value = null;
  draftDiagnostic.value = null;
  dirty.value = false;
  drawerOpen.value = true;
}

function openEdit(item: ConnectionSummary) {
  editing.value = item;
  draftDiagnostic.value = null;
  dirty.value = false;
  drawerOpen.value = true;
}

function closeDrawer() {
  drawerOpen.value = false;
  dirty.value = false;
  // Keep `editing` until the next open: clearing it here swaps the drawer key
  // mid slide-out and briefly renders an empty form.
}

function handleDrawerShow(value: boolean) {
  if (value) {
    drawerOpen.value = true;
    return;
  }
  if (dirty.value && !saving.value) {
    dialog.warning({
      title: "放弃未保存的修改？",
      content: "关闭后本次填写的内容不会保留。",
      positiveText: "放弃",
      negativeText: "继续编辑",
      onPositiveClick: closeDrawer,
    });
    return;
  }
  closeDrawer();
}

function onFormEdited() {
  dirty.value = true;
  draftDiagnostic.value = null;
}

async function handleTest(input: ConnectionInput) {
  if (testing.value || saving.value) {
    return;
  }
  testing.value = true;
  draftDiagnostic.value = null;
  try {
    draftDiagnostic.value = await api.testConnection(input);
  } catch (cause) {
    const error = asApiError(cause);
    draftDiagnostic.value = {
      ok: false,
      code: error.code,
      message: error.message,
      detail: error.detail ?? null,
    };
  } finally {
    testing.value = false;
  }
}

async function handleSave(input: ConnectionInput) {
  if (testing.value || saving.value) {
    return;
  }
  const wasEditing = editing.value !== null;
  saving.value = true;
  try {
    const summary = await store.saveConnection(input);
    dirty.value = false;
    closeDrawer();
    if (summary.connected) {
      buckets.clear();
      message.success(wasEditing ? "连接已更新" : "连接成功");
    } else {
      message.success("已保存");
    }
  } catch (cause) {
    const error = asApiError(cause);
    notifyError(message, error.code, error.message || toMessage(error.code, "保存连接失败").title);
  } finally {
    saving.value = false;
  }
}

async function handleActivate(item: ConnectionSummary) {
  if (activatingId.value) {
    return;
  }
  activatingId.value = item.id;
  try {
    await store.activate(item.id);
    message.success("已切换连接");
  } catch (cause) {
    const error = asApiError(cause);
    notifyError(message, error.code, error.message || toMessage(error.code, "切换连接失败").title);
  } finally {
    activatingId.value = null;
  }
}

function handleRemove(item: ConnectionSummary) {
  const inUse = item.connected || item.active;
  dialog.warning({
    title: "删除连接",
    content: inUse
      ? `「${item.name}」是当前使用的连接，删除后会断开并清空传输列表；其访问密钥和传输历史也会一并删除。`
      : `删除「${item.name}」后，其访问密钥和传输历史会一并删除，是否继续？`,
    positiveText: "删除",
    negativeText: "取消",
    onPositiveClick: async () => {
      try {
        await store.removeConnection(item.id);
        if (editing.value?.id === item.id) {
          closeDrawer();
        }
        message.success("已删除连接");
      } catch (cause) {
        const error = asApiError(cause);
        notifyError(
          message,
          error.code,
          error.message || toMessage(error.code, "删除连接失败").title,
        );
      }
    },
  });
}

function rowActions(item: ConnectionSummary): DropdownOption[] {
  return [
    { label: "切换", key: "activate", disabled: item.connected },
    { label: "编辑", key: "edit" },
    { label: "删除", key: "delete" },
  ];
}

function handleDropdownSelect(item: ConnectionSummary, key: string | number) {
  switch (key) {
    case "activate":
      void handleActivate(item);
      break;
    case "edit":
      openEdit(item);
      break;
    case "delete":
      handleRemove(item);
      break;
  }
}

function selectFor(item: ConnectionSummary) {
  return (key: string | number) => handleDropdownSelect(item, key);
}

async function handleTestCurrent() {
  const current = store.summary;
  if (!current || testingCurrent.value) {
    return;
  }
  testingCurrent.value = true;
  try {
    const diagnostic = await api.testConnection({
      id: current.id,
      name: current.name,
      provider: current.provider,
      endpoint: current.endpoint,
      region: current.region,
      accessKey: null,
      secretKey: null,
      allowInsecureHttp: current.allowInsecureHttp,
    });
    if (diagnostic.ok) {
      message.success(diagnostic.message);
    } else {
      message.error(diagnostic.message);
    }
  } catch (cause) {
    const error = asApiError(cause);
    notifyError(message, error.code, error.message || "测试连接失败");
  } finally {
    testingCurrent.value = false;
  }
}

async function handleDisconnect() {
  try {
    await store.disconnect();
    buckets.clear();
    message.success("已断开连接");
  } catch (cause) {
    const error = asApiError(cause);
    notifyError(
      message,
      error.code,
      error.code === "TASKS_ACTIVE"
        ? "请完成或取消传输任务后再断开连接"
        : toMessage(error.code, "断开连接失败，请稍后重试").title,
    );
  }
}
</script>

<template>
  <section class="connections-page page">
    <PageHeader title="连接管理" subtitle="管理存储连接、默认启动连接与当前会话">
      <n-button v-if="store.connections.length > 0" type="primary" @click="openCreate">
        <template #icon><Plus :size="16" /></template>
        新建连接
      </n-button>
    </PageHeader>

    <n-alert
      v-if="store.needsCredentialWarning"
      type="warning"
      :bordered="false"
      class="credential-warning"
    >
      系统凭据存储不可用，访问密钥仅在本次会话内有效；退出后需重新输入。
    </n-alert>

    <section v-if="store.isConnected && store.summary" class="panel session-card">
      <div class="session-head">
        <span class="session-dot" :class="network.link" />
        <span class="session-label">{{ sessionLabel }}</span>
      </div>
      <div class="session-name">{{ store.summary.name }}</div>
      <div class="session-meta">
        {{ providerDisplayName(store.summary.provider) }}
        · {{ endpointHost(store.summary.endpoint) }} · {{ store.summary.bucket ?? "未选择桶" }}
      </div>
      <div class="session-actions">
        <n-button size="small" :loading="testingCurrent" @click="handleTestCurrent">
          测试
        </n-button>
        <n-button size="small" quaternary type="error" @click="handleDisconnect">
          断开连接
        </n-button>
      </div>
    </section>

    <section v-else-if="activeConnection" class="panel session-card">
      <div class="session-head">
        <span class="session-dot idle" />
        <span class="session-label">未连接</span>
      </div>
      <div class="session-name">{{ activeConnection.name }}</div>
      <div class="session-meta">
        {{ providerDisplayName(activeConnection.provider) }}
        · {{ endpointHost(activeConnection.endpoint) }} ·
        {{ activeConnection.bucket ?? "未选择桶" }}
      </div>
      <div class="session-actions">
        <n-button
          size="small"
          type="primary"
          :loading="activatingId === activeConnection.id"
          @click="handleActivate(activeConnection)"
        >
          连接
        </n-button>
      </div>
    </section>

    <section v-if="loaded && store.connections.length > 0" class="panel list-panel">
      <div class="list-head">
        <span class="list-title"> 所有连接（{{ store.connections.length }}） </span>
        <label class="list-search">
          <Search :size="14" />
          <input v-model="search" placeholder="搜索连接" aria-label="搜索连接" />
        </label>
      </div>

      <div v-if="filteredConnections.length === 0" class="list-empty">
        没有匹配的连接
        <button type="button" @click="search = ''">清除筛选</button>
      </div>

      <div
        v-for="item in filteredConnections"
        :key="item.id"
        class="connection-row"
        :class="{ current: item.connected }"
      >
        <div class="connection-main">
          <div class="connection-title">
            <span class="connection-name">{{ item.name }}</span>
            <n-tag v-if="item.active && !item.connected" size="small" :bordered="false">
              默认
            </n-tag>
            <n-tag v-if="item.connected" size="small" type="success" :bordered="false">
              已连接
            </n-tag>
            <n-tag v-if="!item.hasCredentials" size="small" type="warning" :bordered="false">
              缺少密钥
            </n-tag>
          </div>
          <div class="connection-meta">
            <span>{{ providerDisplayName(item.provider) }}</span>
            <span class="meta-endpoint" :title="item.endpoint">
              {{ endpointHost(item.endpoint) }}
            </span>
            <span>{{ item.bucket ?? "未选择桶" }}</span>
            <span>{{ formatRelativeTime(item.lastUsedAt) }}</span>
          </div>
        </div>

        <div class="row-actions">
          <n-button
            size="small"
            :disabled="item.connected || Boolean(activatingId)"
            :loading="activatingId === item.id"
            @click="handleActivate(item)"
          >
            切换
          </n-button>
          <n-button size="small" quaternary @click="openEdit(item)"> 编辑 </n-button>
          <n-button size="small" quaternary type="error" @click="handleRemove(item)">
            删除
          </n-button>
        </div>

        <n-dropdown trigger="click" :options="rowActions(item)" @select="selectFor(item)">
          <button type="button" class="row-more" aria-label="更多操作">
            <MoreHorizontal :size="18" />
          </button>
        </n-dropdown>
      </div>
    </section>

    <section v-else-if="loaded" class="panel empty-state">
      <span class="empty-icon"><CloudOff :size="26" /></span>
      <h2>还没有连接</h2>
      <p>添加一个 MinIO 或阿里云 OSS 连接，配置访问密钥后即可浏览文件。</p>
      <n-button type="primary" @click="openCreate"> 新建第一个连接 </n-button>
    </section>

    <p class="hint">访问密钥仅保存在 Windows 凭据管理器中，不会写入普通配置文件或应用日志。</p>

    <n-drawer
      :show="drawerOpen"
      :width="drawerWidth"
      placement="right"
      :mask-closable="false"
      @update:show="handleDrawerShow"
    >
      <n-drawer-content :title="drawerTitle" closable :native-scrollbar="false">
        <ConnectionForm
          :key="editing?.id ?? 'new'"
          :summary="editing"
          :testing="testing"
          :saving="saving"
          :save-blocked="saveBlocked"
          :diagnostic="draftDiagnostic"
          :submit-label="submitLabel"
          :provider-locked="Boolean(editing)"
          @test="handleTest"
          @save="handleSave"
          @invalidate-test="onFormEdited"
        />
      </n-drawer-content>
    </n-drawer>
  </section>
</template>

<style scoped>
.connections-page {
  width: 100%;
}

.credential-warning {
  margin-bottom: 12px;
}

.session-card {
  margin-bottom: 12px;
  padding: 18px 20px;
}

.session-head {
  display: flex;
  align-items: center;
  gap: 7px;
}

.session-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--color-text-muted);
}

.session-dot.online {
  background: var(--color-success);
  box-shadow: 0 0 0 3px rgb(22 163 74 / 12%);
}

.session-dot.offline {
  background: var(--color-danger);
}

.session-dot.unreachable {
  background: var(--color-warning);
}

.session-label {
  color: var(--color-text-muted);
  font-size: var(--font-size-muted);
  font-weight: 600;
}

.session-name {
  margin-top: 6px;
  font-size: var(--font-size-section);
  font-weight: 650;
}

.session-meta {
  margin-top: 2px;
  overflow: hidden;
  color: var(--color-text-muted);
  font-size: var(--font-size-table);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.session-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 12px;
}

.list-panel {
  padding: 6px 20px 4px;
}

.list-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 10px 0;
}

.list-title {
  color: var(--color-text-muted);
  font-size: var(--font-size-muted);
  font-weight: 600;
}

.list-search {
  display: flex;
  align-items: center;
  gap: 6px;
  width: min(260px, 40vw);
  height: 30px;
  padding: 0 9px;
  color: var(--color-text-muted);
  background: var(--color-surface-muted);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
}

.list-search:focus-within {
  background: var(--color-surface);
  border-color: var(--color-primary);
}

.list-search input {
  width: 100%;
  min-width: 0;
  padding: 0;
  color: var(--color-text);
  font: inherit;
  font-size: var(--font-size-table);
  background: transparent;
  border: 0;
  outline: 0;
}

.list-empty {
  padding: 28px 0;
  color: var(--color-text-muted);
  font-size: var(--font-size-table);
  text-align: center;
}

.list-empty button {
  margin-left: 6px;
  padding: 0;
  color: var(--color-primary);
  font: inherit;
  background: transparent;
  border: 0;
  cursor: pointer;
}

.connection-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 12px 0;
  border-bottom: 1px solid var(--color-border);
}

.connection-row:last-child {
  padding-bottom: 8px;
  border-bottom: 0;
}

.connection-main {
  min-width: 0;
}

.connection-title {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.connection-name {
  font-size: var(--font-size-table);
  font-weight: 600;
}

.connection-meta {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 14px;
  margin-top: 4px;
  color: var(--color-text-muted);
  font-size: var(--font-size-muted);
}

.meta-endpoint {
  max-width: 340px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.row-actions {
  display: flex;
  flex: none;
  gap: 8px;
}

.row-more {
  display: none;
  align-items: center;
  justify-content: center;
  width: 32px;
  height: 32px;
  padding: 0;
  color: var(--color-text-muted);
  background: transparent;
  border: 1px solid transparent;
  border-radius: var(--radius-md);
  cursor: pointer;
}

.row-more:hover {
  color: var(--color-text);
  background: var(--color-hover);
}

.empty-state {
  display: flex;
  flex-direction: column;
  align-items: center;
  padding: 48px 24px;
  text-align: center;
}

.empty-icon {
  display: grid;
  place-items: center;
  width: 52px;
  height: 52px;
  margin-bottom: 14px;
  color: var(--color-text-muted);
  background: var(--color-surface-muted);
  border-radius: 50%;
}

.empty-state h2 {
  margin: 0;
  font-size: var(--font-size-section);
  font-weight: 650;
}

.empty-state p {
  max-width: 380px;
  margin: 6px 0 18px;
  color: var(--color-text-muted);
  font-size: var(--font-size-body);
  line-height: 1.6;
}

.hint {
  margin: 10px 2px 0;
  color: var(--color-text-muted);
  font-size: 11px;
}

@media (max-width: 820px) {
  .row-actions {
    display: none;
  }

  .row-more {
    display: inline-flex;
  }

  .connection-row {
    align-items: flex-start;
  }

  .meta-endpoint {
    max-width: 200px;
  }

  .list-search {
    width: min(200px, 45vw);
  }
}
</style>
