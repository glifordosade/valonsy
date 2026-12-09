<script setup lang="ts">
import OcticonIcon from './OcticonIcon.vue'
import type { ToastItem } from '../types/desktop'

defineProps<{
  toasts: readonly ToastItem[]
}>()

const emit = defineEmits<{
  dismiss: [id: number]
}>()

async function runAction(item: ToastItem) {
  if (!item.action) return
  await item.action.onClick()
}
</script>

<template>
  <div class="toast-stack-region" aria-live="polite" aria-atomic="false">
    <TransitionGroup name="toast-stack" tag="div" class="toast-stack-list">
      <div
        v-for="item in toasts"
        :key="item.id"
        class="toast-card"
        :class="`toast-${item.variant}`"
        role="status"
      >
        <div class="toast-accent" aria-hidden="true" />
        <div class="toast-icon" aria-hidden="true">
          <OcticonIcon
            :name="item.variant === 'error' ? 'alert' : item.variant === 'success' ? 'check' : 'bell'"
            :size="14"
          />
        </div>
        <div class="toast-body">
          <div class="toast-message">{{ item.message }}</div>
          <div v-if="item.detail" class="toast-detail" :title="item.detail">{{ item.detail }}</div>
        </div>
        <div class="toast-actions">
          <button
            v-if="item.action"
            type="button"
            class="toast-action-btn"
            @click="runAction(item)"
          >
            {{ item.action.label }}
          </button>
          <button
            type="button"
            class="toast-close-btn"
            aria-label="Close notification"
            title="Close"
            @click="emit('dismiss', item.id)"
          >
            ×
          </button>
        </div>
      </div>
    </TransitionGroup>
  </div>
</template>

<style scoped>
.toast-stack-region {
  position: fixed;
  top: 40px;
  right: 16px;
  width: 340px;
  max-width: calc(100vw - 32px);
  z-index: 9999;
  pointer-events: none;
}

.toast-stack-list {
  position: relative;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.toast-card {
  pointer-events: auto;
  position: relative;
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  padding: 10px 10px 10px 13px;
  border-radius: 10px;
  background-color: var(--box-background-color);
  color: var(--text-color);
  border: 1px solid var(--box-border-contrast-color);
  box-shadow: var(--base-box-shadow);
  overflow: hidden;
  user-select: text;
}

.toast-accent {
  position: absolute;
  left: 0;
  top: 0;
  bottom: 0;
  width: 4px;
  background-color: var(--focus-color);
}

.toast-success .toast-accent {
  background-color: var(--color-new);
}

.toast-warning .toast-accent {
  background-color: var(--color-modified);
}

.toast-error .toast-accent {
  background-color: var(--color-deleted);
}

.toast-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  color: var(--focus-color);
}

.toast-success .toast-icon {
  color: var(--color-new);
}

.toast-warning .toast-icon {
  color: var(--color-modified);
}

.toast-error .toast-icon {
  color: var(--color-deleted);
}

.toast-body {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.toast-message {
  font-size: 12px;
  font-weight: 600;
  line-height: 1.35;
  overflow-wrap: break-word;
  word-break: break-word;
}

.toast-detail {
  font-size: 11px;
  color: var(--text-secondary-color);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.toast-actions {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
}

.toast-action-btn {
  padding: 3px 9px;
  border-radius: 6px;
  border: 1px solid var(--secondary-button-border-color);
  background-color: var(--secondary-button-background);
  color: var(--secondary-button-text-color);
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
  transition: background-color 120ms ease;
}

.toast-action-btn:hover {
  background-color: var(--secondary-button-hover-background);
}

.toast-close-btn {
  width: 22px;
  height: 22px;
  border-radius: 5px;
  border: none;
  background: transparent;
  color: var(--text-secondary-color);
  font-size: 16px;
  line-height: 1;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  padding: 0;
}

.toast-close-btn:hover {
  background-color: var(--box-hover-background-color);
  color: var(--text-color);
}

/* Enter: slide from right to left */
.toast-stack-enter-active {
  transition: transform 0.28s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.22s ease;
}

.toast-stack-enter-from {
  opacity: 0;
  transform: translateX(calc(100% + 28px));
}

/* Leave: fade and slide out while remaining cards shift upward smoothly (FIFO stack) */
.toast-stack-leave-active {
  position: absolute;
  left: 0;
  right: 0;
  transition: transform 0.24s cubic-bezier(0.4, 0, 1, 1), opacity 0.2s ease;
}

.toast-stack-leave-to {
  opacity: 0;
  transform: translateX(calc(100% + 28px));
}

.toast-stack-move {
  transition: transform 0.28s cubic-bezier(0.22, 1, 0.36, 1);
}
</style>
