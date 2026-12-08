<script setup lang="ts">
withDefaults(defineProps<{ size?: number }>(), { size: 28 });
</script>

<template>
  <span class="brand-mark" :style="{ '--mark-size': `${size}px` }">
    <svg class="brand-cloud" viewBox="0 0 24 24" aria-hidden="true">
      <path
        fill="currentColor"
        d="M17.5 19H7a4 4 0 0 1-.9-7.9A6 6 0 0 1 17.8 9a4.5 4.5 0 0 1-.3 10Z"
      />
    </svg>
  </span>
</template>

<style scoped>
.brand-mark {
  display: grid;
  flex: none;
  place-items: center;
  width: var(--mark-size);
  height: var(--mark-size);
  color: #fff;
  background: var(--color-primary);
  border-radius: calc(var(--mark-size) * 0.28);
}

.brand-cloud {
  display: block;
  width: 64%;
  height: 64%;
}
</style>
