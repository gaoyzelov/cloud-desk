<script setup lang="ts">
import { CircleAlert } from "@lucide/vue";
import { NButton } from "naive-ui";

withDefaults(
  defineProps<{
    title: string;
    description?: string;
    retryLabel?: string;
  }>(),
  { description: "", retryLabel: "重试" },
);

const emit = defineEmits<{ retry: [] }>();
</script>

<template>
  <div class="error-state">
    <div class="error-icon"><CircleAlert :size="22" /></div>
    <h2 class="error-title">{{ title }}</h2>
    <p v-if="description" class="error-description">{{ description }}</p>
    <n-button type="primary" @click="emit('retry')">{{ retryLabel }}</n-button>
  </div>
</template>

<style scoped>
.error-state {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  min-height: 260px;
  padding: 32px 24px;
  text-align: center;
}

.error-icon {
  display: grid;
  place-items: center;
  width: 44px;
  height: 44px;
  margin-bottom: 14px;
  color: var(--color-danger);
  background: var(--color-danger-soft);
  border-radius: 50%;
}

.error-title {
  margin: 0;
  font-size: 16px;
  font-weight: 600;
}

.error-description {
  max-width: 460px;
  margin: 6px 0 18px;
  color: var(--color-text-muted);
  font-size: var(--font-size-body);
}
</style>
