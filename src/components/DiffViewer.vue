<script setup lang="ts">
import { computed, onUnmounted, ref, shallowRef } from 'vue'
import OcticonIcon from './OcticonIcon.vue'
import CodeLine from './CodeLine.vue'
import { expandTabs, formatRelativeTime } from '../utils/format'
import type {
  CommitFileChange,
  CommitInfo,
  ConflictBlock,
  ConflictHunkChoice,
  DiffLine,
  FileConflictsData,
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
  fileConflicts?: FileConflictsData | null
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
  resolveConflictHunk: [filePath: string, conflictIndex: number | null, choice: ConflictHunkChoice]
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

const SPLIT_RATIO_KEY = 'valonsy.splitDiffRatio'
function loadSplitRatio(): number {
  try {
    const raw = window.localStorage.getItem(SPLIT_RATIO_KEY)
    const val = raw ? Number(raw) : NaN
    if (Number.isFinite(val) && val >= 20 && val <= 80) {
      return val
    }
  } catch {
    // ignore storage errors
  }
  return 50
}

const splitLeftPercent = shallowRef<number>(loadSplitRatio())
const resizingSplit = shallowRef(false)
let splitMoveHandler: ((ev: MouseEvent) => void) | null = null
let splitUpHandler: (() => void) | null = null

function stopSplitResize() {
  if (splitMoveHandler) {
    window.removeEventListener('mousemove', splitMoveHandler)
    splitMoveHandler = null
  }
  if (splitUpHandler) {
    window.removeEventListener('mouseup', splitUpHandler)
    splitUpHandler = null
  }
  if (resizingSplit.value) {
    resizingSplit.value = false
    try {
      window.localStorage.setItem(SPLIT_RATIO_KEY, String(Math.round(splitLeftPercent.value * 10) / 10))
    } catch {
      // ignore storage errors
    }
  }
}

function startSplitResize(e: MouseEvent) {
  stopSplitResize()
  const resizerEl = e.currentTarget as HTMLElement | null
  const viewportEl = resizerEl?.parentElement
  const viewportWidth = viewportEl?.clientWidth || 800
  const startX = e.clientX
  const startPct = splitLeftPercent.value

  resizingSplit.value = true
  splitMoveHandler = (ev: MouseEvent) => {
    const deltaPct = ((ev.clientX - startX) / viewportWidth) * 100
    splitLeftPercent.value = Math.min(80, Math.max(20, startPct + deltaPct))
  }
  splitUpHandler = () => {
    stopSplitResize()
  }
  window.addEventListener('mousemove', splitMoveHandler)
  window.addEventListener('mouseup', splitUpHandler)
}

onUnmounted(() => {
  stopSplitResize()
})

const comparedConflicts = ref<Record<number, boolean>>({})

function toggleCompareConflict(idx: number) {
  comparedConflicts.value = {
    ...comparedConflicts.value,
    [idx]: !comparedConflicts.value[idx],
  }
}

type ConflictSegment =
  | { kind: 'context'; key: string; lines: { ln: number; text: string }[] }
  | { kind: 'conflict'; key: string; block: ConflictBlock }

const conflictSegments = computed<ConflictSegment[]>(() => {
  const data = props.fileConflicts
  if (!data || data.isBinary || data.isTooLarge || data.conflicts.length === 0) return []
  const segs: ConflictSegment[] = []
  let cursor = 1 // 1-based line number
  for (const block of data.conflicts) {
    if (cursor < block.startLine) {
      const ctx: { ln: number; text: string }[] = []
      for (let ln = cursor; ln < block.startLine; ln++) {
        ctx.push({ ln, text: data.fileLines[ln - 1] ?? '' })
      }
      if (ctx.length > 0) {
        segs.push({ kind: 'context', key: `ctx-${cursor}`, lines: ctx })
      }
    }
    segs.push({ kind: 'conflict', key: `conf-${block.index}-${block.startLine}`, block })
    cursor = block.endLine + 1
  }
  if (cursor <= data.fileLines.length) {
    const tail: { ln: number; text: string }[] = []
    for (let ln = cursor; ln <= data.fileLines.length; ln++) {
      tail.push({ ln, text: data.fileLines[ln - 1] ?? '' })
    }
    if (tail.length > 0) {
      segs.push({ kind: 'context', key: `ctx-${cursor}`, lines: tail })
    }
  }
  return segs
})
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
                <span class="diff-code">
                  <CodeLine :content="expandTabs(line.content, tabSize)" :file-path="selectedStashFile ?? activeDiff.path" />
                </span>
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
              <span
                class="cf-status"
                :class="`cf-${cf.status}`"
              >{{ cf.status[0].toUpperCase() }}</span>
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

            <div class="diff-scroll-container" :class="{ 'is-split': Boolean(activeDiff && !activeDiff.isBinary && activeDiff.hunks.length > 0 && showSideBySide) }">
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
                    <span class="diff-code">
                      <CodeLine :content="expandTabs(line.content, tabSize)" :file-path="activeDiff.path" />
                    </span>
                  </div>
                </template>
              </div>
              <div v-else class="split-diff-viewport">
                <div
                  class="split-pane-col"
                  :style="{ width: `${splitLeftPercent}%` }"
                >
                  <div class="diff-table split-table">
                    <template v-for="(hunk, hi) in splitHunks" :key="`hl-${hi}`">
                      <div class="diff-hunk-header split-hunk-header">
                        <span class="diff-hunk-title">{{ hunk.header }}</span>
                      </div>
                      <div
                        v-for="(row, ri) in hunk.rows"
                        :key="`hlr-${hi}-${ri}`"
                        class="diff-row split-line-row"
                        :class="row.left ? `diff-${row.left.kind}` : 'diff-empty'"
                      >
                        <span class="diff-ln">{{ row.left?.oldLine ?? '' }}</span>
                        <span class="diff-marker">{{ row.left?.kind === 'delete' ? '-' : ' ' }}</span>
                        <span class="diff-code split-code">
                          <CodeLine v-if="row.left" :content="expandTabs(row.left.content, tabSize)" :file-path="activeDiff.path" />
                        </span>
                      </div>
                    </template>
                  </div>
                </div>
                <div
                  class="split-center-resizer"
                  :class="{ active: resizingSplit }"
                  role="separator"
                  aria-orientation="vertical"
                  title="Drag to resize left/right split"
                  @mousedown.prevent="startSplitResize"
                />
                <div class="split-pane-col split-pane-right">
                  <div class="diff-table split-table">
                    <template v-for="(hunk, hi) in splitHunks" :key="`hr-${hi}`">
                      <div class="diff-hunk-header split-hunk-header">
                        <span class="diff-hunk-title muted-split-tag">New</span>
                      </div>
                      <div
                        v-for="(row, ri) in hunk.rows"
                        :key="`hrr-${hi}-${ri}`"
                        class="diff-row split-line-row"
                        :class="row.right ? `diff-${row.right.kind}` : 'diff-empty'"
                      >
                        <span class="diff-ln">{{ row.right?.newLine ?? '' }}</span>
                        <span class="diff-marker">{{ row.right?.kind === 'add' ? '+' : ' ' }}</span>
                        <span class="diff-code split-code">
                          <CodeLine v-if="row.right" :content="expandTabs(row.right.content, tabSize)" :file-path="activeDiff.path" />
                        </span>
                      </div>
                    </template>
                  </div>
                </div>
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

        <div v-if="activeFileConflicted && !showStashedChanges" class="conflict-resolve-bar" :class="{ 'conflict-all-clear': fileConflicts && fileConflicts.conflicts.length === 0 }">
          <span class="conflict-label">
            <template v-if="fileConflicts && fileConflicts.conflicts.length > 0">
              Merge Conflicts ({{ fileConflicts.conflicts.length }} remaining):
            </template>
            <template v-else-if="fileConflicts && fileConflicts.conflicts.length === 0">
              All conflict markers resolved — ready to stage:
            </template>
            <template v-else>
              Conflict detected:
            </template>
          </span>
          <button
            type="button"
            class="gh-btn"
            @click="fileConflicts?.conflicts.length ? emit('resolveConflictHunk', activeDiff.path, null, 'all-current') : emit('resolveConflict', activeDiff.path, 'ours')"
          >
            Accept All Current
          </button>
          <button
            type="button"
            class="gh-btn"
            @click="fileConflicts?.conflicts.length ? emit('resolveConflictHunk', activeDiff.path, null, 'all-incoming') : emit('resolveConflict', activeDiff.path, 'theirs')"
          >
            Accept All Incoming
          </button>
          <button
            v-if="fileConflicts?.conflicts.length"
            type="button"
            class="gh-btn"
            @click="emit('resolveConflictHunk', activeDiff.path, null, 'all-both')"
          >
            Accept All Both
          </button>
          <button type="button" class="gh-btn gh-btn-primary" @click="emit('resolveConflict', activeDiff.path, 'resolved')">
            Mark Resolved
          </button>
          <button type="button" class="gh-btn" @click="emit('launchExternalMerge', activeDiff.path)">
            External Merge
          </button>
        </div>

        <div
          class="diff-scroll-container"
          :class="{ 'is-split': Boolean(!(activeFileConflicted && !showStashedChanges && conflictSegments.length > 0) && !activeDiff.isTooLarge && !activeDiff.isBinary && activeDiff.hunks.length > 0 && showSideBySide) }"
        >
          <!-- VS Code-style Interactive Merge Conflict Blocks -->
          <div v-if="activeFileConflicted && !showStashedChanges && conflictSegments.length > 0" class="conflict-editor-table">
            <template v-for="seg in conflictSegments" :key="seg.key">
              <template v-if="seg.kind === 'context'">
                <div v-for="cl in seg.lines" :key="`cl-${cl.ln}`" class="diff-row">
                  <span class="diff-ln">{{ cl.ln }}</span>
                  <span class="diff-marker"> </span>
                  <span class="diff-code">
                    <CodeLine :content="expandTabs(cl.text, tabSize)" :file-path="activeDiff.path" />
                  </span>
                </div>
              </template>
              <div v-else class="conflict-block">
                <div class="conflict-codelens">
                  <span class="conflict-codelens-badge">Conflict #{{ seg.block.index + 1 }}</span>
                  <button
                    type="button"
                    class="codelens-btn codelens-current"
                    @click="emit('resolveConflictHunk', activeDiff.path, seg.block.index, 'current')"
                  >
                    Accept Current
                  </button>
                  <button
                    type="button"
                    class="codelens-btn codelens-incoming"
                    @click="emit('resolveConflictHunk', activeDiff.path, seg.block.index, 'incoming')"
                  >
                    Accept Incoming
                  </button>
                  <button
                    type="button"
                    class="codelens-btn"
                    @click="emit('resolveConflictHunk', activeDiff.path, seg.block.index, 'both')"
                  >
                    Accept Both
                  </button>
                  <button
                    type="button"
                    class="codelens-btn"
                    :class="{ active: comparedConflicts[seg.block.index] }"
                    @click="toggleCompareConflict(seg.block.index)"
                  >
                    {{ comparedConflicts[seg.block.index] ? 'Inline View' : 'Compare Changes' }}
                  </button>
                </div>

                <!-- Side-by-Side Compare Changes inside Conflict Block -->
                <div v-if="comparedConflicts[seg.block.index]" class="conflict-compare-grid">
                  <div class="conflict-compare-col">
                    <div class="conflict-marker-header current-header">
                      Current Change ({{ seg.block.currentLabel || 'HEAD' }})
                    </div>
                    <div
                      v-for="(lineText, idx) in seg.block.currentLines"
                      :key="`cmp-c-${idx}`"
                      class="diff-row conflict-current-row"
                    >
                      <span class="diff-ln">{{ seg.block.startLine + 1 + idx }}</span>
                      <span class="diff-code">
                        <CodeLine :content="expandTabs(lineText, tabSize)" :file-path="activeDiff.path" />
                      </span>
                    </div>
                  </div>
                  <div class="conflict-compare-col">
                    <div class="conflict-marker-header incoming-header">
                      Incoming Change ({{ seg.block.incomingLabel || 'incoming' }})
                    </div>
                    <div
                      v-for="(lineText, idx) in seg.block.incomingLines"
                      :key="`cmp-i-${idx}`"
                      class="diff-row conflict-incoming-row"
                    >
                      <span class="diff-ln">{{ seg.block.sepLine + 1 + idx }}</span>
                      <span class="diff-code">
                        <CodeLine :content="expandTabs(lineText, tabSize)" :file-path="activeDiff.path" />
                      </span>
                    </div>
                  </div>
                </div>

                <!-- Inline VS Code Current / Base / Incoming Sections -->
                <template v-else>
                  <div class="conflict-marker-header current-header">
                    &lt;&lt;&lt;&lt;&lt;&lt;&lt; Current Change ({{ seg.block.currentLabel || 'HEAD' }})
                  </div>
                  <div
                    v-for="(lineText, idx) in seg.block.currentLines"
                    :key="`c-${idx}`"
                    class="diff-row conflict-current-row"
                  >
                    <span class="diff-ln">{{ seg.block.startLine + 1 + idx }}</span>
                    <span class="diff-marker">+</span>
                    <span class="diff-code">
                      <CodeLine :content="expandTabs(lineText, tabSize)" :file-path="activeDiff.path" />
                    </span>
                  </div>
                  <template v-if="seg.block.baseLines.length > 0">
                    <div class="conflict-marker-header base-header">
                      ||||||| Common Ancestor
                    </div>
                    <div
                      v-for="(lineText, idx) in seg.block.baseLines"
                      :key="`b-${idx}`"
                      class="diff-row conflict-base-row"
                    >
                      <span class="diff-ln"> </span>
                      <span class="diff-marker"> </span>
                      <span class="diff-code">
                        <CodeLine :content="expandTabs(lineText, tabSize)" :file-path="activeDiff.path" />
                      </span>
                    </div>
                  </template>
                  <div class="conflict-marker-sep">=======</div>
                  <div
                    v-for="(lineText, idx) in seg.block.incomingLines"
                    :key="`i-${idx}`"
                    class="diff-row conflict-incoming-row"
                  >
                    <span class="diff-ln">{{ seg.block.sepLine + 1 + idx }}</span>
                    <span class="diff-marker">+</span>
                    <span class="diff-code">
                      <CodeLine :content="expandTabs(lineText, tabSize)" :file-path="activeDiff.path" />
                    </span>
                  </div>
                  <div class="conflict-marker-header incoming-header">
                    &gt;&gt;&gt;&gt;&gt;&gt;&gt; Incoming Change ({{ seg.block.incomingLabel || 'incoming' }})
                  </div>
                </template>
              </div>
            </template>
          </div>
          <div v-else-if="activeDiff.isTooLarge" class="diff-empty-note">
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
                    <button type="button" class="hunk-action-btn hunk-stage" @click="emit('stageHunk', hi)">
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
                <span class="diff-code">
                  <CodeLine :content="expandTabs(line.content, tabSize)" :file-path="activeDiff.path" />
                </span>
              </div>
            </template>
          </div>
          <div v-else class="split-diff-viewport">
            <div
              class="split-pane-col"
              :style="{ width: `${splitLeftPercent}%` }"
            >
              <div class="diff-table split-table">
                <template v-for="(hunk, hi) in splitHunks" :key="`wl-${hi}`">
                  <div class="diff-hunk-header split-hunk-header">
                    <span class="diff-hunk-title">{{ hunk.header }}</span>
                  </div>
                  <div
                    v-for="(row, ri) in hunk.rows"
                    :key="`wlr-${hi}-${ri}`"
                    class="diff-row split-line-row"
                    :class="row.left ? `diff-${row.left.kind}` : 'diff-empty'"
                  >
                    <span class="diff-ln">{{ row.left?.oldLine ?? '' }}</span>
                    <span class="diff-marker">{{ row.left?.kind === 'delete' ? '-' : ' ' }}</span>
                    <span class="diff-code split-code">
                      <CodeLine v-if="row.left" :content="expandTabs(row.left.content, tabSize)" :file-path="activeDiff.path" />
                    </span>
                  </div>
                </template>
              </div>
            </div>
            <div
              class="split-center-resizer"
              :class="{ active: resizingSplit }"
              role="separator"
              aria-orientation="vertical"
              title="Drag to resize left/right split"
              @mousedown.prevent="startSplitResize"
            />
            <div class="split-pane-col split-pane-right">
              <div class="diff-table split-table">
                <template v-for="(hunk, hi) in splitHunks" :key="`wr-${hi}`">
                  <div class="diff-hunk-header split-hunk-header">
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
                        <button type="button" class="hunk-action-btn hunk-stage" @click="emit('stageHunk', hi)">
                          Stage Hunk
                        </button>
                        <button type="button" class="hunk-action-btn hunk-danger" @click="emit('discardHunk', hi)">
                          Discard Hunk
                        </button>
                      </template>
                    </div>
                    <span v-else class="diff-hunk-title muted-split-tag">New</span>
                  </div>
                  <div
                    v-for="(row, ri) in hunk.rows"
                    :key="`wrr-${hi}-${ri}`"
                    class="diff-row split-line-row"
                    :class="row.right ? `diff-${row.right.kind}` : 'diff-empty'"
                  >
                    <span class="diff-ln">{{ row.right?.newLine ?? '' }}</span>
                    <span class="diff-marker">{{ row.right?.kind === 'add' ? '+' : ' ' }}</span>
                    <span class="diff-code split-code">
                      <CodeLine v-if="row.right" :content="expandTabs(row.right.content, tabSize)" :file-path="activeDiff.path" />
                    </span>
                  </div>
                </template>
              </div>
            </div>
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

.diff-scroll-container.is-split {
  overflow-y: auto;
  overflow-x: hidden;
}

.split-diff-viewport {
  --width-line-number: 55px;
  --hunk-handle-width: 4px;
  min-height: 100%;
  display: flex;
  align-items: stretch;
}

.split-diff-viewport .diff-ln {
  width: var(--width-line-number);
}

.split-pane-col {
  min-width: 120px;
  overflow-x: auto;
  overflow-y: hidden;
  flex-shrink: 0;
}

.split-pane-right {
  flex: 1 1 0%;
}

.split-center-resizer {
  position: relative;
  width: calc(var(--hunk-handle-width) + 2px);
  flex-shrink: 0;
  cursor: col-resize;
  background-color: transparent;
}

.split-center-resizer::after {
  content: '';
  position: absolute;
  top: 0;
  bottom: 0;
  left: 50%;
  width: 1px;
  transform: translateX(-50%);
  background-color: var(--diff-border-color);
  transition: background-color 120ms ease, width 120ms ease;
}

.split-center-resizer:hover::after,
.split-center-resizer.active::after {
  width: 2px;
  background-color: var(--focus-color);
}

.split-table {
  min-width: 100%;
  width: max-content;
}

.split-hunk-header {
  height: 29px;
  min-height: 29px;
  box-sizing: border-box;
  padding: 2px 10px;
  white-space: nowrap;
}

.split-line-row {
  height: 21px;
  min-height: 21px;
  align-items: center;
}

.split-code {
  white-space: pre;
  padding-right: 18px;
}

.muted-split-tag {
  font-size: 11px;
  color: var(--text-secondary-color);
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
  transition: background-color 120ms ease, border-color 120ms ease, color 120ms ease;
}

.hunk-action-btn:hover {
  border-color: var(--focus-color);
}

.hunk-action-btn.hunk-stage {
  background-color: var(--color-new, #22863a);
  border-color: var(--color-new, #22863a);
  color: #ffffff;
}

.hunk-action-btn.hunk-stage:hover {
  background-color: var(--color-new, #1c6f30);
  border-color: var(--color-new, #1c6f30);
  filter: brightness(0.9);
  color: #ffffff;
}

.hunk-action-btn.hunk-danger {
  background-color: var(--color-deleted, #cb2431);
  border-color: var(--color-deleted, #cb2431);
  color: #ffffff;
}

.hunk-action-btn.hunk-danger:hover {
  background-color: var(--color-deleted, #b31d28);
  border-color: var(--color-deleted, #b31d28);
  filter: brightness(0.9);
  color: #ffffff;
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

.conflict-resolve-bar.conflict-all-clear {
  background-color: rgba(40, 167, 69, 0.14);
}

.conflict-resolve-bar.conflict-all-clear .conflict-label {
  color: var(--color-new);
}

.conflict-label {
  font-weight: 600;
  color: var(--color-conflicted);
}

.conflict-editor-table {
  font-family: var(--font-family-monospace);
  font-size: 12px;
  line-height: 1.5;
  min-width: fit-content;
  user-select: text;
}

.conflict-block {
  border-top: 1px solid var(--diff-border-color);
  border-bottom: 1px solid var(--diff-border-color);
  margin: 4px 0;
}

.conflict-codelens {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  padding: 4px 10px;
  background-color: var(--box-alt-background-color);
  border-bottom: 1px solid var(--diff-border-color);
  font-family: var(--font-family-sans-serif);
}

.conflict-codelens-badge {
  font-size: 11px;
  font-weight: 700;
  color: var(--color-conflicted);
  margin-right: 4px;
}

.codelens-btn {
  border: 1px solid var(--box-border-contrast-color);
  background-color: var(--box-background-color);
  color: var(--text-color);
  border-radius: 4px;
  font-size: 11px;
  font-weight: 600;
  padding: 2px 8px;
  cursor: pointer;
}

.codelens-btn:hover,
.codelens-btn.active {
  border-color: var(--focus-color);
  color: var(--focus-color);
}

.codelens-current:hover {
  border-color: var(--color-new);
  color: var(--color-new);
}

.codelens-incoming:hover {
  border-color: var(--color-renamed);
  color: var(--color-renamed);
}

.conflict-marker-header {
  padding: 2px 10px;
  font-size: 11px;
  font-weight: 700;
  user-select: none;
}

.current-header {
  background-color: rgba(40, 167, 69, 0.22);
  color: var(--color-new);
}

.base-header {
  background-color: rgba(128, 128, 128, 0.16);
  color: var(--text-secondary-color);
}

.incoming-header {
  background-color: rgba(3, 102, 214, 0.2);
  color: var(--color-renamed);
}

.conflict-marker-sep {
  padding: 1px 10px;
  font-size: 11px;
  color: var(--text-secondary-color);
  background-color: var(--box-alt-background-color);
  border-top: 1px dashed var(--diff-border-color);
  border-bottom: 1px dashed var(--diff-border-color);
  user-select: none;
}

.conflict-current-row {
  background-color: rgba(40, 167, 69, 0.11);
}

.conflict-base-row {
  background-color: rgba(128, 128, 128, 0.08);
}

.conflict-incoming-row {
  background-color: rgba(3, 102, 214, 0.11);
}

.conflict-compare-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  border-top: 1px solid var(--diff-border-color);
}

.conflict-compare-col {
  min-width: 0;
  overflow-x: auto;
  border-right: 1px solid var(--diff-border-color);
}

.conflict-compare-col:last-child {
  border-right: none;
}

.diff-row {
  display: flex;
  align-items: stretch;
  white-space: pre;
  color: var(--diff-text-color);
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
  width: 16px;
  height: 16px;
  border-radius: 3px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  text-align: center;
}

.cf-added {
  color: var(--color-new);
  background-color: rgba(40, 167, 69, 0.14);
}

.cf-modified {
  color: var(--color-modified);
  background-color: rgba(219, 171, 9, 0.14);
}

.cf-deleted {
  color: var(--color-deleted);
  background-color: rgba(215, 58, 73, 0.14);
}

.cf-renamed,
.cf-copied {
  color: var(--color-renamed);
  background-color: rgba(3, 102, 214, 0.14);
}

.sub-file-btn.active .cf-status {
  color: #ffffff;
  background-color: rgba(255, 255, 255, 0.22);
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
