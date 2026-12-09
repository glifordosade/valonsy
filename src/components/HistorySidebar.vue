<script setup lang="ts">
import { computed, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { formatRelativeTime, getAvatarColor, getInitials } from '../utils/format'
import { computeCommitGraph, GRAPH_PALETTE, type GraphEdge } from '../utils/commitGraph'
import type { BranchInfo, CommitInfo } from '../types/desktop'

const props = defineProps<{
  repositoryPath: string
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
  resetCommit: [sha: string, summary: string]
  interactiveRebase: [sha: string]
  createPatchFromCommit: [sha: string]
  archiveCommit: [sha: string]
  createBranchFromCommit: [sha: string]
  createTagFromCommit: [sha: string]
  checkoutCommit: [sha: string]
  copySha: [sha: string]
}>()

const searchQuery = shallowRef('')
const showGraph = shallowRef(true)
const showAllBranches = shallowRef(true)
const showAdvancedSearch = shallowRef(false)
const advAuthor = shallowRef('')
const advFilePath = shallowRef('')
const advSince = shallowRef('')
const advUntil = shallowRef('')
const searchingRemote = shallowRef(false)
const backendResults = shallowRef<CommitInfo[] | null>(null)
const contextMenuSha = shallowRef<string | null>(null)

const displayedCommits = computed(() => {
  const source = backendResults.value ?? props.commits
  const q = searchQuery.value.trim().toLowerCase()
  if (!q || backendResults.value !== null) return source
  return source.filter(
    c =>
      c.summary.toLowerCase().includes(q) ||
      c.body.toLowerCase().includes(q) ||
      c.authorName.toLowerCase().includes(q) ||
      c.authorEmail.toLowerCase().includes(q) ||
      c.shortSha.toLowerCase().includes(q) ||
      c.sha.toLowerCase().includes(q)
  )
})

const graphRowsMap = computed(() => {
  const rows = computeCommitGraph(displayedCommits.value)
  const map = new Map<string, (typeof rows)[number]>()
  for (const r of rows) {
    map.set(r.sha, r)
  }
  return map
})

const LANE_W = 13
const JUNCTION_H = 44
const NODE_Y = 16

const maxGraphLanes = computed(() => {
  let max = 1
  for (const r of graphRowsMap.value.values()) {
    if (r.laneCount > max) max = r.laneCount
  }
  return max
})

const graphWidth = computed(() =>
  Math.min(220, Math.max(24, maxGraphLanes.value * LANE_W + 8))
)

function laneX(laneIdx: number): number {
  return 9 + laneIdx * LANE_W
}

function edgePath(edge: GraphEdge): string {
  const x1 = laneX(edge.fromLane)
  const x2 = laneX(edge.toLane)
  if (edge.half === 'top') {
    if (x1 === x2) return `M ${x1} 0 L ${x2} ${NODE_Y}`
    return `M ${x1} 0 C ${x1} ${NODE_Y * 0.65}, ${x2} ${NODE_Y * 0.35}, ${x2} ${NODE_Y}`
  }
  if (x1 === x2) return `M ${x1} ${NODE_Y} L ${x2} ${JUNCTION_H}`
  return `M ${x1} ${NODE_Y} C ${x1} ${NODE_Y + (JUNCTION_H - NODE_Y) * 0.6}, ${x2} ${NODE_Y + (JUNCTION_H - NODE_Y) * 0.4}, ${x2} ${JUNCTION_H}`
}

function orderedEdges(edges: readonly GraphEdge[]): GraphEdge[] {
  // Draw vertical pass-through stems behind branch curves so curves sit cleanly on top.
  const straight: GraphEdge[] = []
  const curved: GraphEdge[] = []
  for (const e of edges) {
    if (e.fromLane === e.toLane) {
      straight.push(e)
    } else {
      curved.push(e)
    }
  }
  return [...straight, ...curved]
}

function bottomStems(edges: readonly GraphEdge[]): GraphEdge[] {
  const seen = new Set<number>()
  const out: GraphEdge[] = []
  for (const e of edges) {
    if (e.half === 'bottom' && !seen.has(e.toLane)) {
      seen.add(e.toLane)
      out.push(e)
    }
  }
  return out
}

async function loadAllBranchesHistory() {
  if (!showAllBranches.value || props.compareBranch) {
    backendResults.value = null
    return
  }
  if (advAuthor.value || advFilePath.value || advSince.value || advUntil.value) {
    return
  }
  try {
    const res = await invoke<CommitInfo[]>('get_commit_history', {
      path: props.repositoryPath,
      limit: 200,
      branchRef: '__all__',
    })
    if (res.length > 0) {
      backendResults.value = res
    }
  } catch {
    backendResults.value = null
  }
}

watch(
  () => [props.repositoryPath, props.commits, props.compareBranch] as const,
  () => {
    void loadAllBranchesHistory()
  },
  { immediate: true }
)

async function toggleAllBranches() {
  showAllBranches.value = !showAllBranches.value
  await loadAllBranchesHistory()
}

async function runAdvancedSearch() {
  searchingRemote.value = true
  try {
    const res = await invoke<CommitInfo[]>('search_commit_history', {
      path: props.repositoryPath,
      query: searchQuery.value || null,
      author: advAuthor.value || null,
      filePath: advFilePath.value || null,
      since: advSince.value || null,
      until: advUntil.value || null,
      branchRef: props.compareBranch ? `${props.compareBranch}..HEAD` : null,
      limit: 200,
    })
    backendResults.value = res
  } finally {
    searchingRemote.value = false
  }
}

function clearAdvancedSearch() {
  searchQuery.value = ''
  advAuthor.value = ''
  advFilePath.value = ''
  advSince.value = ''
  advUntil.value = ''
  backendResults.value = null
}

function toggleActions(sha: string) {
  contextMenuSha.value = contextMenuSha.value === sha ? null : sha
}
</script>

<template>
  <div class="history-sidebar">
    <div class="history-controls">
      <div class="history-search-row">
        <input
          v-model="searchQuery"
          type="text"
          class="gh-input"
          placeholder="Search message, author, SHA…"
          @keydown.enter="showAdvancedSearch && runAdvancedSearch()"
        />
        <button
          type="button"
          class="gh-btn mini-tool-btn"
          :class="{ 'gh-btn-primary': showGraph }"
          title="Toggle visual branch graph"
          @click="showGraph = !showGraph"
        >
          Graph
        </button>
        <button
          type="button"
          class="gh-btn mini-tool-btn"
          :class="{ 'gh-btn-primary': showAllBranches && backendResults !== null }"
          title="Show all branches merged &amp; forked in graph"
          @click="toggleAllBranches"
        >
          All
        </button>
        <button
          type="button"
          class="gh-btn mini-tool-btn"
          :class="{ 'gh-btn-primary': showAdvancedSearch || backendResults !== null }"
          title="Advanced history search"
          @click="showAdvancedSearch = !showAdvancedSearch"
        >
          Filter
        </button>
      </div>

      <div v-if="showAdvancedSearch" class="adv-search-box">
        <input v-model="advAuthor" type="text" class="gh-input" placeholder="Author name or email" />
        <input v-model="advFilePath" type="text" class="gh-input" placeholder="File path (e.g. src/App.vue)" />
        <div class="adv-date-row">
          <input v-model="advSince" type="text" class="gh-input" placeholder="Since (e.g. 2025-01-01)" />
          <input v-model="advUntil" type="text" class="gh-input" placeholder="Until (optional)" />
        </div>
        <div class="adv-btn-row">
          <button type="button" class="gh-btn gh-btn-primary" :disabled="searchingRemote" @click="runAdvancedSearch">
            {{ searchingRemote ? 'Searching…' : 'Search History' }}
          </button>
          <button type="button" class="gh-btn" @click="clearAdvancedSearch">Reset</button>
        </div>
      </div>

      <select
        :value="compareBranch ?? ''"
        class="gh-select compare-select"
        title="Compare to branch"
        @change="backendResults = null; emit('update:compareBranch', ($event.target as HTMLSelectElement).value || null)"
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
      <div v-if="displayedCommits.length === 0" class="empty-history">
        No commits found
      </div>
      <div
        v-for="c in displayedCommits"
        :key="c.sha"
        class="commit-item"
        :class="{ active: selectedCommitSha === c.sha }"
        @click="emit('selectCommit', c.sha)"
        @contextmenu.prevent="toggleActions(c.sha)"
      >
        <div class="commit-row-layout">
          <div
            v-if="showGraph && graphRowsMap.get(c.sha)"
            class="commit-graph-cell"
            :style="{ width: `${graphWidth}px` }"
          >
            <!-- Lower vertical continuation stems stretching to full row height -->
            <svg
              class="graph-tail-svg"
              :viewBox="`0 0 ${graphWidth} 10`"
              preserveAspectRatio="none"
            >
              <line
                v-for="stem in bottomStems(graphRowsMap.get(c.sha)!.edges)"
                :key="`s-${stem.toLane}`"
                :x1="laneX(stem.toLane)"
                y1="0"
                :x2="laneX(stem.toLane)"
                y2="10"
                :stroke="GRAPH_PALETTE[stem.colorIndex]"
                stroke-width="2"
                stroke-linecap="butt"
                vector-effect="non-scaling-stroke"
              />
            </svg>
            <!-- Fixed-ratio top + junction curves & node dot (never distorts into ovals) -->
            <svg
              class="graph-junction-svg"
              :width="graphWidth"
              :height="JUNCTION_H"
              :viewBox="`0 0 ${graphWidth} ${JUNCTION_H}`"
            >
              <path
                v-for="(edge, ei) in orderedEdges(graphRowsMap.get(c.sha)!.edges)"
                :key="ei"
                :d="edgePath(edge)"
                fill="none"
                :stroke="GRAPH_PALETTE[edge.colorIndex]"
                stroke-width="2"
                :stroke-linecap="edge.fromLane === edge.toLane ? 'butt' : 'round'"
                stroke-linejoin="round"
              />
              <template v-if="graphRowsMap.get(c.sha)!.isMerge">
                <circle
                  :cx="laneX(graphRowsMap.get(c.sha)!.lane)"
                  :cy="NODE_Y"
                  r="4.8"
                  fill="var(--graph-node-bg, var(--box-background-color))"
                  :stroke="GRAPH_PALETTE[graphRowsMap.get(c.sha)!.colorIndex]"
                  stroke-width="1.7"
                />
                <circle
                  :cx="laneX(graphRowsMap.get(c.sha)!.lane)"
                  :cy="NODE_Y"
                  r="2.2"
                  :fill="GRAPH_PALETTE[graphRowsMap.get(c.sha)!.colorIndex]"
                />
              </template>
              <circle
                v-else-if="graphRowsMap.get(c.sha)!.isHead"
                :cx="laneX(graphRowsMap.get(c.sha)!.lane)"
                :cy="NODE_Y"
                r="4.6"
                fill="var(--graph-node-bg, var(--box-background-color))"
                :stroke="GRAPH_PALETTE[graphRowsMap.get(c.sha)!.colorIndex]"
                stroke-width="2"
              />
              <circle
                v-else
                :cx="laneX(graphRowsMap.get(c.sha)!.lane)"
                :cy="NODE_Y"
                r="3.8"
                :fill="GRAPH_PALETTE[graphRowsMap.get(c.sha)!.colorIndex]"
                stroke="var(--graph-node-bg, var(--box-background-color))"
                stroke-width="1.5"
              />
            </svg>
          </div>

          <div class="commit-row-content">
            <div class="commit-summary-row">
              <div class="commit-summary">{{ c.summary }}</div>
              <button
                type="button"
                class="commit-more-btn"
                title="Commit actions"
                @click.stop="toggleActions(c.sha)"
              >
                ⋯
              </button>
            </div>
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
          </div>
        </div>
        <div v-if="contextMenuSha === c.sha" class="commit-context-actions" @click.stop>
          <button type="button" class="gh-btn" @click="emit('resetCommit', c.sha, c.summary); contextMenuSha = null">Reset…</button>
          <button type="button" class="gh-btn" @click="emit('interactiveRebase', c.sha); contextMenuSha = null">Rebase i…</button>
          <button type="button" class="gh-btn" @click="emit('revertCommit', c.sha); contextMenuSha = null">Revert</button>
          <button type="button" class="gh-btn" @click="emit('cherryPickCommit', c.sha); contextMenuSha = null">Cherry-pick</button>
          <button type="button" class="gh-btn" @click="emit('createPatchFromCommit', c.sha); contextMenuSha = null">Patch…</button>
          <button type="button" class="gh-btn" @click="emit('archiveCommit', c.sha); contextMenuSha = null">Archive…</button>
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

.history-search-row {
  display: flex;
  align-items: center;
  gap: 4px;
}

.history-search-row .gh-input {
  flex: 1;
  min-width: 0;
}

.mini-tool-btn {
  padding: 4px 7px !important;
  font-size: 11px !important;
  flex-shrink: 0;
}

.adv-search-box {
  display: flex;
  flex-direction: column;
  gap: 5px;
  padding-top: 4px;
}

.adv-date-row,
.adv-btn-row {
  display: flex;
  gap: 5px;
}

.adv-date-row .gh-input {
  flex: 1;
  min-width: 0;
}

.commit-row-layout {
  display: flex;
  align-items: stretch;
  gap: 6px;
  min-height: 44px;
}

.commit-graph-cell {
  position: relative;
  flex-shrink: 0;
  align-self: stretch;
  pointer-events: none;
}

.graph-junction-svg {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 44px;
  display: block;
  overflow: visible;
}

.graph-tail-svg {
  position: absolute;
  top: 43px;
  bottom: 0;
  left: 0;
  width: 100%;
  height: calc(100% - 43px);
  display: block;
}

.commit-row-content {
  flex: 1;
  min-width: 0;
  padding: 7px 0;
  border-bottom: 1px solid var(--box-border-color);
}

.commit-summary-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 4px;
}

.commit-more-btn {
  background: transparent;
  border: none;
  color: var(--text-secondary-color);
  cursor: pointer;
  padding: 0 4px;
  border-radius: 4px;
  opacity: 0.65;
  flex-shrink: 0;
}

.commit-item.active .commit-more-btn {
  color: inherit;
}

.commit-more-btn:hover {
  opacity: 1;
  background-color: rgba(128, 128, 128, 0.2);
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
  padding: 0 10px 0 8px;
  margin-top: 0;
  margin-bottom: 0;
  cursor: pointer;
  overflow: visible;
  --graph-node-bg: var(--box-background-color);
}

.commit-item:hover {
  background-color: var(--box-hover-background-color);
  --graph-node-bg: var(--box-hover-background-color);
}

.commit-item.active {
  background-color: var(--box-selected-active-background-color);
  color: var(--box-selected-active-text-color);
  --graph-node-bg: var(--box-selected-active-background-color);
}

.commit-item.active .commit-row-content {
  border-bottom-color: transparent;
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
  margin-top: 0;
  padding: 6px 0;
  border-bottom: 1px solid var(--box-border-color);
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
