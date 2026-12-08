<script setup lang="ts">
import type { TransferTask } from "../types/contracts";
import TransferItem from "./TransferItem.vue";

defineProps<{ tasks: TransferTask[] }>();
const emit = defineEmits<{
  cancel: [id: string];
  retry: [id: string];
}>();
</script>

<template>
  <div class="transfer-list panel">
    <TransferItem
      v-for="task in tasks"
      :key="task.id"
      :task="task"
      @cancel="emit('cancel', task.id)"
      @retry="emit('retry', task.id)"
    />
  </div>
</template>

<style scoped>
.transfer-list {
  overflow: hidden;
}
</style>
