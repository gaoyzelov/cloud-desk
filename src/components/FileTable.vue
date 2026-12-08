<script setup lang="ts">
import { ArrowDown, ArrowUp, ChevronRight } from "@lucide/vue";
import { NCheckbox, NDropdown, NTooltip } from "naive-ui";
import { computed, ref } from "vue";
import type { FileEntry } from "../types/contracts";
import { fileActionOptions, type FileActionKey } from "../utils/fileActions";
import { formatBytes, formatDateTime, formatType } from "../utils/format";
import type { SortMode } from "../utils/sort";
import FileRowActions from "./FileRowActions.vue";
import FileTypeIcon from "./FileTypeIcon.vue";

const props = defineProps<{
  entries: FileEntry[];
  sortMode: SortMode;
  selectedKey: string | null;
  selectedKeys: string[];
}>();

const emit = defineEmits<{
  open: [entry: FileEntry];
  preview: [entry: FileEntry];
  download: [entry: FileEntry];
  details: [entry: FileEntry];
  delete: [entry: FileEntry];
  select: [entry: FileEntry];
  "toggle-select": [key: string];
  "toggle-select-all": [checked: boolean];
  "update:sortMode": [mode: SortMode];
}>();

const fileKeys = computed(() =>
  props.entries.filter((entry) => entry.kind === "file").map((entry) => entry.key),
);

const allSelected = computed(
  () =>
    fileKeys.value.length > 0 && fileKeys.value.every((key) => props.selectedKeys.includes(key)),
);

const someSelected = computed(
  () => !allSelected.value && fileKeys.value.some((key) => props.selectedKeys.includes(key)),
);

const contextMenu = ref<{
  show: boolean;
  x: number;
  y: number;
  entry: FileEntry | null;
}>({
  show: false,
  x: 0,
  y: 0,
  entry: null,
});

const contextMenuOptions = computed(() =>
  contextMenu.value.entry ? fileActionOptions(contextMenu.value.entry) : [],
);

function openEntry(entry: FileEntry) {
  if (entry.kind === "directory") {
    emit("open", entry);
  } else {
    emit("preview", entry);
  }
}

function setSort(mode: SortMode) {
  emit("update:sortMode", mode);
}

function ariaSort(mode: SortMode): "ascending" | "descending" | "none" {
  if (props.sortMode !== mode) {
    return "none";
  }
  return mode === "name" ? "ascending" : "descending";
}

function isInteractive(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement && Boolean(target.closest("button, input, a, select, textarea"))
  );
}

function onRowKeydown(event: KeyboardEvent, entry: FileEntry) {
  if (isInteractive(event.target)) {
    return;
  }
  if (event.key === "Enter") {
    event.preventDefault();
    openEntry(entry);
  } else if (event.key === " ") {
    event.preventDefault();
    if (entry.kind === "file") {
      emit("toggle-select", entry.key);
    } else {
      emit("select", entry);
    }
  }
}

function openContextMenu(event: MouseEvent, entry: FileEntry) {
  event.preventDefault();
  emit("select", entry);
  contextMenu.value = {
    show: true,
    x: event.clientX,
    y: event.clientY,
    entry,
  };
}

function closeContextMenu() {
  contextMenu.value.show = false;
}

function handleContextSelect(key: string) {
  const entry = contextMenu.value.entry;
  closeContextMenu();
  if (!entry) {
    return;
  }
  switch (key as FileActionKey) {
    case "open":
      emit("open", entry);
      break;
    case "preview":
      emit("preview", entry);
      break;
    case "download":
      emit("download", entry);
      break;
    case "details":
      emit("details", entry);
      break;
    case "delete":
      emit("delete", entry);
      break;
  }
}
</script>

<template>
  <div class="table-wrap panel" @scroll="closeContextMenu">
    <table class="file-table">
      <thead>
        <tr>
          <th class="select-column">
            <n-checkbox
              :checked="allSelected"
              :indeterminate="someSelected"
              :disabled="fileKeys.length === 0"
              aria-label="全选文件"
              @update:checked="emit('toggle-select-all', $event)"
            />
          </th>
          <th class="name-column" :aria-sort="ariaSort('name')">
            <button type="button" class="sort-button" @click="setSort('name')">
              名称
              <ArrowUp v-if="sortMode === 'name'" :size="12" />
            </button>
          </th>
          <th class="type-column">类型</th>
          <th class="size-column" :aria-sort="ariaSort('size')">
            <button type="button" class="sort-button" @click="setSort('size')">
              大小
              <ArrowDown v-if="sortMode === 'size'" :size="12" />
            </button>
          </th>
          <th class="modified-column" :aria-sort="ariaSort('modified')">
            <button type="button" class="sort-button" @click="setSort('modified')">
              修改时间
              <ArrowDown v-if="sortMode === 'modified'" :size="12" />
            </button>
          </th>
          <th class="actions-column"><span class="sr-only">操作</span></th>
        </tr>
      </thead>
      <tbody>
        <tr
          v-for="entry in props.entries"
          :key="entry.key"
          :data-kind="entry.kind"
          :class="{ selected: selectedKey === entry.key }"
          :tabindex="0"
          :aria-selected="selectedKey === entry.key"
          @click="emit('select', entry)"
          @dblclick="openEntry(entry)"
          @keydown="onRowKeydown($event, entry)"
          @contextmenu="openContextMenu($event, entry)"
        >
          <td class="select-cell" @click.stop>
            <n-checkbox
              v-if="entry.kind === 'file'"
              :checked="selectedKeys.includes(entry.key)"
              :aria-label="`选择 ${entry.name}`"
              @update:checked="emit('toggle-select', entry.key)"
            />
          </td>
          <td>
            <div class="name-cell">
              <FileTypeIcon :name="entry.name" :kind="entry.kind" :size="17" />
              <n-tooltip trigger="hover" :disabled="entry.name.length < 24">
                <template #trigger>
                  <span class="name-text">{{ entry.name }}</span>
                </template>
                {{ entry.name }}
              </n-tooltip>
              <ChevronRight v-if="entry.kind === 'directory'" :size="13" class="folder-open-icon" />
            </div>
          </td>
          <td class="type-column text-muted">{{ formatType(entry) }}</td>
          <td class="size-column text-muted">
            {{ entry.kind === "directory" ? "—" : formatBytes(entry.sizeBytes) }}
          </td>
          <td class="modified-column text-muted">
            {{ entry.kind === "directory" ? "—" : formatDateTime(entry.lastModified) }}
          </td>
          <td class="actions-cell" @dblclick.stop>
            <div class="row-actions">
              <FileRowActions
                :entry="entry"
                @open="emit('open', entry)"
                @preview="emit('preview', entry)"
                @download="emit('download', entry)"
                @details="emit('details', entry)"
                @delete="emit('delete', entry)"
              />
            </div>
          </td>
        </tr>
      </tbody>
    </table>
  </div>

  <n-dropdown
    trigger="manual"
    :show="contextMenu.show"
    :x="contextMenu.x"
    :y="contextMenu.y"
    :options="contextMenuOptions"
    @select="handleContextSelect"
    @clickoutside="closeContextMenu"
  />
</template>

<style scoped>
.table-wrap {
  overflow: auto;
}

.file-table {
  width: 100%;
  min-width: 640px;
  border-collapse: collapse;
  table-layout: fixed;
}

thead th {
  position: sticky;
  top: 0;
  z-index: 1;
  height: 38px;
  padding: 0 12px;
  color: var(--color-text-muted);
  font-size: 11px;
  font-weight: 600;
  text-align: left;
  letter-spacing: 0.02em;
  background: var(--color-table-header);
  border-bottom: 1px solid var(--color-border);
}

.sort-button {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 0;
  color: inherit;
  font: inherit;
  font-weight: 600;
  background: transparent;
  border: 0;
  cursor: pointer;
}

.sort-button:hover {
  color: var(--color-primary);
}

.select-column {
  width: 40px;
  padding-right: 0 !important;
}

.select-cell {
  text-align: center;
}

.name-column {
  width: auto;
}

.type-column {
  width: 82px;
}

.size-column {
  width: 92px;
}

.modified-column {
  width: 160px;
}

.actions-column {
  width: 52px;
}

tbody tr {
  height: 42px;
  cursor: default;
  transition: background 120ms ease;
}

tbody tr:hover {
  background: var(--color-row-hover);
}

tbody tr.selected {
  background: var(--color-selected);
}

tbody tr:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: -2px;
}

tbody tr[data-kind="directory"] {
  cursor: pointer;
}

tbody tr[data-kind="directory"]:hover .name-text {
  color: var(--color-primary);
}

tbody tr[data-kind="directory"]:active {
  background: var(--color-row-active);
}

tbody td {
  padding: 0 12px;
  color: var(--color-text-2);
  font-size: var(--font-size-table);
  border-bottom: 1px solid var(--color-row-border);
}

tbody tr:last-child td {
  border-bottom: 0;
}

.name-cell {
  display: flex;
  align-items: center;
  gap: 9px;
  min-width: 0;
}

.name-text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  transition: color 120ms ease;
}

.folder-open-icon {
  flex: none;
  color: var(--color-text-muted);
  transition:
    color 120ms ease,
    transform 120ms ease;
}

tbody tr[data-kind="directory"]:hover .folder-open-icon {
  color: var(--color-primary);
  transform: translateX(2px);
}

.actions-cell {
  text-align: center;
}

.row-actions {
  display: flex;
  justify-content: center;
  opacity: 0;
  transition: opacity 120ms ease;
}

tbody tr:hover .row-actions,
tbody tr.selected .row-actions,
tbody tr:focus-within .row-actions {
  opacity: 1;
}

.text-muted {
  color: var(--color-text-muted);
}

.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  white-space: nowrap;
  border: 0;
}

@media (max-width: 1200px) {
  .type-column {
    display: none;
  }
}
</style>
