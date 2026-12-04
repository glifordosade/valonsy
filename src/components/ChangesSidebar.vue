<script setup lang="ts">
import { computed, shallowRef, useTemplateRef } from 'vue'
import OcticonIcon from './OcticonIcon.vue'
import { getInitials } from '../utils/format'
import type { Account, ChangedFile, StashInfo } from '../types/desktop'

const props = defineProps<{
  changes: readonly ChangedFile[]
  filteredChanges: readonly ChangedFile[]
  activeFilePath: string | null
  checkedFiles: Readonly<Record<string, boolean>>
  filterText: string
  showFilter: boolean
  currentBranch: string
  authorName: string
  authorEmail: string
  activeAccount: Account | null
  showCommitLengthWarning: boolean
  stashes: readonly StashInfo[]
  showStashedChanges: boolean
  undoableCommit: { summary: string; description: string; sha: string } | null
  operationInProgress: string | null
}>()

const emit = defineEmits<{
  'update:filterText': [val: string]
  selectFile: [file: ChangedFile]
  toggleFileChecked: [path: string, checked: boolean]
  toggleAllChecked: [checked: boolean]
  commit: [payload: { summary: string; description: string; coAuthors: string[]; amend: boolean; noVerify: boolean; signoff: boolean }]
  undoCommit: []
  discardFile: [file: ChangedFile]
  discardAll: []
  stashAll: []
  toggleStashed: []
  openInEditor: [relPath: string]
  revealInFileManager: [relPath: string]
  abortOperation: [op: string]
  continueOperation: [op: string]
}>()

const summary = shallowRef('')
const description = shallowRef('')
const showCoAuthors = shallowRef(false)
const coAuthorsText = shallowRef('')
const amend = shallowRef(false)
const noVerify = shallowRef(false)
const signoff = shallowRef(false)
const showCommitOptions = shallowRef(false)

const summaryInput = useTemplateRef<HTMLInputElement>('summaryInput')

const checkedCount = computed(
  () => props.changes.filter(f => props.checkedFiles[f.path] !== false).length
)

const allChecked = computed(
  () => props.changes.length > 0 && checkedCount.value === props.changes.length
)

const summaryTooLong = computed(
  () => props.showCommitLengthWarning && summary.value.length > 50
)

const canCommit = computed(
  () => summary.value.trim().length > 0 && (checkedCount.value > 0 || amend.value)
)

function statusBadge(status: ChangedFile['status']): { glyph: string; cls: string; title: string } {
  switch (status) {
    case 'added':
      return { glyph: '+', cls: 'status-added', title: 'New file' }
    case 'deleted':
      return { glyph: '-', cls: 'status-deleted', title: 'Deleted' }
    case 'renamed':
      return { glyph: '→', cls: 'status-renamed', title: 'Renamed' }
    case 'conflicted':
      return { glyph: '!', cls: 'status-conflicted', title: 'Conflicted' }
    default:
      return { glyph: '●', cls: 'status-modified', title: 'Modified' }
  }
}

function submitCommit() {
  if (!canCommit.value) return
  const coAuthors = coAuthorsText.value
    .split('\n')
    .map(l => l.trim())
    .filter(Boolean)
  emit('commit', {
    summary: summary.value,
    description: description.value,
    coAuthors,
    amend: amend.value,
    noVerify: noVerify.value,
    signoff: signoff.value,
  })
  summary.value = ''
  description.value = ''
  coAuthorsText.value = ''
  amend.value = false
}

function focusSummary() {
  summaryInput.value?.focus()
}

defineExpose({ focusSummary, summary, description })
</script>

<template>
  <div class="changes-sidebar">
    <!-- Operation in progress banner (merge/rebase/cherry-pick) -->
    <div v-if="operationInProgress" class="operation-banner">
      <div class="op-title">{{ operationInProgress.toUpperCase() }} in progress</div>
      <div class="op-actions">
        <button type="button" class="gh-btn gh-btn-primary" @click="emit('continueOperation', operationInProgress)">
          Continue
        </button>
        <button type="button" class="gh-btn" @click="emit('abortOperation', operationInProgress)">
          Abort
        </button>
      </div>
    </div>

    <!-- Filter & Select All header -->
    <div class="changes-header">
      <label class="select-all-label">
        <input
          type="checkbox"
          :checked="allChecked"
          :indeterminate="checkedCount > 0 && checkedCount < changes.length"
          @change="emit('toggleAllChecked', ($event.target as HTMLInputElement).checked)"
        />
        <span>{{ changes.length }} changed file{{ changes.length === 1 ? '' : 's' }}</span>
      </label>

      <div class="header-mini-actions">
        <button
          v-if="changes.length > 0"
          type="button"
          class="mini-icon-btn"
          title="Stash all changes"
          @click="emit('stashAll')"
        >
          <OcticonIcon name="archive" :size="13" />
        </button>
        <button
          v-if="changes.length > 0"
          type="button"
          class="mini-icon-btn"
          title="Discard all changes"
          @click="emit('discardAll')"
        >
          <OcticonIcon name="trash" :size="13" />
        </button>
      </div>
    </div>

    <div v-if="showFilter" class="changes-filter-box">
      <OcticonIcon name="search" :size="13" />
      <input
        :value="filterText"
        type="text"
        placeholder="Filter changed files"
        @input="emit('update:filterText', ($event.target as HTMLInputElement).value)"
      />
    </div>

    <!-- Changed Files List -->
    <div class="changes-file-list">
      <div v-if="changes.length === 0" class="no-changes-list-msg">
        No local changes
      </div>
      <div
        v-for="file in filteredChanges"
        :key="file.path"
        class="file-row"
        :class="{ active: activeFilePath === file.path && !showStashedChanges }"
        @click="emit('selectFile', file)"
      >
        <input
          type="checkbox"
          :checked="checkedFiles[file.path] !== false"
          @click.stop
          @change="emit('toggleFileChecked', file.path, ($event.target as HTMLInputElement).checked)"
        />
        <span class="file-path" :title="file.path">{{ file.path }}</span>
        <div class="file-row-actions" @click.stop>
          <button
            type="button"
            class="mini-icon-btn"
            title="Discard changes"
            @click="emit('discardFile', file)"
          >
            <OcticonIcon name="x" :size="11" />
          </button>
        </div>
        <span
          class="status-badge"
          :class="statusBadge(file.status).cls"
          :title="statusBadge(file.status).title"
        >
          {{ statusBadge(file.status).glyph }}
        </span>
      </div>
    </div>

    <!-- Stashed Changes entry -->
    <button
      v-if="stashes.length > 0"
      type="button"
      class="stash-banner-btn"
      :class="{ active: showStashedChanges }"
      @click="emit('toggleStashed')"
    >
      <OcticonIcon name="archive" :size="14" />
      <span>Stashed Changes ({{ stashes.length }})</span>
    </button>

    <!-- Undo last commit banner -->
    <div v-if="undoableCommit" class="undo-banner">
      <div class="undo-meta">
        <div class="undo-title">Committed</div>
        <div class="undo-summary">{{ undoableCommit.summary }}</div>
      </div>
      <button type="button" class="gh-btn" @click="emit('undoCommit')">Undo</button>
    </div>

    <!-- Commit Message Form -->
    <div class="commit-panel">
      <div class="commit-summary-row">
        <div class="commit-avatar" :title="authorName || activeAccount?.login || 'Git Author'">
          <img v-if="activeAccount?.avatarUrl" :src="activeAccount.avatarUrl" alt="" />
          <span v-else>{{ getInitials(authorName || activeAccount?.login || 'GH') }}</span>
        </div>
        <input
          ref="summaryInput"
          v-model="summary"
          type="text"
          class="gh-input"
          placeholder="Summary (required)"
          @keydown.ctrl.enter="submitCommit"
        />
      </div>

      <div v-if="summaryTooLong" class="summary-length-warning">
        <OcticonIcon name="alert" :size="12" />
        <span>Great commit summaries contain fewer than 50 characters.</span>
      </div>

      <textarea
        v-model="description"
        class="gh-textarea commit-desc"
        wrap="soft"
        placeholder="Description"
        @keydown.ctrl.enter="submitCommit"
      />

      <div v-if="showCoAuthors" class="coauthors-box">
        <textarea
          v-model="coAuthorsText"
          class="gh-textarea"
          rows="2"
          placeholder="Co-authors (one per line: Name <email@example.com>)"
        />
      </div>

      <div class="commit-toolbar">
        <button
          type="button"
          class="link-btn"
          @click="showCoAuthors = !showCoAuthors"
        >
          {{ showCoAuthors ? 'Hide co-authors' : '+ Co-authors' }}
        </button>
        <button
          type="button"
          class="link-btn"
          @click="showCommitOptions = !showCommitOptions"
        >
          Options
        </button>
      </div>

      <div v-if="showCommitOptions" class="commit-options">
        <label><input v-model="amend" type="checkbox" /> Amend last commit</label>
        <label><input v-model="signoff" type="checkbox" /> Sign-off commit</label>
        <label><input v-model="noVerify" type="checkbox" /> Bypass hooks (--no-verify)</label>
      </div>

      <button
        type="button"
        class="gh-btn gh-btn-primary commit-submit-btn"
        :disabled="!canCommit"
        @click="submitCommit"
      >
        {{ amend ? 'Amend last commit' : `Commit to ${currentBranch}` }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.changes-sidebar {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
}

.operation-banner {
  padding: 8px 10px;
  background-color: var(--banner-warning-background);
  border-bottom: 1px solid var(--box-border-color);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}

.op-title {
  font-weight: 600;
  font-size: 11px;
}

.op-actions {
  display: flex;
  gap: 4px;
}

.changes-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 6px 10px;
  border-bottom: 1px solid var(--box-border-color);
  background-color: var(--box-alt-background-color);
}

.select-all-label {
  display: flex;
  align-items: center;
  gap: 6px;
  font-weight: 600;
  cursor: pointer;
}

.header-mini-actions {
  display: flex;
  gap: 4px;
}

.mini-icon-btn {
  background: transparent;
  border: none;
  padding: 3px;
  border-radius: 4px;
  cursor: pointer;
  color: var(--text-secondary-color);
  display: inline-flex;
  align-items: center;
}

.mini-icon-btn:hover {
  background-color: var(--box-hover-background-color);
  color: var(--text-color);
}

.changes-filter-box {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px 10px;
  border-bottom: 1px solid var(--box-border-color);
  background-color: var(--input-background-color);
  color: var(--text-secondary-color);
}

.changes-filter-box input {
  width: 100%;
  border: none;
  outline: none;
  background: transparent;
  color: var(--text-color);
}

.changes-file-list {
  flex: 1;
  overflow-y: auto;
  min-height: 0;
}

.no-changes-list-msg {
  padding: 20px 10px;
  text-align: center;
  color: var(--text-secondary-color);
}

.file-row {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px 10px;
  border-bottom: 1px solid var(--box-border-color);
  cursor: pointer;
  content-visibility: auto;
  contain-intrinsic-size: 0 30px;
}

.file-row:hover {
  background-color: var(--box-hover-background-color);
}

.file-row.active {
  background-color: var(--box-selected-active-background-color);
  color: var(--box-selected-active-text-color);
}

.file-row.active .mini-icon-btn {
  color: rgba(255, 255, 255, 0.9);
}

.file-row.active .mini-icon-btn:hover {
  background-color: rgba(255, 255, 255, 0.2);
  color: #ffffff;
}

.file-row-actions {
  display: none;
}

.file-row:hover .file-row-actions {
  display: flex;
}

.file-path {
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.status-badge {
  width: 16px;
  height: 16px;
  border-radius: 3px;
  font-size: 11px;
  font-weight: 700;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.status-added {
  color: var(--color-new);
}

.status-modified {
  color: var(--color-modified);
}

.status-deleted {
  color: var(--color-deleted);
}

.status-renamed {
  color: var(--color-renamed);
}

.status-conflicted {
  color: var(--color-conflicted);
}

.file-row.active .status-badge {
  color: #ffffff;
}

.stash-banner-btn {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 10px;
  border: none;
  border-top: 1px solid var(--box-border-color);
  background-color: var(--box-alt-background-color);
  color: var(--text-color);
  font-weight: 600;
  cursor: pointer;
  text-align: left;
}

.stash-banner-btn.active {
  background-color: var(--box-selected-background-color);
}

.undo-banner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 8px 10px;
  border-top: 1px solid var(--box-border-color);
  background-color: var(--box-alt-background-color);
}

.undo-meta {
  min-width: 0;
}

.undo-title {
  font-size: 11px;
  color: var(--text-secondary-color);
}

.undo-summary {
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.commit-panel {
  border-top: 1px solid var(--box-border-color);
  padding: 10px;
  background-color: var(--box-alt-background-color);
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.commit-summary-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.commit-avatar {
  width: 26px;
  height: 26px;
  border-radius: 50%;
  background-color: #0366d6;
  color: #ffffff;
  font-size: 10px;
  font-weight: 600;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
  flex-shrink: 0;
}

.commit-avatar img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.summary-length-warning {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: 11px;
  color: var(--warning-color);
}

.commit-desc {
  width: 100%;
  height: auto;
  aspect-ratio: 4 / 3;
  max-height: 360px;
  resize: none;
  overflow-y: auto;
  overflow-x: hidden;
  white-space: pre-wrap;
  overflow-wrap: break-word;
  word-break: break-word;
}

.commit-toolbar {
  display: flex;
  justify-content: space-between;
  font-size: 11px;
}

.commit-options {
  display: flex;
  flex-direction: column;
  gap: 4px;
  font-size: 11px;
  padding: 4px 0;
}

.commit-options label {
  display: flex;
  align-items: center;
  gap: 6px;
}

.commit-submit-btn {
  width: 100%;
}
</style>
