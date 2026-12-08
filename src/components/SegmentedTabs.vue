<script setup lang="ts">
import { nextTick, ref } from "vue";

interface SegmentItem {
  key: string;
  label: string;
}

const props = defineProps<{
  items: SegmentItem[];
  modelValue: string;
  ariaLabel?: string;
}>();

const emit = defineEmits<{
  "update:modelValue": [value: string];
}>();

const tablist = ref<HTMLElement | null>(null);

function select(key: string) {
  if (key !== props.modelValue) {
    emit("update:modelValue", key);
  }
}

async function moveFocus(index: number) {
  const next = props.items[index];
  if (!next) {
    return;
  }
  emit("update:modelValue", next.key);
  await nextTick();
  const buttons = tablist.value?.querySelectorAll<HTMLButtonElement>(".segment");
  buttons?.[index]?.focus();
}

function onKeydown(event: KeyboardEvent) {
  const index = props.items.findIndex((item) => item.key === props.modelValue);
  if (index < 0) {
    return;
  }
  if (event.key === "ArrowRight" || event.key === "ArrowDown") {
    event.preventDefault();
    void moveFocus((index + 1) % props.items.length);
  } else if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
    event.preventDefault();
    void moveFocus((index - 1 + props.items.length) % props.items.length);
  } else if (event.key === "Home") {
    event.preventDefault();
    void moveFocus(0);
  } else if (event.key === "End") {
    event.preventDefault();
    void moveFocus(props.items.length - 1);
  }
}
</script>

<template>
  <div ref="tablist" class="segmented" role="tablist" :aria-label="ariaLabel" @keydown="onKeydown">
    <button
      v-for="item in items"
      :key="item.key"
      type="button"
      role="tab"
      class="segment"
      :class="{ active: modelValue === item.key }"
      :aria-selected="modelValue === item.key"
      :tabindex="modelValue === item.key ? 0 : -1"
      @click="select(item.key)"
    >
      {{ item.label }}
    </button>
  </div>
</template>

<style scoped>
.segmented {
  display: inline-flex;
  gap: 3px;
  padding: 3px;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
}

.segment {
  padding: 5px 12px;
  color: var(--color-text-muted);
  font: inherit;
  font-size: var(--font-size-muted);
  background: transparent;
  border: 0;
  border-radius: var(--radius-sm);
  cursor: pointer;
}

.segment:hover {
  color: var(--color-text);
  background: var(--color-surface-muted);
}

.segment.active {
  color: var(--color-primary);
  background: var(--color-selected);
  font-weight: 600;
}
</style>
