<script setup lang="ts">
import {
  ArrowUpDown,
  Boxes,
  FolderOpen,
  Info,
  Link2,
  Moon,
  PanelLeftClose,
  PanelLeftOpen,
  Search,
  Settings,
  Sun,
} from "@lucide/vue";
import { computed, ref, watch, type Component } from "vue";
import { useRoute } from "vue-router";
import { provideFileFilter } from "../composables/useFileFilter";
import { useTheme } from "../composables/useTheme";
import { useConnectionStore } from "../stores/connection";
import { useNetworkStore } from "../stores/network";
import { connectionStatusLabel } from "../utils/connectionStatus";
import { endpointHost as endpointHostOf } from "../utils/endpoint";
import { providerLabel } from "../utils/provider";
import BrandMark from "./BrandMark.vue";
import BucketSwitcher from "./BucketSwitcher.vue";
import NetworkBanner from "./NetworkBanner.vue";

interface NavItem {
  label: string;
  to: string;
  icon: Component;
}

const route = useRoute();
const connection = useConnectionStore();
const network = useNetworkStore();
const fileFilter = provideFileFilter();
const { isDark, toggle: toggleTheme } = useTheme();

const navItems: NavItem[] = [
  { label: "全部文件", to: "/files", icon: FolderOpen },
  { label: "存储桶", to: "/buckets", icon: Boxes },
  { label: "传输列表", to: "/transfers", icon: ArrowUpDown },
  { label: "连接管理", to: "/connections", icon: Link2 },
  { label: "设置", to: "/settings", icon: Settings },
  { label: "关于", to: "/about", icon: Info },
];

const collapsed = ref(readCollapsed());

function readCollapsed(): boolean {
  try {
    return window.localStorage.getItem("clouddesk.sidebar-collapsed") === "1";
  } catch {
    return false;
  }
}

function toggleSidebar() {
  collapsed.value = !collapsed.value;
  try {
    window.localStorage.setItem("clouddesk.sidebar-collapsed", collapsed.value ? "1" : "0");
  } catch {
    // Persisting the preference is optional.
  }
}

const statusLabel = computed(() =>
  connectionStatusLabel({
    isConnected: connection.isConnected,
    status: connection.status,
    link: network.link,
  }),
);

// A session that is still configured can be "connected" while the link is
// down, so the indicator follows the live link once a connection exists.
const statusDot = computed(() => (connection.isConnected ? network.link : connection.status));

const endpointHost = computed(() => endpointHostOf(connection.summary?.endpoint));

const providerName = computed(() => providerLabel(connection.summary?.provider));

watch(
  () => route.path,
  (path) => {
    if (path !== "/files") {
      fileFilter.value = "";
    }
  },
);
</script>

<template>
  <div class="shell" :class="{ 'sidebar-collapsed': collapsed }">
    <header class="header">
      <div class="brand">
        <BrandMark :size="28" />
        <span class="brand-name">
          <span class="brand-primary">Cloud</span>
          <span class="brand-desk">Desk</span>
        </span>
      </div>

      <BucketSwitcher />

      <label v-if="route.path === '/files' && connection.isConnected" class="header-search">
        <Search :size="14" />
        <input v-model="fileFilter" placeholder="筛选当前目录" aria-label="筛选当前目录" />
      </label>

      <button
        type="button"
        class="theme-toggle"
        :title="isDark ? '切换到明亮模式' : '切换到暗夜模式'"
        :aria-label="isDark ? '切换到明亮模式' : '切换到暗夜模式'"
        @click="toggleTheme"
      >
        <Sun v-if="isDark" :size="16" />
        <Moon v-else :size="16" />
      </button>
    </header>

    <NetworkBanner />

    <div class="body">
      <aside class="sidebar">
        <nav class="nav" aria-label="主导航">
          <RouterLink
            v-for="item in navItems"
            :key="item.to"
            :to="item.to"
            class="nav-item"
            :class="{ active: route.path === item.to }"
            :title="item.label"
            :aria-current="route.path === item.to ? 'page' : undefined"
          >
            <component :is="item.icon" :size="17" />
            <span class="nav-label">{{ item.label }}</span>
          </RouterLink>
        </nav>

        <span class="mobile-status">
          <span class="status-dot" :class="statusDot" />
          {{ statusLabel }}
        </span>

        <div class="sidebar-bottom">
          <div class="endpoint-card">
            <div class="endpoint-status">
              <span class="status-dot" :class="statusDot" />
              <span class="endpoint-status-text">{{ statusLabel }}</span>
            </div>
            <span class="endpoint-label">{{ providerName }}</span>
            <span class="endpoint-host">
              {{ endpointHost || "在连接管理中配置" }}
            </span>
          </div>
          <button
            type="button"
            class="collapse-btn"
            :title="collapsed ? '展开侧栏' : '收起侧栏'"
            :aria-label="collapsed ? '展开侧栏' : '收起侧栏'"
            @click="toggleSidebar"
          >
            <PanelLeftOpen v-if="collapsed" :size="16" />
            <PanelLeftClose v-else :size="16" />
            <span class="nav-label">
              {{ collapsed ? "展开侧栏" : "收起侧栏" }}
            </span>
          </button>
        </div>
      </aside>

      <main class="content">
        <RouterView />
      </main>
    </div>
  </div>
</template>

<style scoped>
.shell {
  display: flex;
  flex-direction: column;
  height: 100vh;
  min-width: 0;
}

.header {
  display: flex;
  flex: 0 0 var(--header-height);
  align-items: center;
  gap: 14px;
  padding: 0 18px;
  background: var(--color-surface);
  border-bottom: 1px solid var(--color-border);
}

.brand {
  display: flex;
  flex: none;
  align-items: center;
  gap: 9px;
  color: var(--color-text);
}

.brand-name {
  display: inline-flex;
  align-items: baseline;
  gap: 4px;
  font-size: 15px;
  font-weight: 650;
  letter-spacing: 0.1px;
  white-space: nowrap;
}

.brand-primary {
  color: var(--color-primary);
}

.brand-desk {
  color: var(--color-text);
}

.header-search {
  display: flex;
  align-items: center;
  gap: 7px;
  width: min(280px, 28vw);
  height: 32px;
  padding: 0 10px;
  color: var(--color-text-muted);
  background: var(--color-surface-muted);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
}

.header-search:focus-within {
  background: var(--color-surface);
  border-color: var(--color-primary);
}

.header-search input {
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

.theme-toggle {
  display: grid;
  flex: none;
  place-items: center;
  width: 32px;
  height: 32px;
  margin-left: auto;
  padding: 0;
  color: var(--color-text-muted);
  background: transparent;
  border: 1px solid transparent;
  border-radius: var(--radius-md);
  cursor: pointer;
  transition:
    background 120ms ease,
    color 120ms ease;
}

.theme-toggle:hover {
  color: var(--color-text);
  background: var(--color-hover);
}

.theme-toggle:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 1px;
}

.body {
  display: flex;
  flex: 1;
  min-height: 0;
}

.sidebar {
  display: flex;
  flex: 0 0 var(--sidebar-width);
  flex-direction: column;
  justify-content: space-between;
  width: var(--sidebar-width);
  padding: 12px 10px;
  color: var(--color-sidebar-text);
  background: var(--color-sidebar);
  border-right: 1px solid var(--color-sidebar-border);
  transition: width 160ms ease;
}

.nav {
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.nav-item {
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 38px;
  padding: 0 10px;
  color: var(--color-sidebar-text);
  font-size: var(--font-size-table);
  text-decoration: none;
  white-space: nowrap;
  border-radius: var(--radius-md);
  transition:
    background 120ms ease,
    color 120ms ease;
}

.nav-item :deep(svg) {
  color: var(--color-sidebar-muted);
}

.nav-item:hover {
  background: var(--color-sidebar-hover);
}

.nav-item.active {
  color: #fff;
  background: var(--color-sidebar-active);
  font-weight: 600;
}

.nav-item.active :deep(svg) {
  color: #93c5fd;
}

.nav-label {
  overflow: hidden;
  text-overflow: ellipsis;
}

.mobile-status {
  display: none;
  align-items: center;
  gap: 5px;
  margin-left: auto;
  color: var(--color-sidebar-muted);
  font-size: var(--font-size-muted);
  white-space: nowrap;
}

.sidebar-bottom {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.endpoint-card {
  padding: 9px 10px;
  background: rgb(255 255 255 / 4%);
  border: 1px solid var(--color-sidebar-border);
  border-radius: var(--radius-md);
}

.endpoint-status {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-bottom: 6px;
  color: var(--color-sidebar-text);
  font-size: var(--font-size-muted);
  font-weight: 600;
}

.status-dot {
  width: 7px;
  height: 7px;
  flex: none;
  background: var(--color-sidebar-muted);
  border-radius: 50%;
}

.status-dot.connected {
  background: var(--color-success);
  box-shadow: 0 0 0 3px rgb(22 163 74 / 12%);
}

.status-dot.connecting {
  background: var(--color-warning);
}

.status-dot.error {
  background: var(--color-danger);
}

.status-dot.online {
  background: var(--color-success);
  box-shadow: 0 0 0 3px rgb(22 163 74 / 12%);
}

.status-dot.offline {
  background: var(--color-danger);
}

.status-dot.unreachable {
  background: var(--color-warning);
}

.endpoint-label {
  display: block;
  color: var(--color-sidebar-muted);
  font-size: 10px;
  font-weight: 600;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}

.endpoint-host {
  display: block;
  margin-top: 2px;
  overflow: hidden;
  color: var(--color-sidebar-text);
  font-family: var(--font-mono);
  font-size: 11px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.collapse-btn {
  display: flex;
  align-items: center;
  gap: 10px;
  height: 34px;
  padding: 0 10px;
  color: var(--color-sidebar-muted);
  font: inherit;
  font-size: var(--font-size-muted);
  background: transparent;
  border: 0;
  border-radius: var(--radius-md);
  cursor: pointer;
}

.collapse-btn:hover {
  color: var(--color-sidebar-text);
  background: var(--color-sidebar-hover);
}

.shell.sidebar-collapsed .sidebar {
  flex-basis: var(--sidebar-collapsed-width);
  width: var(--sidebar-collapsed-width);
}

.shell.sidebar-collapsed .nav-item {
  justify-content: center;
  padding: 0;
}

.shell.sidebar-collapsed .nav-label,
.shell.sidebar-collapsed .endpoint-label,
.shell.sidebar-collapsed .endpoint-host,
.shell.sidebar-collapsed .endpoint-status-text {
  display: none;
}

.shell.sidebar-collapsed .endpoint-card {
  display: grid;
  place-items: center;
  padding: 8px 0;
  background: transparent;
  border: 0;
}

.shell.sidebar-collapsed .endpoint-status {
  margin: 0;
}

.shell.sidebar-collapsed .collapse-btn {
  justify-content: center;
  padding: 0;
}

.content {
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow: auto;
  padding: 20px 24px;
  background: var(--color-bg);
}

@media (min-width: 1600px) {
  .content {
    padding: 24px 32px;
  }
}

@media (min-width: 821px) and (max-width: 1100px) {
  .sidebar {
    flex-basis: var(--sidebar-collapsed-width);
    width: var(--sidebar-collapsed-width);
  }

  .nav-item {
    justify-content: center;
    padding: 0;
  }

  .nav-label,
  .endpoint-label,
  .endpoint-host,
  .endpoint-status-text,
  .collapse-btn {
    display: none;
  }

  .endpoint-card {
    display: grid;
    place-items: center;
    padding: 8px 0;
    background: transparent;
    border: 0;
  }

  .endpoint-status {
    margin: 0;
  }
}

@media (max-width: 820px) {
  .header {
    flex: 0 0 auto;
    flex-wrap: wrap;
    height: auto;
    min-height: var(--header-height);
    padding: 8px 12px;
    gap: 8px;
  }

  .header-search {
    order: 10;
    flex-basis: 100%;
    width: 100%;
  }

  .body {
    flex-direction: column;
  }

  .sidebar {
    width: 100%;
    flex: none;
    flex-direction: row;
    align-items: center;
    padding: 7px 8px;
    border-right: 0;
    border-bottom: 1px solid var(--color-sidebar-border);
  }

  .nav {
    flex-direction: row;
    gap: 2px;
    overflow-x: auto;
  }

  .nav-item {
    min-height: 34px;
    padding: 0 9px;
  }

  .mobile-status {
    display: inline-flex;
  }

  .sidebar-bottom {
    display: none;
  }

  .content {
    overflow: visible;
    padding: 16px;
  }
}

@media (max-width: 560px) {
  .brand-name {
    display: none;
  }

  .nav-item {
    padding: 0 10px;
  }

  .nav-item .nav-label {
    display: none;
  }
}
</style>
