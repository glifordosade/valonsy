<script setup lang="ts">
import { computed } from 'vue'
import OcticonIcon from './OcticonIcon.vue'
import { expandTabs, formatRelativeTime } from '../utils/format'
import type {
  CommitFileChange,
  CommitInfo,
  DiffLine,
  FileDiff,
  RepositoryEntry,
  StashInfo,
} from '../types/desktop'

const props = defineProps<{
  repository: RepositoryEntry
  mode: 'changes' | 'history'
  showStashedChanges: boolean
  activeStash: StashInfo | null
  selectedStashFile: string | null
  stashDiff: FileDiff | null
  diff: FileDiff | null
  selectedCommit: CommitInfo | null
  commitFiles: readonly CommitFileChange[]
  selectedCommitFile: string | null
  showSideBySide: boolean
  hideWhitespace: boolean
  tabSize: number
  preferAbsoluteDates: boolean
  editorName: string
  activeFileConflicted?: boolean
  activeDiffStaged?: boolean
}>()

const emit = defineEmits<{
  toggleSideBySide: []
  toggleHideWhitespace: []
  selectCommitFile: [filePath: string]
  selectStashFile: [filePath: string]
  restoreStash: [stashName: string]
  discardStash: [stashName: string]
  closeStashView: []
  openInEditor: [relPath?: string]
  openFileManager: []
  viewOnGithub: []
  createPullRequest: []
  copySha: [sha: string]
  revertCommit: [sha: string]
  resetCommit: [sha: string, summary: string]
  createPatchFromCommit: [sha: string]
  openFileLog: [filePath: string]
  openBlame: [filePath: string, rev?: string]
  stageHunk: [hunkIndex: number]
  unstageHunk: [hunkIndex: number]
  discardHunk: [hunkIndex: number]
  resolveConflict: [filePath: string, strategy: 'ours' | 'theirs' | 'resolved']
  launchExternalDiff: [filePath: string, staged?: boolean]
  launchExternalMerge: [filePath: string]
}>()

const activeDiff = computed(() =>
  props.showStashedChanges ? props.stashDiff : props.diff
)

interface SplitRow {
  left: DiffLine | null
  right: DiffLine | null
}

const splitHunks = computed(() => {
  const diff = activeDiff.value
  if (!diff || !props.showSideBySide) return []
  return diff.hunks.map(h => ({
    header: h.header,
    rows: buildSplitRows(h.lines),
  }))
})

function buildSplitRows(lines: readonly DiffLine[]): SplitRow[] {
  const rows: SplitRow[] = []
  let i = 0
  while (i < lines.length) {
    const line = lines[i]
    if (line.kind === 'context') {
      rows.push({ left: line, right: line })
      i++
    } else if (line.kind === 'delete') {
      const deletes: DiffLine[] = []
      while (i < lines.length && lines[i].kind === 'delete') {
        deletes.push(lines[i])
        i++
      }
      const adds: DiffLine[] = []
      while (i < lines.length && lines[i].kind === 'add') {
        adds.push(lines[i])
        i++
      }
      const maxLen = Math.max(deletes.length, adds.length)
      for (let k = 0; k < maxLen; k++) {
        rows.push({ left: deletes[k] ?? null, right: adds[k] ?? null })
      }
    } else if (line.kind === 'add') {
      rows.push({ left: null, right: line })
      i++
    } else {
      i++
    }
  }
  return rows
}
</script>

<template>
  <div class="main-pane">
    <!-- Stashed Changes Viewer -->
    <template v-if="showStashedChanges && activeStash">
      <div class="stash-header-bar">
        <div>
          <strong>Stashed Changes</strong> — {{ activeStash.message }}
        </div>
        <div class="stash-actions">
          <button type="button" class="gh-btn gh-btn-primary" @click="emit('restoreStash', activeStash.name)">
            Restore
          </button>
          <button type="button" class="gh-btn gh-btn-danger" @click="emit('discardStash', activeStash.name)">
            Discard
          </button>
          <button type="button" class="gh-btn" @click="emit('closeStashView')">Close</button>
        </div>
      </div>

      <div class="split-view-body">
        <div class="sub-file-list">
          <button
            v-for="f in activeStash.files"
            :key="f"
            type="button"
            class="sub-file-btn"
            :class="{ active: selectedStashFile === f }"
            @click="emit('selectStashFile', f)"
          >
            {{ f }}
          </button>
        </div>
        <div class="diff-scroll-container">
          <div v-if="activeDiff && activeDiff.hunks.length > 0" class="diff-table">
            <template v-for="(hunk, hi) in activeDiff.hunks" :key="hi">
              <div class="diff-hunk-header">{{ hunk.header }}</div>
              <div
                v-for="(line, li) in hunk.lines"
                :key="li"
                class="diff-row"
                :class="`diff-${line.kind}`"
              >
                <span class="diff-ln">{{ line.oldLine ?? '' }}</span>
                <span class="diff-ln">{{ line.newLine ?? '' }}</span>
                <span class="diff-marker">{{ line.kind === 'add' ? '+' : line.kind === 'delete' ? '-' : ' ' }}</span>
                <span class="diff-code">{{ expandTabs(line.content, tabSize) }}</span>
              </div>
            </template>
          </div>
          <div v-else class="diff-empty-note">Select a stashed file to preview its diff.</div>
        </div>
      </div>
    </template>

    <!-- History Commit View -->
    <template v-else-if="mode === 'history'">
      <div v-if="selectedCommit" class="commit-detail-pane">
        <div class="commit-detail-header">
          <div class="commit-detail-title">{{ selectedCommit.summary }}</div>
          <div class="commit-detail-meta">
            <span><strong>{{ selectedCommit.authorName }}</strong></span>
            <span>committed {{ formatRelativeTime(selectedCommit.timestamp, preferAbsoluteDates) }}</span>
            <button
              type="button"
              class="sha-pill"
              title="Copy full SHA"
              @click="emit('copySha', selectedCommit.sha)"
            >
              {{ selectedCommit.shortSha }}
            </button>
            <button type="button" class="gh-btn" @click="emit('revertCommit', selectedCommit.sha)">
              Revert commit
            </button>
            <button type="button" class="gh-btn" @click="emit('resetCommit', selectedCommit.sha, selectedCommit.summary)">
              Reset…
            </button>
            <button type="button" class="gh-btn" @click="emit('createPatchFromCommit', selectedCommit.sha)">
              Patch…
            </button>
          </div>
          <pre v-if="selectedCommit.body" class="commit-detail-body">{{ selectedCommit.body }}</pre>
        </div>

        <div class="split-view-body">
          <div class="sub-file-list">
            <div class="sub-file-header">{{ commitFiles.length }} changed file{{ commitFiles.length === 1 ? '' : 's' }}</div>
            <button
              v-for="cf in commitFiles"
              :key="cf.path"
              type="button"
              class="sub-file-btn"
              :class="{ active: selectedCommitFile === cf.path }"
              @click="emit('selectCommitFile', cf.path)"
            >
              <span class="cf-status">{{ cf.status[0].toUpperCase() }}</span>
              <span class="cf-path">{{ cf.path }}</span>
            </button>
          </div>

          <div class="diff-area">
            <div v-if="activeDiff" class="diff-header-bar">
              <span class="diff-file-title">{{ activeDiff.path }}</span>
              <div class="diff-toolbar-controls">
                <span class="diff-stat-add">+{{ activeDiff.additions }}</span>
                <span class="diff-stat-del">-{{ activeDiff.deletions }}</span>
                <button
                  type="button"
                  class="gh-btn"
                  title="View commit history for this file"
                  @click="emit('openFileLog', activeDiff.path)"
                >
                  File Log
                </button>
                <button
                  type="button"
                  class="gh-btn"
                  title="View line-by-line blame annotations"
                  @click="emit('openBlame', activeDiff.path, selectedCommit.sha)"
                >
                  Blame
                </button>
                <button
                  type="button"
                  class="gh-btn"
                  :class="{ 'gh-btn-primary': hideWhitespace }"
                  @click="emit('toggleHideWhitespace')"
                >
                  Hide whitespace
                </button>
                <button
                  type="button"
                  class="gh-btn"
                  :class="{ 'gh-btn-primary': showSideBySide }"
                  @click="emit('toggleSideBySide')"
                >
                  <OcticonIcon name="columns" :size="13" />
                  <span>{{ showSideBySide ? 'Unified' : 'Split' }}</span>
                </button>
              </div>
            </div>

            <div class="diff-scroll-container">
              <div v-if="!activeDiff" class="diff-empty-note">Select a file to inspect changes.</div>
              <div v-else-if="activeDiff.isBinary" class="diff-empty-note">Binary file changed.</div>
              <div v-else-if="activeDiff.hunks.length === 0" class="diff-empty-note">No textual differences.</div>
              <div v-else-if="!showSideBySide" class="diff-table">
                <template v-for="(hunk, hi) in activeDiff.hunks" :key="hi">
                  <div class="diff-hunk-header">{{ hunk.header }}</div>
                  <div
                    v-for="(line, li) in hunk.lines"
                    :key="li"
                    class="diff-row"
                    :class="`diff-${line.kind}`"
                  >
                    <span class="diff-ln">{{ line.oldLine ?? '' }}</span>
                    <span class="diff-ln">{{ line.newLine ?? '' }}</span>
                    <span class="diff-marker">{{ line.kind === 'add' ? '+' : line.kind === 'delete' ? '-' : ' ' }}</span>
                    <span class="diff-code">{{ expandTabs(line.content, tabSize) }}</span>
                  </div>
                </template>
              </div>
              <div v-else class="diff-table">
                <template v-for="(hunk, hi) in splitHunks" :key="hi">
                  <div class="diff-hunk-header">{{ hunk.header }}</div>
                  <div v-for="(row, ri) in hunk.rows" :key="ri" class="diff-split-row">
                    <div class="split-half" :class="row.left ? `diff-${row.left.kind}` : 'diff-empty'">
                      <span class="diff-ln">{{ row.left?.oldLine ?? '' }}</span>
                      <span class="diff-code">{{ row.left ? expandTabs(row.left.content, tabSize) : '' }}</span>
                    </div>
                    <div class="split-half" :class="row.right ? `diff-${row.right.kind}` : 'diff-empty'">
                      <span class="diff-ln">{{ row.right?.newLine ?? '' }}</span>
                      <span class="diff-code">{{ row.right ? expandTabs(row.right.content, tabSize) : '' }}</span>
                    </div>
                  </div>
                </template>
              </div>
            </div>
          </div>
        </div>
      </div>
      <div v-else class="blankslate">
        <h2>No commit history yet</h2>
        <p>Create an initial commit from the Changes tab to begin tracking history.</p>
      </div>
    </template>

    <!-- Working Tree Changes Diff View -->
    <template v-else>
      <template v-if="activeDiff">
        <div class="diff-header-bar">
          <span class="diff-file-title">{{ activeDiff.path }}</span>
          <div class="diff-toolbar-controls">
            <span class="diff-stat-add">+{{ activeDiff.additions }}</span>
            <span class="diff-stat-del">-{{ activeDiff.deletions }}</span>
            <button
              type="button"
              class="gh-btn"
              title="View commit history for this file"
              @click="emit('openFileLog', activeDiff.path)"
            >
              File Log
            </button>
            <button
              type="button"
              class="gh-btn"
              title="View line-by-line blame annotations"
              @click="emit('openBlame', activeDiff.path)"
            >
              Blame
            </button>
            <button
              type="button"
              class="gh-btn"
              title="Open file in external diff tool"
              @click="emit('launchExternalDiff', activeDiff.path, !!activeDiffStaged)"
            >
              Ext Diff
            </button>
            <button
              type="button"
              class="gh-btn"
              @click="emit('openInEditor', activeDiff.path)"
            >
              <OcticonIcon name="code" :size="13" />
              <span>Open in {{ editorName }}</span>
            </button>
            <button
              type="button"
              class="gh-btn"
              :class="{ 'gh-btn-primary': hideWhitespace }"
              @click="emit('toggleHideWhitespace')"
            >
              Hide whitespace
            </button>
            <button
              type="button"
              class="gh-btn"
              :class="{ 'gh-btn-primary': showSideBySide }"
              @click="emit('toggleSideBySide')"
            >
              <OcticonIcon name="columns" :size="13" />
              <span>{{ showSideBySide ? 'Unified' : 'Split' }}</span>
            </button>
          </div>
        </div>

        <div v-if="activeFileConflicted && !showStashedChanges" class="conflict-resolve-bar">
          <span class="conflict-label">Conflict detected:</span>
          <button type="button" class="gh-btn" @click="emit('resolveConflict', activeDiff.path, 'ours')">
            Resolve using Mine
          </button>
          <button type="button" class="gh-btn" @click="emit('resolveConflict', activeDiff.path, 'theirs')">
            Resolve using Theirs
          </button>
          <button type="button" class="gh-btn gh-btn-primary" @click="emit('resolveConflict', activeDiff.path, 'resolved')">
            Mark Resolved
          </button>
          <button type="button" class="gh-btn" @click="emit('launchExternalMerge', activeDiff.path)">
            External Merge
          </button>
        </div>

        <div class="diff-scroll-container">
          <div v-if="activeDiff.isTooLarge" class="diff-empty-note">
            File diff is too large to display cleanly.
          </div>
          <div v-else-if="activeDiff.isBinary" class="diff-empty-note">
            Binary file not shown.
          </div>
          <div v-else-if="activeDiff.hunks.length === 0" class="diff-empty-note">
            Empty file or no textual diff available.
          </div>
          <div v-else-if="!showSideBySide" class="diff-table">
            <template v-for="(hunk, hi) in activeDiff.hunks" :key="hi">
              <div class="diff-hunk-header">
                <span class="diff-hunk-title">{{ hunk.header }}</span>
                <div v-if="!showStashedChanges" class="diff-hunk-actions">
                  <button
                    v-if="activeDiffStaged"
                    type="button"
                    class="hunk-action-btn"
                    @click="emit('unstageHunk', hi)"
                  >
                    Unstage Hunk
                  </button>
                  <template v-else>
                    <button type="button" class="hunk-action-btn" @click="emit('stageHunk', hi)">
                      Stage Hunk
                    </button>
                    <button type="button" class="hunk-action-btn hunk-danger" @click="emit('discardHunk', hi)">
                      Discard Hunk
                    </button>
                  </template>
                </div>
              </div>
              <div
                v-for="(line, li) in hunk.lines"
                :key="li"
                class="diff-row"
                :class="`diff-${line.kind}`"
              >
                <span class="diff-ln">{{ line.oldLine ?? '' }}</span>
                <span class="diff-ln">{{ line.newLine ?? '' }}</span>
                <span class="diff-marker">{{ line.kind === 'add' ? '+' : line.kind === 'delete' ? '-' : ' ' }}</span>
                <span class="diff-code">{{ expandTabs(line.content, tabSize) }}</span>
              </div>
            </template>
          </div>
          <div v-else class="diff-table">
            <template v-for="(hunk, hi) in splitHunks" :key="hi">
              <div class="diff-hunk-header">
                <span class="diff-hunk-title">{{ hunk.header }}</span>
                <div v-if="!showStashedChanges" class="diff-hunk-actions">
                  <button
                    v-if="activeDiffStaged"
                    type="button"
                    class="hunk-action-btn"
                    @click="emit('unstageHunk', hi)"
                  >
                    Unstage Hunk
                  </button>
                  <template v-else>
                    <button type="button" class="hunk-action-btn" @click="emit('stageHunk', hi)">
                      Stage Hunk
                    </button>
                    <button type="button" class="hunk-action-btn hunk-danger" @click="emit('discardHunk', hi)">
                      Discard Hunk
                    </button>
                  </template>
                </div>
              </div>
              <div v-for="(row, ri) in hunk.rows" :key="ri" class="diff-split-row">
                <div class="split-half" :class="row.left ? `diff-${row.left.kind}` : 'diff-empty'">
                  <span class="diff-ln">{{ row.left?.oldLine ?? '' }}</span>
                  <span class="diff-code">{{ row.left ? expandTabs(row.left.content, tabSize) : '' }}</span>
                </div>
                <div class="split-half" :class="row.right ? `diff-${row.right.kind}` : 'diff-empty'">
                  <span class="diff-ln">{{ row.right?.newLine ?? '' }}</span>
                  <span class="diff-code">{{ row.right ? expandTabs(row.right.content, tabSize) : '' }}</span>
                </div>
              </div>
            </template>
          </div>
        </div>
      </template>

      <!-- No Local Changes Blankslate -->
      <div v-else class="blankslate">
        <div class="blankslate-card">
          <h2>No local changes</h2>
          <p>There are no uncommitted changes in this repository. Here are some friendly suggestions for what to do next.</p>
          <div class="suggested-actions">
            <button type="button" class="suggested-action-card" @click="emit('openInEditor')">
              <OcticonIcon name="code" :size="20" />
              <div>
                <div class="sa-title">Open the repository in your external editor</div>
                <div class="sa-desc">Launch {{ editorName }} at {{ repository.path }}</div>
              </div>
            </button>
            <button type="button" class="suggested-action-card" @click="emit('openFileManager')">
              <OcticonIcon name="file-directory" :size="20" />
              <div>
                <div class="sa-title">View the files of your repository in File Manager</div>
                <div class="sa-desc">Open the local repository folder</div>
              </div>
            </button>
            <button
              v-if="repository.isGithub"
              type="button"
              class="suggested-action-card"
              @click="emit('viewOnGithub')"
            >
              <OcticonIcon name="link-external" :size="20" />
              <div>
                <div class="sa-title">Open the repository page on GitHub in your browser</div>
                <div class="sa-desc">Browse issues, pull requests, and code online</div>
              </div>
            </button>
            <button
              v-if="repository.isGithub"
              type="button"
              class="suggested-action-card"
              @click="emit('createPullRequest')"
            >
              <OcticonIcon name="git-pull-request" :size="20" />
              <div>
                <div class="sa-title">Create a Pull Request</div>
                <div class="sa-desc">Open a pull request for your current branch on GitHub</div>
              </div>
            </button>
          </div>
        </div>
      </div>
    </template>
  </div>
</template>

<style scoped>
.main-pane {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  background-color: var(--background-color);
}

.diff-header-bar,
.stash-header-bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px 12px;
  padding: 8px 12px;
  border-bottom: 1px solid var(--box-border-color);
  background-color: var(--box-alt-background-color);
  flex-shrink: 0;
}

.stash-actions,
.diff-toolbar-controls {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
}

.diff-toolbar-controls .gh-btn {
  white-space: nowrap;
  flex-shrink: 0;
}

.diff-file-title {
  flex: 1 1 180px;
  min-width: 140px;
  font-family: var(--font-family-monospace);
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.diff-stat-add {
  color: var(--color-new);
  font-weight: 600;
}

.diff-stat-del {
  color: var(--color-deleted);
  font-weight: 600;
}

.diff-scroll-container {
  flex: 1;
  overflow: auto;
  min-height: 0;
}

.diff-table {
  font-family: var(--font-family-monospace);
  font-size: 12px;
  line-height: 1.5;
  min-width: fit-content;
  user-select: text;
}

.diff-hunk-header {
  display: flex;
  align-items: center;
  justify-content: flex-start;
  gap: 12px;
  padding: 4px 12px;
  background-color: var(--diff-hunk-background-color);
  color: var(--diff-hunk-text-color);
  border-top: 1px solid var(--diff-border-color);
  border-bottom: 1px solid var(--diff-border-color);
}

.diff-hunk-title {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.diff-hunk-actions {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
}

.hunk-action-btn {
  border: 1px solid var(--box-border-color);
  background-color: var(--box-background-color);
  color: var(--text-color);
  border-radius: 4px;
  font-family: var(--font-family-sans-serif);
  font-size: 11px;
  font-weight: 600;
  padding: 2px 8px;
  cursor: pointer;
}

.hunk-action-btn:hover {
  border-color: var(--focus-color);
}

.hunk-action-btn.hunk-danger:hover {
  border-color: var(--color-deleted);
  color: var(--color-deleted);
}

.conflict-resolve-bar {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  padding: 8px 14px;
  border-bottom: 1px solid var(--box-border-color);
  background-color: rgba(210, 153, 34, 0.14);
}

.conflict-label {
  font-weight: 600;
  color: var(--color-conflicted);
}

.diff-row {
  display: flex;
  align-items: stretch;
  white-space: pre;
  color: var(--diff-text-color);
}

.diff-split-row {
  display: flex;
  border-bottom: 1px solid transparent;
}

.split-half {
  flex: 1;
  min-width: 0;
  display: flex;
  white-space: pre;
  overflow-x: hidden;
  border-right: 1px solid var(--diff-border-color);
}

.diff-ln {
  width: var(--diff-line-number-column-width);
  flex-shrink: 0;
  text-align: right;
  padding: 1px 8px;
  color: var(--diff-line-number-color);
  background-color: var(--diff-gutter-background-color);
  border-right: 1px solid var(--diff-gutter-color);
  user-select: none;
}

.diff-marker {
  width: 20px;
  text-align: center;
  flex-shrink: 0;
  user-select: none;
}

.diff-code {
  padding: 1px 8px;
  flex: 1;
}

.diff-add {
  background-color: var(--diff-add-background-color);
}

.diff-add .diff-ln {
  background-color: var(--diff-add-gutter-background-color);
}

.diff-delete {
  background-color: var(--diff-delete-background-color);
}

.diff-delete .diff-ln {
  background-color: var(--diff-delete-gutter-background-color);
}

.diff-empty {
  background-color: var(--box-alt-background-color);
}

.commit-detail-pane {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
}

.commit-detail-header {
  padding: 12px 16px;
  border-bottom: 1px solid var(--box-border-color);
  background-color: var(--box-alt-background-color);
}

.commit-detail-title {
  font-size: 16px;
  font-weight: 600;
  margin-bottom: 6px;
}

.commit-detail-meta {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  color: var(--text-secondary-color);
}

.sha-pill {
  font-family: var(--font-family-monospace);
  padding: 2px 7px;
  border-radius: 4px;
  border: 1px solid var(--box-border-color);
  background-color: var(--box-background-color);
  color: var(--text-color);
  cursor: pointer;
}

.sha-pill:hover {
  border-color: var(--focus-color);
}

.commit-detail-body {
  margin: 10px 0 0 0;
  white-space: pre-wrap;
  font-family: var(--font-family-sans-serif);
  color: var(--text-secondary-color);
}

.split-view-body {
  display: flex;
  flex: 1;
  min-height: 0;
}

.sub-file-list {
  width: 240px;
  border-right: 1px solid var(--box-border-color);
  overflow-y: auto;
  flex-shrink: 0;
}

.sub-file-header {
  padding: 7px 10px;
  font-size: 11px;
  font-weight: 600;
  color: var(--text-secondary-color);
  background-color: var(--box-alt-background-color);
  border-bottom: 1px solid var(--box-border-color);
}

.sub-file-btn {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px 10px;
  background: transparent;
  border: none;
  border-bottom: 1px solid var(--box-border-color);
  color: var(--text-color);
  text-align: left;
  cursor: pointer;
}

.sub-file-btn:hover {
  background-color: var(--box-hover-background-color);
}

.sub-file-btn.active {
  background-color: var(--box-selected-active-background-color);
  color: var(--box-selected-active-text-color);
}

.cf-status {
  font-weight: 700;
  font-size: 10px;
  width: 14px;
  text-align: center;
}

.cf-path {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.diff-area {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.diff-empty-note {
  padding: 28px;
  text-align: center;
  color: var(--text-secondary-color);
}

.blankslate {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 32px;
}

.blankslate-card {
  max-width: 560px;
  width: 100%;
}

.blankslate-card h2 {
  font-size: 24px;
  font-weight: 300;
  margin: 0 0 8px 0;
}

.blankslate-card p {
  color: var(--text-secondary-color);
  margin: 0 0 18px 0;
}

.suggested-actions {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.suggested-action-card {
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 12px 14px;
  border-radius: 6px;
  border: 1px solid var(--box-border-color);
  background-color: var(--box-alt-background-color);
  color: var(--text-color);
  text-align: left;
  cursor: pointer;
}

.suggested-action-card:hover {
  border-color: var(--box-border-accent-color);
  background-color: var(--box-hover-background-color);
}

.sa-title {
  font-weight: 600;
  margin-bottom: 2px;
}

.sa-desc {
  font-size: 11px;
  color: var(--text-secondary-color);
}
</style>
