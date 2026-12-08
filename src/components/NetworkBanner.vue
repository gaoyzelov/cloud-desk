<script setup lang="ts">
import { CircleCheck, CloudAlert, CloudOff, RotateCw } from "@lucide/vue";
import { computed } from "vue";
import { useRoute } from "vue-router";
import { useBucketsStore } from "../stores/buckets";
import { useFilesStore } from "../stores/files";
import { useNetworkStore } from "../stores/network";

const network = useNetworkStore();
const files = useFilesStore();
const buckets = useBucketsStore();
const route = useRoute();

const kind = computed(() => {
  if (network.recoveredAt !== null) {
    return "recovered" as const;
  }
  if (network.link === "offline") {
    return "offline" as const;
  }
  if (network.link === "unreachable") {
    return "unreachable" as const;
  }
  return null;
});

const content = computed(() => {
  switch (kind.value) {
    case "offline":
      return {
        icon: CloudOff,
        text: "网络已断开，恢复后请手动刷新列表",
      };
    case "unreachable":
      return {
        icon: CloudAlert,
        text: network.isTlsError
          ? "安全连接失败，请检查服务端证书配置"
          : "无法连接到服务器，请检查网络、代理或 Endpoint 设置",
      };
    case "recovered":
      return { icon: CircleCheck, text: "网络连接已恢复" };
    default:
      return null;
  }
});

const canRefresh = computed(() => route.path === "/files" || route.path === "/buckets");

async function refreshCurrent() {
  if (route.path === "/files") {
    await files.refresh();
    return;
  }
  if (route.path === "/buckets") {
    await buckets.refresh().catch(() => undefined);
  }
}
</script>

<template>
  <div v-if="content" class="network-banner" :class="kind" role="status" aria-live="polite">
    <component :is="content.icon" :size="15" class="network-icon" />
    <span class="network-text">{{ content.text }}</span>
    <button
      v-if="kind !== 'recovered' && canRefresh"
      type="button"
      class="network-action"
      @click="refreshCurrent"
    >
      <RotateCw :size="13" />
      刷新
    </button>
  </div>
</template>

<style scoped>
.network-banner {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  padding: 7px 18px;
  color: var(--color-text-muted);
  font-size: var(--font-size-muted);
  background: var(--color-surface-muted);
  border-bottom: 1px solid var(--color-border);
  box-shadow: inset 3px 0 0 var(--color-warning);
}

.network-banner.offline {
  color: var(--color-danger);
  background: var(--color-danger-soft);
  box-shadow: inset 3px 0 0 var(--color-danger);
}

.network-banner.recovered {
  color: var(--color-success);
  background: var(--color-success-soft);
  box-shadow: inset 3px 0 0 var(--color-success);
}

.network-icon {
  flex: none;
}

.network-text {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.network-action {
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: 4px;
  margin-left: auto;
  padding: 2px 8px;
  color: inherit;
  font: inherit;
  font-size: var(--font-size-muted);
  background: transparent;
  border: 1px solid currentColor;
  border-radius: var(--radius-md);
  cursor: pointer;
  opacity: 0.85;
}

.network-action:hover {
  opacity: 1;
}

.network-action:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 1px;
}
</style>
