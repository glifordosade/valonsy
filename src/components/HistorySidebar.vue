<script setup lang="ts">
import { computed, shallowRef } from 'vue'
import { formatRelativeTime, getAvatarColor, getInitials } from '../utils/format'
import type { BranchInfo, CommitInfo } from '../types/desktop'

const props = defineProps<{
  commits: readonly CommitInfo[]
  branches: readonly BranchInfo[]
  selectedCommitSha: string | null
  compareBranch: string | null
  preferAbsoluteDates: boolean
}>()

const emit = defineEmits<{
  selectCommit: [sha: string]
  'update:compareBranch': [branch: string | null]
  revertCommit: [sha: string]
  cherryPickCommit: [sha: string]
  createBranchFromCommit: [sha: string]
  createTagFromCommit: [sha: string]
  checkoutCommit: [sha: string]
  copySha: [sha: string]
}>()

const searchQuery = shallowRef('')
const contextMenuSha = shallowRef<string | null>(null)

const filteredCommits = computed(() => {
  const q = searchQuery.value.trim().toLowerCase()
  if (!q) return props.commits
  return props.commits.filter(
    c =>
      c.summary.toLowerCase().includes(q) ||
      c.authorName.toLowerCase().includes(q) ||
      c.shortSha.toLowerCase().includes(q)
  )
})

function toggleActions(sha: string) {
  contextMenuSha.value = contextMenuSha.value === sha ? null : sha
}
</script>

<template>
  <div class="history-sidebar">
    <div class="history-controls">
      <input
        v-model="searchQuery"
        type="text"
        class="gh-input"
        placeholder="Filter commits"
      />
      <select
        :value="compareBranch ?? ''"
        class="gh-select compare-select"
        title="Compare to branch"
        @change="emit('update:compareBranch', ($event.target as HTMLSelectElement).value || null)"
      >
        <option value="">All commits on current branch</option>
        <option
          v-for="b in branches.filter(x => !x.isCurrent && !x.isRemote)"
          :key="b.name"
          :value="b.name"
        >
          Ahead of {{ b.name }}
        </option>
      </select>
    </div>

    <div class="commit-list">
      <div v-if="filteredCommits.length === 0" class="empty-history">
        No commits found
      </div>
      <div
        v-for="c in filteredCommits"
        :key="c.sha"
        class="commit-item"
        :class="{ active: selectedCommitSha === c.sha }"
        @click="emit('selectCommit', c.sha)"
        @contextmenu.prevent="toggleActions(c.sha)"
      >
        <div class="commit-summary">{{ c.summary }}</div>
        <div class="commit-byline">
          <span
            class="author-dot"
            :style="{ backgroundColor: getAvatarColor(c.authorEmail || c.authorName) }"
          >
            {{ getInitials(c.authorName) }}
          </span>
          <span class="commit-author">{{ c.authorName }}</span>
          <span class="commit-time">· {{ formatRelativeTime(c.timestamp, preferAbsoluteDates) }}</span>
        </div>
        <div v-if="c.refs.length > 0" class="commit-refs">
          <span v-for="r in c.refs.slice(0, 3)" :key="r" class="ref-pill">{{ r }}</span>
        </div>
        <div v-if="contextMenuSha === c.sha" class="commit-context-actions" @click.stop>
          <button type="button" class="gh-btn" @click="emit('revertCommit', c.sha); contextMenuSha = null">Revert</button>
          <button type="button" class="gh-btn" @click="emit('cherryPickCommit', c.sha); contextMenuSha = null">Cherry-pick</button>
          <button type="button" class="gh-btn" @click="emit('createBranchFromCommit', c.sha); contextMenuSha = null">New branch</button>
          <button type="button" class="gh-btn" @click="emit('createTagFromCommit', c.sha); contextMenuSha = null">Tag</button>
          <button type="button" class="gh-btn" @click="emit('checkoutCommit', c.sha); contextMenuSha = null">Checkout</button>
          <button type="button" class="gh-btn" @click="emit('copySha', c.sha); contextMenuSha = null">Copy SHA</button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.history-sidebar {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
}

.history-controls {
  padding: 8px;
  border-bottom: 1px solid var(--box-border-color);
  display: flex;
  flex-direction: column;
  gap: 6px;
  background-color: var(--box-alt-background-color);
}

.compare-select {
  font-size: 11px;
}

.commit-list {
  flex: 1;
  overflow-y: auto;
  min-height: 0;
}

.empty-history {
  padding: 20px;
  text-align: center;
  color: var(--text-secondary-color);
}

.commit-item {
  padding: 8px 10px;
  border-bottom: 1px solid var(--box-border-color);
  cursor: pointer;
  content-visibility: auto;
  contain-intrinsic-size: 0 54px;
}

.commit-item:hover {
  background-color: var(--box-hover-background-color);
}

.commit-item.active {
  background-color: var(--box-selected-active-background-color);
  color: var(--box-selected-active-text-color);
}

.commit-summary {
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  margin-bottom: 4px;
}

.commit-byline {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: 11px;
  color: var(--text-secondary-color);
}

.commit-item.active .commit-byline {
  color: rgba(255, 255, 255, 0.85);
}

.author-dot {
  width: 16px;
  height: 16px;
  border-radius: 50%;
  color: #ffffff;
  font-size: 8px;
  font-weight: 700;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
}

.commit-author {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.commit-time {
  flex-shrink: 0;
}

.commit-refs {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  margin-top: 5px;
}

.ref-pill {
  font-size: 10px;
  padding: 1px 6px;
  border-radius: 4px;
  background-color: var(--box-alt-background-color);
  border: 1px solid var(--box-border-color);
  color: var(--text-color);
}

.commit-item.active .ref-pill {
  background-color: rgba(255, 255, 255, 0.18);
  border-color: rgba(255, 255, 255, 0.35);
  color: #ffffff;
}

.commit-context-actions {
  margin-top: 6px;
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}

.commit-context-actions .gh-btn {
  min-height: 22px;
  padding: 2px 6px;
  font-size: 10px;
}
</style>
