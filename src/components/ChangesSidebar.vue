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
  viewMode: 'unified' | 'split'
  treeMode: boolean
  activeDiffStaged?: boolean
}>()

const emit = defineEmits<{
  'update:filterText': [val: string]
  'update:viewMode': [mode: 'unified' | 'split']
  'update:treeMode': [enabled: boolean]
  selectFile: [file: ChangedFile, preferStaged?: boolean]
  toggleFileChecked: [path: string, checked: boolean]
  toggleAllChecked: [checked: boolean]
  stageFiles: [paths: string[]]
  unstageFiles: [paths: string[]]
  resolveConflict: [path: string, strategy: 'ours' | 'theirs' | 'resolved']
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
const collapsedDirs = shallowRef<Record<string, boolean>>({})

const summaryInput = useTemplateRef<HTMLInputElement>('summaryInput')

const stagedChanges = computed(() =>
  props.filteredChanges.filter(f => f.staged)
)

const unstagedChanges = computed(() =>
  props.filteredChanges.filter(f => f.unstaged || (!f.staged && !f.unstaged))
)

const allStagedCount = computed(
  () => props.changes.filter(f => f.staged).length
)

const checkedCount = computed(
  () => props.changes.filter(f => props.checkedFiles[f.path] !== false).length
)

const allChecked = computed(
  () => props.changes.length > 0 && checkedCount.value === props.changes.length
)

const summaryTooLong = computed(
  () => props.showCommitLengthWarning && summary.value.length > 50
)

const canCommit = computed(() => {
  if (summary.value.trim().length === 0) return false
  if (amend.value) return true
  if (props.viewMode === 'split') return allStagedCount.value > 0
  return checkedCount.value > 0
})

interface FlatTreeRow {
  type: 'dir' | 'file'
  key: string
  depth: number
  label: string
  dirKey?: string
  count?: number
  file?: ChangedFile
}

interface TreeBuildNode {
  dirs: Map<string, TreeBuildNode>
  files: { name: string; file: ChangedFile }[]
}

function buildFlatTreeRows(files: readonly ChangedFile[], sectionPrefix: string): FlatTreeRow[] {
  const root: TreeBuildNode = { dirs: new Map(), files: [] }
  for (const file of files) {
    const parts = file.path.split('/').filter(Boolean)
    if (parts.length <= 1) {
      root.files.push({ name: file.path, file })
      continue
    }
    let cur = root
    for (let i = 0; i < parts.length - 1; i++) {
      const seg = parts[i]
      let next = cur.dirs.get(seg)
      if (!next) {
        next = { dirs: new Map(), files: [] }
        cur.dirs.set(seg, next)
      }
      cur = next
    }
    cur.files.push({ name: parts[parts.length - 1], file })
  }

  function countNodeFiles(node: TreeBuildNode): number {
    let total = node.files.length
    for (const child of node.dirs.values()) {
      total += countNodeFiles(child)
    }
    return total
  }

  const rows: FlatTreeRow[] = []
  function walk(node: TreeBuildNode, depth: number, parentPath: string) {
    const dirEntries = Array.from(node.dirs.entries()).sort((a, b) => a[0].localeCompare(b[0]))
    for (const [dirName, child] of dirEntries) {
      const dirPath = parentPath ? `${parentPath}/${dirName}` : dirName
      const dirKey = `${sectionPrefix}:${dirPath}`
      rows.push({
        type: 'dir',
        key: `dir:${dirKey}`,
        depth,
        label: dirName,
        dirKey,
        count: countNodeFiles(child),
      })
      if (!collapsedDirs.value[dirKey]) {
        walk(child, depth + 1, dirPath)
      }
    }
    const sortedFiles = [...node.files].sort((a, b) => a.name.localeCompare(b.name))
    for (const entry of sortedFiles) {
      rows.push({
        type: 'file',
        key: `file:${sectionPrefix}:${entry.file.path}`,
        depth,
        label: entry.name,
        file: entry.file,
      })
    }
  }
  walk(root, 0, '')
  return rows
}

const unifiedTreeRows = computed(() =>
  props.treeMode ? buildFlatTreeRows(props.filteredChanges, 'all') : []
)

const stagedTreeRows = computed(() =>
  props.treeMode && props.viewMode === 'split' ? buildFlatTreeRows(stagedChanges.value, 'staged') : []
)

const unstagedTreeRows = computed(() =>
  props.treeMode && props.viewMode === 'split' ? buildFlatTreeRows(unstagedChanges.value, 'unstaged') : []
)

function toggleDir(dirKey: string) {
  collapsedDirs.value = {
    ...collapsedDirs.value,
    [dirKey]: !collapsedDirs.value[dirKey],
  }
}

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
      <label v-if="viewMode === 'unified'" class="select-all-label">
        <input
          type="checkbox"
          :checked="allChecked"
          :indeterminate="checkedCount > 0 && checkedCount < changes.length"
          @change="emit('toggleAllChecked', ($event.target as HTMLInputElement).checked)"
        />
        <span>{{ changes.length }} changed file{{ changes.length === 1 ? '' : 's' }}</span>
      </label>
      <span v-else class="split-summary-label">
        {{ allStagedCount }} staged · {{ unstagedChanges.length }} unstaged
      </span>

      <div class="header-mini-actions">
        <button
          type="button"
          class="mini-mode-btn"
          :class="{ active: viewMode === 'split' }"
          title="Toggle Split (Staged / Unstaged) vs Unified file list"
          @click="emit('update:viewMode', viewMode === 'split' ? 'unified' : 'split')"
        >
          {{ viewMode === 'split' ? 'Split' : 'Unified' }}
        </button>
        <button
          type="button"
          class="mini-mode-btn"
          :class="{ active: treeMode }"
          title="Toggle Tree View vs Flat list"
          @click="emit('update:treeMode', !treeMode)"
        >
          {{ treeMode ? 'Tree' : 'Flat' }}
        </button>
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
    <div v-if="viewMode === 'unified'" class="changes-file-list">
      <div v-if="changes.length === 0" class="no-changes-list-msg">
        No local changes
      </div>
      <template v-else-if="treeMode">
        <template v-for="row in unifiedTreeRows" :key="row.key">
          <div
            v-if="row.type === 'dir'"
            class="tree-dir-row"
            :style="{ paddingLeft: `${8 + row.depth * 14}px` }"
            @click="toggleDir(row.dirKey!)"
          >
            <OcticonIcon :name="collapsedDirs[row.dirKey!] ? 'chevron-right' : 'chevron-down'" :size="12" />
            <OcticonIcon name="file-directory" :size="13" />
            <span class="tree-dir-label">{{ row.label }}</span>
            <span class="tree-dir-count">{{ row.count }}</span>
          </div>
          <div
            v-else-if="row.file"
            class="file-row"
            :class="{ active: activeFilePath === row.file.path && !showStashedChanges }"
            :style="{ paddingLeft: `${8 + row.depth * 14}px` }"
            @click="emit('selectFile', row.file)"
          >
            <input
              type="checkbox"
              :checked="checkedFiles[row.file.path] !== false"
              @click.stop
              @change="emit('toggleFileChecked', row.file.path, ($event.target as HTMLInputElement).checked)"
            />
            <span class="file-path" :title="row.file.path">{{ row.label }}</span>
            <div class="file-row-actions" @click.stop>
              <button type="button" class="mini-icon-btn" title="Discard changes" @click="emit('discardFile', row.file)">
                <OcticonIcon name="x" :size="11" />
              </button>
            </div>
            <span class="status-badge" :class="statusBadge(row.file.status).cls" :title="statusBadge(row.file.status).title">
              {{ statusBadge(row.file.status).glyph }}
            </span>
          </div>
        </template>
      </template>
      <template v-else>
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
      </template>
    </div>

    <!-- Split Staged vs Unstaged Files List (Sourcetree workflow) -->
    <div v-else class="changes-split-lists">
      <div class="split-pane">
        <div class="split-pane-header">
          <span>Staged Files ({{ stagedChanges.length }})</span>
          <button
            v-if="stagedChanges.length > 0"
            type="button"
            class="mini-mode-btn"
            @click="emit('unstageFiles', stagedChanges.map(f => f.path))"
          >
            Unstage All
          </button>
        </div>
        <div class="split-pane-scroll">
          <div v-if="stagedChanges.length === 0" class="no-changes-sub-msg">No files staged for commit</div>
          <template v-else-if="treeMode">
            <template v-for="row in stagedTreeRows" :key="row.key">
              <div
                v-if="row.type === 'dir'"
                class="tree-dir-row"
                :style="{ paddingLeft: `${8 + row.depth * 14}px` }"
                @click="toggleDir(row.dirKey!)"
              >
                <OcticonIcon :name="collapsedDirs[row.dirKey!] ? 'chevron-right' : 'chevron-down'" :size="12" />
                <OcticonIcon name="file-directory" :size="13" />
                <span class="tree-dir-label">{{ row.label }}</span>
                <span class="tree-dir-count">{{ row.count }}</span>
              </div>
              <div
                v-else-if="row.file"
                class="file-row"
                :class="{ active: activeFilePath === row.file.path && activeDiffStaged && !showStashedChanges }"
                :style="{ paddingLeft: `${8 + row.depth * 14}px` }"
                @click="emit('selectFile', row.file, true)"
              >
                <span class="file-path" :title="row.file.path">{{ row.label }}</span>
                <div class="file-row-actions" @click.stop>
                  <button type="button" class="mini-icon-btn" title="Unstage file" @click="emit('unstageFiles', [row.file.path])">
                    <OcticonIcon name="dash" :size="11" />
                  </button>
                </div>
                <span class="status-badge" :class="statusBadge(row.file.status).cls">{{ statusBadge(row.file.status).glyph }}</span>
              </div>
            </template>
          </template>
          <template v-else>
            <div
              v-for="file in stagedChanges"
              :key="`s-${file.path}`"
              class="file-row"
              :class="{ active: activeFilePath === file.path && activeDiffStaged && !showStashedChanges }"
              @click="emit('selectFile', file, true)"
            >
              <span class="file-path" :title="file.path">{{ file.path }}</span>
              <div class="file-row-actions" @click.stop>
                <button type="button" class="mini-icon-btn" title="Unstage file" @click="emit('unstageFiles', [file.path])">
                  <OcticonIcon name="dash" :size="11" />
                </button>
              </div>
              <span class="status-badge" :class="statusBadge(file.status).cls">{{ statusBadge(file.status).glyph }}</span>
            </div>
          </template>
        </div>
      </div>

      <div class="split-pane">
        <div class="split-pane-header">
          <span>Unstaged Files ({{ unstagedChanges.length }})</span>
          <button
            v-if="unstagedChanges.length > 0"
            type="button"
            class="mini-mode-btn"
            @click="emit('stageFiles', unstagedChanges.map(f => f.path))"
          >
            Stage All
          </button>
        </div>
        <div class="split-pane-scroll">
          <div v-if="unstagedChanges.length === 0" class="no-changes-sub-msg">No unstaged changes</div>
          <template v-else-if="treeMode">
            <template v-for="row in unstagedTreeRows" :key="row.key">
              <div
                v-if="row.type === 'dir'"
                class="tree-dir-row"
                :style="{ paddingLeft: `${8 + row.depth * 14}px` }"
                @click="toggleDir(row.dirKey!)"
              >
                <OcticonIcon :name="collapsedDirs[row.dirKey!] ? 'chevron-right' : 'chevron-down'" :size="12" />
                <OcticonIcon name="file-directory" :size="13" />
                <span class="tree-dir-label">{{ row.label }}</span>
                <span class="tree-dir-count">{{ row.count }}</span>
              </div>
              <div
                v-else-if="row.file"
                class="file-row"
                :class="{ active: activeFilePath === row.file.path && !activeDiffStaged && !showStashedChanges }"
                :style="{ paddingLeft: `${8 + row.depth * 14}px` }"
                @click="emit('selectFile', row.file, false)"
              >
                <span class="file-path" :title="row.file.path">{{ row.label }}</span>
                <div class="file-row-actions" @click.stop>
                  <button type="button" class="mini-icon-btn" title="Stage file" @click="emit('stageFiles', [row.file.path])">
                    <OcticonIcon name="plus" :size="11" />
                  </button>
                  <button type="button" class="mini-icon-btn" title="Discard changes" @click="emit('discardFile', row.file)">
                    <OcticonIcon name="x" :size="11" />
                  </button>
                </div>
                <span class="status-badge" :class="statusBadge(row.file.status).cls">{{ statusBadge(row.file.status).glyph }}</span>
              </div>
            </template>
          </template>
          <template v-else>
            <div
              v-for="file in unstagedChanges"
              :key="`u-${file.path}`"
              class="file-row"
              :class="{ active: activeFilePath === file.path && !activeDiffStaged && !showStashedChanges }"
              @click="emit('selectFile', file, false)"
            >
              <span class="file-path" :title="file.path">{{ file.path }}</span>
              <div class="file-row-actions" @click.stop>
                <button type="button" class="mini-icon-btn" title="Stage file" @click="emit('stageFiles', [file.path])">
                  <OcticonIcon name="plus" :size="11" />
                </button>
                <button type="button" class="mini-icon-btn" title="Discard changes" @click="emit('discardFile', file)">
                  <OcticonIcon name="x" :size="11" />
                </button>
              </div>
              <span class="status-badge" :class="statusBadge(file.status).cls">{{ statusBadge(file.status).glyph }}</span>
            </div>
          </template>
        </div>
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

.split-summary-label {
  font-size: 11px;
  font-weight: 600;
  color: var(--text-secondary-color);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mini-mode-btn {
  border: 1px solid var(--box-border-color);
  background-color: var(--box-background-color);
  color: var(--text-secondary-color);
  border-radius: 4px;
  font-size: 10px;
  font-weight: 600;
  padding: 2px 6px;
  cursor: pointer;
}

.mini-mode-btn:hover,
.mini-mode-btn.active {
  color: var(--text-color);
  border-color: var(--focus-color);
}

.mini-mode-btn.active {
  background-color: var(--box-selected-background-color);
}

.changes-split-lists {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.split-pane {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  border-bottom: 1px solid var(--box-border-color);
}

.split-pane-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 5px 10px;
  font-size: 11px;
  font-weight: 600;
  color: var(--text-secondary-color);
  background-color: var(--box-alt-background-color);
  border-bottom: 1px solid var(--box-border-color);
}

.split-pane-scroll {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
}

.no-changes-sub-msg {
  padding: 12px 10px;
  text-align: center;
  font-size: 11px;
  color: var(--text-secondary-color);
}

.tree-dir-row {
  display: flex;
  align-items: center;
  gap: 5px;
  padding: 5px 10px;
  font-size: 12px;
  font-weight: 600;
  color: var(--text-color);
  background-color: var(--box-alt-background-color);
  border-bottom: 1px solid var(--box-border-color);
  cursor: pointer;
}

.tree-dir-row:hover {
  background-color: var(--box-hover-background-color);
}

.tree-dir-label {
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tree-dir-count {
  font-size: 10px;
  color: var(--text-secondary-color);
}
</style>
