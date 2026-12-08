<script setup lang="ts">
import { ChevronRight } from "@lucide/vue";
import { computed } from "vue";
import { breadcrumbSegments, type BreadcrumbSegment } from "../utils/sort";

const props = defineProps<{ prefix: string }>();
const emit = defineEmits<{ navigate: [prefix: string] }>();

interface DisplaySegment extends BreadcrumbSegment {
  ellipsis?: boolean;
}

const segments = computed<DisplaySegment[]>(() => {
  const all = breadcrumbSegments(props.prefix);
  if (all.length <= 4) {
    return all;
  }
  return [all[0], { label: "…", prefix: "", ellipsis: true }, ...all.slice(-2)];
});
</script>

<template>
  <nav class="breadcrumb" aria-label="目录路径">
    <template v-for="(segment, index) in segments" :key="`${segment.prefix}-${index}`">
      <ChevronRight v-if="index > 0" class="separator" :size="14" />
      <span v-if="segment.ellipsis" class="ellipsis">{{ segment.label }}</span>
      <button
        v-else
        type="button"
        class="crumb"
        :class="{ current: index === segments.length - 1 }"
        @click="emit('navigate', segment.prefix)"
      >
        {{ segment.label }}
      </button>
    </template>
  </nav>
</template>

<style scoped>
.breadcrumb {
  display: flex;
  align-items: center;
  min-width: 0;
  overflow: hidden;
  color: var(--color-text-muted);
  font-size: var(--font-size-table);
  white-space: nowrap;
}

.separator {
  flex: none;
  margin: 0 2px;
  color: var(--color-text-muted);
}

.crumb {
  max-width: 220px;
  overflow: hidden;
  padding: 2px 4px;
  color: var(--color-text-muted);
  text-overflow: ellipsis;
  white-space: nowrap;
  background: transparent;
  border: 0;
  border-radius: var(--radius-sm);
  cursor: pointer;
}

.crumb:hover {
  color: var(--color-primary);
  background: var(--color-hover);
}

.crumb.current {
  color: var(--color-text);
  font-weight: 600;
  cursor: default;
}

.ellipsis {
  padding: 2px 4px;
}
</style>
