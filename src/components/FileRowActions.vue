<script setup lang="ts">
import { MoreHorizontal } from "@lucide/vue";
import { NDropdown } from "naive-ui";
import { computed } from "vue";
import type { FileEntry } from "../types/contracts";
import { fileActionOptions, type FileActionKey } from "../utils/fileActions";

const props = defineProps<{ entry: FileEntry }>();

const emit = defineEmits<{
  open: [];
  preview: [];
  download: [];
  details: [];
  delete: [];
}>();

const options = computed(() => fileActionOptions(props.entry));

function select(key: string) {
  switch (key as FileActionKey) {
    case "open":
      emit("open");
      break;
    case "preview":
      emit("preview");
      break;
    case "download":
      emit("download");
      break;
    case "details":
      emit("details");
      break;
    case "delete":
      emit("delete");
      break;
  }
}
</script>

<template>
  <n-dropdown trigger="click" :options="options" @select="select">
    <button type="button" class="row-action" aria-label="更多操作" title="更多操作" @click.stop>
      <MoreHorizontal :size="16" />
    </button>
  </n-dropdown>
</template>

<style scoped>
.row-action {
  display: grid;
  place-items: center;
  width: 32px;
  height: 32px;
  padding: 0;
  color: var(--color-text-muted);
  background: transparent;
  border: 0;
  border-radius: var(--radius-sm);
  cursor: pointer;
}

.row-action:hover {
  color: var(--color-text);
  background: var(--color-hover);
}
</style>
