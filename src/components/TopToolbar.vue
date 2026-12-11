<script setup lang="ts">
import { computed, shallowRef, watch, onMounted, onUnmounted } from 'vue'
import OcticonIcon from './OcticonIcon.vue'
import { formatRelativeTime } from '../utils/format'
import type {
  BranchInfo,
  DivergentPullStrategy,
  GitHubPullRequest,
  RepoStatus,
  RepositoryEntry,
} from '../types/desktop'

const props = defineProps<{
  repositories: readonly RepositoryEntry[]
  selectedRepository: RepositoryEntry | null
  openRepositoryIds?: readonly string[]
  bookmarkFolders?: readonly string[]
  status: RepoStatus | null
  branches: readonly BranchInfo[]
  pullRequests: readonly GitHubPullRequest[]
  syncingAction: string | null
  sidebarWidth: number
  openFoldout: 'repo' | 'branch' | 'divergent' | null
}>()

const emit = defineEmits<{
  'update:openFoldout': [val: 'repo' | 'branch' | 'divergent' | null]
  selectRepo: [repoId: string]
  closeTab: [repoId: string]
  openBookmarks: []
  openClone: []
  openCreateRepo: []
  openAddLocal: []
  removeRepo: [repoId: string]
  checkoutBranch: [branchName: string]
  refreshBranches: []
  openCreateBranch: []
  openDeleteBranch: [branchName: string]
  openMerge: []
  openSquashMerge: []
  openRebase: []
  syncAction: [
    action: 'fetch' | 'pull' | 'push' | 'publish',
    strategy?: DivergentPullStrategy | 'force-push'
  ]
  openExternalUrl: [url: string]
}>()

const repoFilter = shallowRef('')
const branchFilter = shallowRef('')
const branchTab = shallowRef<'branches' | 'prs'>('branches')

const filteredRepos = computed(() => {
  const q = repoFilter.value.trim().toLowerCase()
  if (!q) return props.repositories
  return props.repositories.filter(r =>
    (r.alias || r.name).toLowerCase().includes(q) ||
    (r.bookmarkFolder || '').toLowerCase().includes(q)
  )
})

const groupedRepos = computed(() => {
  const ungrouped: RepositoryEntry[] = []
  const folderMap = new Map<string, RepositoryEntry[]>()
  for (const folder of props.bookmarkFolders ?? []) {
    folderMap.set(folder, [])
  }
  for (const r of filteredRepos.value) {
    const f = r.bookmarkFolder?.trim()
    if (f) {
      if (!folderMap.has(f)) folderMap.set(f, [])
      folderMap.get(f)!.push(r)
    } else {
      ungrouped.push(r)
    }
  }
  const sections: Array<{ folder: string | null; label: string; repos: RepositoryEntry[] }> = []
  if (ungrouped.length > 0) {
    sections.push({ folder: null, label: 'Repositories', repos: ungrouped })
  }
  for (const [folder, repos] of folderMap.entries()) {
    if (repos.length > 0 || !repoFilter.value.trim()) {
      sections.push({ folder, label: folder, repos })
    }
  }
  return sections
})

const openTabRepos = computed(() => {
  const ids = props.openRepositoryIds ?? []
  const byId = new Map(props.repositories.map(r => [r.id, r]))
  const tabs: RepositoryEntry[] = []
  for (const id of ids) {
    const r = byId.get(id)
    if (r) tabs.push(r)
  }
  if (tabs.length === 0 && props.selectedRepository) {
    tabs.push(props.selectedRepository)
  }
  return tabs
})

const filteredLocalBranches = computed(() => {
  const q = branchFilter.value.trim().toLowerCase()
  return props.branches.filter(b => !b.isRemote && (!q || b.name.toLowerCase().includes(q)))
})

const filteredRemoteBranches = computed(() => {
  const q = branchFilter.value.trim().toLowerCase()
  return props.branches.filter(b => b.isRemote && (!q || b.name.toLowerCase().includes(q)))
})

const filteredPullRequests = computed(() => {
  const q = branchFilter.value.trim().toLowerCase()
  if (!q) return props.pullRequests
  return props.pullRequests.filter(
    pr => pr.title.toLowerCase().includes(q) || String(pr.number).includes(q)
  )
})

const syncButtonState = computed(() => {
  if (!props.selectedRepository || !props.status) {
    return { action: 'fetch' as const, title: 'Fetch origin', subtitle: 'Never fetched' }
  }
  if (props.syncingAction) {
    return {
      action: 'fetch' as const,
      title: props.syncingAction,
      subtitle: 'In progress…',
    }
  }
  if (!props.status.remoteUrl) {
    return {
      action: 'publish' as const,
      title: 'Publish repository',
      subtitle: 'Publish this repository to GitHub',
    }
  }
  if (!props.status.upstream) {
    return {
      action: 'push' as const,
      title: 'Publish branch',
      subtitle: 'Push branch to origin',
    }
  }
  if (props.status.behind > 0 && props.status.ahead > 0) {
    return {
      action: 'divergent' as const,
      title: 'Branch diverged',
      subtitle: `${props.status.behind} behind, ${props.status.ahead} ahead`,
    }
  }
  if (props.status.behind > 0) {
    return {
      action: 'pull' as const,
      title: 'Pull origin',
      subtitle: props.selectedRepository.lastFetchedAt
        ? `Last fetched ${formatRelativeTime(props.selectedRepository.lastFetchedAt)}`
        : 'Pull changes from origin',
    }
  }
  if (props.status.ahead > 0) {
    return {
      action: 'push' as const,
      title: 'Push origin',
      subtitle: props.selectedRepository.lastFetchedAt
        ? `Last fetched ${formatRelativeTime(props.selectedRepository.lastFetchedAt)}`
        : 'Push commits to origin',
    }
  }
  return {
    action: 'fetch' as const,
    title: 'Fetch origin',
    subtitle: props.selectedRepository.lastFetchedAt
      ? `Last fetched ${formatRelativeTime(props.selectedRepository.lastFetchedAt)}`
      : 'Never fetched',
  }
})

function toggleFoldout(which: 'repo' | 'branch' | 'divergent') {
  const opening = props.openFoldout !== which
  emit('update:openFoldout', opening ? which : null)
}

function handleSyncClick() {
  if (syncButtonState.value.action === 'divergent') {
    toggleFoldout('divergent')
    return
  }
  emit('update:openFoldout', null)
  emit('syncAction', syncButtonState.value.action)
}

watch(
  () => props.openFoldout,
  which => {
    if (which === 'branch') {
      branchTab.value = 'branches'
      branchFilter.value = ''
      emit('refreshBranches')
    } else if (which === 'repo') {
      repoFilter.value = ''
    }
  }
)

function onDocClick(e: MouseEvent) {
  const target = e.target as HTMLElement | null
  if (!target?.closest('.toolbar-shell')) {
    emit('update:openFoldout', null)
  }
}

onMounted(() => document.addEventListener('mousedown', onDocClick))
onUnmounted(() => document.removeEventListener('mousedown', onDocClick))
</script>

<template>
  <div class="toolbar-shell">
    <!-- Multi-Tab Open Repositories Strip -->
    <div v-if="repositories.length > 0" class="repo-tabs-strip" role="tablist" aria-label="Open repositories">
      <div
        v-for="tab in openTabRepos"
        :key="tab.id"
        class="repo-tab-item"
        :class="{ active: selectedRepository?.id === tab.id }"
        role="tab"
        :aria-selected="selectedRepository?.id === tab.id"
        @click="emit('selectRepo', tab.id)"
      >
        <OcticonIcon :name="tab.vcs === 'hg' ? 'flame' : tab.isGithub ? 'repo' : 'file-directory'" :size="12" />
        <span class="repo-tab-name">{{ tab.alias || tab.name }}</span>
        <span v-if="tab.vcs === 'hg'" class="vcs-pill">Hg</span>
        <button
          v-if="openTabRepos.length > 1"
          type="button"
          class="repo-tab-close"
          title="Close tab"
          @click.stop="emit('closeTab', tab.id)"
        >
          ×
        </button>
      </div>
      <button
        type="button"
        class="repo-tab-add"
        title="Open repository switcher / folders"
        @click="toggleFoldout('repo')"
      >
        +
      </button>
    </div>

    <header id="desktop-app-toolbar" class="toolbar">
      <!-- Current Repository Dropdown -->
      <div class="toolbar-slot repo-slot" :style="{ width: sidebarWidth + 'px' }">
        <button
          type="button"
          class="toolbar-btn"
          :class="{ open: openFoldout === 'repo' }"
          @click="toggleFoldout('repo')"
        >
          <OcticonIcon :name="selectedRepository?.vcs === 'hg' ? 'flame' : selectedRepository?.isGithub ? 'repo' : 'file-directory'" :size="16" />
          <div class="btn-labels">
            <div class="btn-title">
              Current repository
              <span v-if="selectedRepository?.vcs === 'hg'" class="vcs-pill">Hg</span>
            </div>
            <div class="btn-desc">
              {{ selectedRepository ? selectedRepository.alias || selectedRepository.name : 'No repository' }}
            </div>
          </div>
          <OcticonIcon name="chevron-down" :size="14" />
        </button>

        <div v-if="openFoldout === 'repo'" class="foldout repo-foldout">
          <div class="foldout-header">
            <div class="foldout-search">
              <OcticonIcon name="search" :size="14" />
              <input v-model="repoFilter" type="text" placeholder="Filter repositories" autofocus />
            </div>
            <div class="add-dropdown-row">
              <button type="button" class="gh-btn" @click="emit('openClone'); emit('update:openFoldout', null)">
                Clone…
              </button>
              <button type="button" class="gh-btn" @click="emit('openCreateRepo'); emit('update:openFoldout', null)">
                New…
              </button>
              <button type="button" class="gh-btn" @click="emit('openAddLocal'); emit('update:openFoldout', null)">
                Add…
              </button>
              <button type="button" class="gh-btn" @click="emit('openBookmarks'); emit('update:openFoldout', null)">
                Folders…
              </button>
            </div>
          </div>
          <div class="foldout-list">
            <div v-if="filteredRepos.length === 0" class="foldout-empty">No repositories</div>
            <template v-for="section in groupedRepos" :key="section.label">
              <div v-if="groupedRepos.length > 1 || section.folder" class="foldout-section-title">
                {{ section.folder ? `📁 ${section.label}` : section.label }}
              </div>
              <div v-if="section.repos.length === 0" class="foldout-empty-sub">Empty folder</div>
              <div
                v-for="r in section.repos"
                :key="r.id"
                class="foldout-item-row"
                :class="{ active: selectedRepository?.id === r.id }"
              >
                <button
                  type="button"
                  class="foldout-item-main"
                  @click="emit('selectRepo', r.id); emit('update:openFoldout', null)"
                >
                  <OcticonIcon :name="r.vcs === 'hg' ? 'flame' : r.isGithub ? 'repo' : 'file-directory'" :size="14" />
                  <span class="foldout-item-name">{{ r.alias || r.name }}</span>
                  <span v-if="r.vcs === 'hg'" class="vcs-pill">Hg</span>
                </button>
                <button
                  type="button"
                  class="foldout-remove-btn"
                  title="Remove repository"
                  @click.stop="emit('removeRepo', r.id)"
                >
                  <OcticonIcon name="x" :size="12" />
                </button>
              </div>
            </template>
          </div>
        </div>
      </div>

    <!-- Current Branch Dropdown -->
    <div v-if="selectedRepository" class="toolbar-slot branch-slot">
      <button
        type="button"
        class="toolbar-btn"
        :class="{ open: openFoldout === 'branch' }"
        @click="toggleFoldout('branch')"
      >
        <OcticonIcon name="git-branch" :size="16" />
        <div class="btn-labels">
          <div class="btn-title">Current branch</div>
          <div class="btn-desc">{{ status?.branch || 'main' }}</div>
        </div>
        <OcticonIcon name="chevron-down" :size="14" />
      </button>

      <div v-if="openFoldout === 'branch'" class="foldout branch-foldout">
        <div class="foldout-tabs">
          <button
            type="button"
            class="foldout-tab"
            :class="{ active: branchTab === 'branches' }"
            @click="branchTab = 'branches'"
          >
            Branches
          </button>
          <button
            type="button"
            class="foldout-tab"
            :class="{ active: branchTab === 'prs' }"
            @click="branchTab = 'prs'"
          >
            Pull Requests
            <span v-if="pullRequests.length > 0" class="tab-count">{{ pullRequests.length }}</span>
          </button>
        </div>

        <div class="foldout-header">
          <div class="foldout-search-row">
            <div class="foldout-search">
              <OcticonIcon name="search" :size="14" />
              <input v-model="branchFilter" type="text" placeholder="Filter" />
            </div>
            <button
              v-if="branchTab === 'branches'"
              type="button"
              class="gh-btn gh-btn-primary"
              @click="emit('openCreateBranch'); emit('update:openFoldout', null)"
            >
              New branch
            </button>
          </div>
        </div>

        <div v-if="branchTab === 'branches'" class="foldout-list">
          <div
            v-if="filteredLocalBranches.length === 0 && filteredRemoteBranches.length === 0"
            class="foldout-empty"
          >
            No matching branches found.
          </div>
          <div v-if="filteredLocalBranches.length > 0" class="foldout-section-title">
            Local Branches ({{ filteredLocalBranches.length }})
          </div>
          <div
            v-for="b in filteredLocalBranches"
            :key="`local-${b.name}`"
            class="foldout-item-row"
            :class="{ active: b.isCurrent }"
          >
            <button
              type="button"
              class="foldout-item-main"
              @click="emit('checkoutBranch', b.name); emit('update:openFoldout', null)"
            >
              <OcticonIcon :name="b.isCurrent ? 'check' : 'git-branch'" :size="14" />
              <span class="foldout-item-name">{{ b.name }}</span>
            </button>
            <button
              v-if="!b.isCurrent"
              type="button"
              class="foldout-remove-btn"
              :title="`Delete branch ${b.name}`"
              @click.stop="emit('openDeleteBranch', b.name); emit('update:openFoldout', null)"
            >
              <OcticonIcon name="trash" :size="12" />
            </button>
          </div>

          <div v-if="filteredRemoteBranches.length > 0" class="foldout-section-title">
            Remote Branches ({{ filteredRemoteBranches.length }})
          </div>
          <button
            v-for="b in filteredRemoteBranches"
            :key="`remote-${b.name}`"
            type="button"
            class="foldout-item-main branch-item"
            @click="emit('checkoutBranch', b.name); emit('update:openFoldout', null)"
          >
            <OcticonIcon name="git-branch" :size="14" />
            <span class="foldout-item-name">{{ b.name }}</span>
          </button>

          <div class="foldout-footer-actions">
            <button type="button" class="gh-btn" @click="emit('openMerge'); emit('update:openFoldout', null)">
              Merge into {{ status?.branch }}…
            </button>
            <button type="button" class="gh-btn" @click="emit('openSquashMerge'); emit('update:openFoldout', null)">
              Squash &amp; merge…
            </button>
            <button type="button" class="gh-btn" @click="emit('openRebase'); emit('update:openFoldout', null)">
              Rebase…
            </button>
            <button
              v-if="filteredLocalBranches.some(b => !b.isCurrent)"
              type="button"
              class="gh-btn"
              @click="emit('openDeleteBranch', filteredLocalBranches.find(b => !b.isCurrent)!.name); emit('update:openFoldout', null)"
            >
              Delete branch…
            </button>
          </div>
        </div>

        <div v-else class="foldout-list">
          <div v-if="filteredPullRequests.length === 0" class="foldout-empty">
            No open pull requests found.
          </div>
          <div v-for="pr in filteredPullRequests" :key="pr.number" class="pr-row">
            <div class="pr-main">
              <OcticonIcon name="git-pull-request" :size="14" />
              <div class="pr-info">
                <div class="pr-title">#{{ pr.number }} {{ pr.title }}</div>
                <div class="pr-meta">{{ pr.headRef }} → {{ pr.baseRef }} · by {{ pr.userLogin }}</div>
              </div>
            </div>
            <button type="button" class="gh-btn" @click="emit('openExternalUrl', pr.htmlUrl)">
              View
            </button>
          </div>
        </div>
      </div>
    </div>

    <!-- Fetch / Pull / Push / Publish / Diverged Button -->
    <div v-if="selectedRepository" class="toolbar-slot sync-slot">
      <button
        type="button"
        class="toolbar-btn sync-btn"
        :class="{ open: openFoldout === 'divergent', diverged: syncButtonState.action === 'divergent' }"
        :disabled="Boolean(syncingAction)"
        @click="handleSyncClick"
      >
        <OcticonIcon
          :name="syncButtonState.action === 'pull' ? 'arrow-down' : syncButtonState.action === 'push' ? 'arrow-up' : syncButtonState.action === 'divergent' ? 'git-branch' : 'sync'"
          :size="16"
          :spin="Boolean(syncingAction)"
        />
        <div class="btn-labels">
          <div class="btn-title">{{ syncButtonState.title }}</div>
          <div class="btn-desc">{{ syncButtonState.subtitle }}</div>
        </div>
        <div v-if="status && (status.ahead > 0 || status.behind > 0)" class="ahead-behind">
          <span v-if="status.behind > 0">{{ status.behind }}↓</span>
          <span v-if="status.ahead > 0">{{ status.ahead }}↑</span>
        </div>
      </button>

      <div v-if="openFoldout === 'divergent'" class="foldout divergent-foldout">
        <div class="divergent-summary">
          <strong>Local &amp; remote branches have diverged</strong>
          <p>
            {{ status?.behind ?? 0 }} incoming commit(s) on origin and
            {{ status?.ahead ?? 0 }} local commit(s). Choose how to reconcile:
          </p>
        </div>
        <div class="divergent-actions">
          <button
            type="button"
            class="divergent-choice"
            @click="emit('syncAction', 'pull', 'merge'); emit('update:openFoldout', null)"
          >
            <span class="choice-title">Pull (Merge)</span>
            <span class="choice-desc">Merge incoming commits into current branch (git pull --no-rebase)</span>
          </button>
          <button
            type="button"
            class="divergent-choice"
            @click="emit('syncAction', 'pull', 'rebase'); emit('update:openFoldout', null)"
          >
            <span class="choice-title">Pull (Rebase)</span>
            <span class="choice-desc">Replay your local commits on top of origin (git pull --rebase)</span>
          </button>
          <button
            type="button"
            class="divergent-choice"
            @click="emit('syncAction', 'pull', 'ff-only'); emit('update:openFoldout', null)"
          >
            <span class="choice-title">Pull (Fast-forward only)</span>
            <span class="choice-desc">Only update if history can fast-forward cleanly</span>
          </button>
          <button
            type="button"
            class="divergent-choice danger"
            @click="emit('syncAction', 'push', 'force-push'); emit('update:openFoldout', null)"
          >
            <span class="choice-title">Force Push (with lease)</span>
            <span class="choice-desc">Overwrite remote branch with your local commits (--force-with-lease)</span>
          </button>
          <button
            type="button"
            class="divergent-choice"
            @click="emit('syncAction', 'fetch'); emit('update:openFoldout', null)"
          >
            <span class="choice-title">Fetch origin</span>
            <span class="choice-desc">Refresh remote refs without modifying working branch</span>
          </button>
        </div>
      </div>
    </div>

    <div class="toolbar-spacer" />
    </header>
  </div>
</template>

<style scoped>
.toolbar-shell {
  display: flex;
  flex-direction: column;
  flex-shrink: 0;
  position: relative;
  z-index: 30;
}

.repo-tabs-strip {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 4px var(--section-gap, 12px);
  background-color: var(--box-alt-background-color);
  border-bottom: 1px solid var(--box-border-color);
  overflow-x: auto;
  min-height: 30px;
}

.repo-tab-item {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 3px 8px;
  border-radius: 5px;
  border: 1px solid transparent;
  color: var(--text-secondary-color);
  font-size: 11px;
  font-weight: 500;
  cursor: pointer;
  max-width: 190px;
  flex-shrink: 0;
}

.repo-tab-item:hover {
  background-color: var(--box-hover-background-color);
  color: var(--text-color);
}

.repo-tab-item.active {
  background-color: var(--background-color);
  border-color: var(--box-border-color);
  color: var(--text-color);
  font-weight: 600;
}

.repo-tab-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.repo-tab-close,
.repo-tab-add {
  border: none;
  background: transparent;
  color: var(--text-secondary-color);
  cursor: pointer;
  font-size: 13px;
  line-height: 1;
  padding: 0 3px;
  border-radius: 3px;
}

.repo-tab-close:hover,
.repo-tab-add:hover {
  background-color: var(--box-hover-background-color);
  color: var(--text-color);
}

.vcs-pill {
  font-size: 9px;
  font-weight: 700;
  padding: 1px 4px;
  border-radius: 3px;
  background-color: var(--box-selected-background-color);
  color: var(--text-color);
  border: 1px solid var(--box-border-color);
}

.foldout-empty-sub {
  padding: 6px 10px;
  font-size: 11px;
  color: var(--text-secondary-color);
}

.toolbar {
  height: var(--toolbar-height);
  background-color: var(--toolbar-background-color);
  border-bottom: 1px solid var(--toolbar-border-color);
  color: var(--toolbar-text-color);
  display: flex;
  align-items: stretch;
  flex-shrink: 0;
  position: relative;
  z-index: 30;
}

.toolbar-slot {
  position: relative;
  display: flex;
  align-items: stretch;
  border-right: 1px solid rgba(0, 0, 0, 0.35);
}

.branch-slot {
  min-width: 220px;
  max-width: 280px;
}

.sync-slot {
  min-width: 220px;
}

.toolbar-spacer {
  flex: 1;
}

.toolbar-btn {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 0 12px;
  background: transparent;
  border: none;
  color: var(--toolbar-text-color);
  text-align: left;
  cursor: pointer;
}

.toolbar-btn:hover:not(:disabled) {
  background-color: var(--toolbar-button-hover-background-color);
}

.toolbar-btn.open {
  background-color: var(--toolbar-button-active-background-color);
  color: var(--toolbar-button-active-color);
}

.btn-labels {
  flex: 1;
  min-width: 0;
}

.btn-title {
  font-size: 11px;
  color: var(--toolbar-text-secondary-color);
  line-height: 1.25;
}

.toolbar-btn.open .btn-title {
  color: var(--text-secondary-color);
}

.btn-desc {
  font-size: 12px;
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ahead-behind {
  display: flex;
  gap: 5px;
  background-color: var(--toolbar-badge-background-color);
  color: #ffffff;
  border-radius: 10px;
  padding: 2px 7px;
  font-size: 10px;
  font-weight: 600;
}

.foldout {
  position: absolute;
  top: 100%;
  left: 0;
  width: 340px;
  max-height: 460px;
  background-color: var(--box-background-color);
  color: var(--text-color);
  border: 1px solid var(--box-border-color);
  border-top: none;
  border-radius: 0 0 6px 6px;
  box-shadow: var(--base-box-shadow);
  display: flex;
  flex-direction: column;
  z-index: 45;
}

.foldout-tabs {
  display: flex;
  flex-shrink: 0;
  border-bottom: 1px solid var(--box-border-color);
}

.foldout-tab {
  flex: 1;
  padding: 8px;
  background: transparent;
  border: none;
  border-bottom: 2px solid transparent;
  color: var(--text-secondary-color);
  cursor: pointer;
  font-weight: 600;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
}

.foldout-tab.active {
  color: var(--text-color);
  border-bottom-color: var(--tab-bar-active-color);
}

.tab-count {
  font-size: 10px;
  padding: 1px 6px;
  border-radius: 10px;
  background-color: var(--tab-bar-count-background-color);
}

.foldout-header {
  padding: 10px;
  border-bottom: 1px solid var(--box-border-color);
  display: flex;
  flex-direction: column;
  flex-shrink: 0;
  gap: 8px;
}

.foldout-search-row {
  display: flex;
  gap: 8px;
}

.foldout-search {
  flex: 1;
  display: flex;
  align-items: center;
  gap: 6px;
  border: 1px solid var(--input-border-color);
  border-radius: 6px;
  padding: 0 8px;
  background-color: var(--input-background-color);
  color: var(--text-secondary-color);
}

.foldout-search input {
  width: 100%;
  border: none;
  outline: none;
  background: transparent;
  color: var(--text-color);
  padding: 5px 0;
}

.add-dropdown-row {
  display: flex;
  gap: 6px;
}

.add-dropdown-row .gh-btn {
  flex: 1;
}

.foldout-list {
  flex: 1;
  min-height: 80px;
  overflow-y: auto;
  max-height: 320px;
}

.foldout-section-title {
  padding: 6px 10px;
  font-size: 11px;
  font-weight: 600;
  color: var(--text-secondary-color);
  background-color: var(--box-alt-background-color);
  border-bottom: 1px solid var(--box-border-color);
}

.foldout-item-row {
  display: flex;
  align-items: center;
  border-bottom: 1px solid var(--box-border-color);
}

.foldout-item-row.active {
  background-color: var(--box-selected-background-color);
  font-weight: 600;
}

.foldout-item-main {
  flex: 1;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 10px;
  background: transparent;
  border: none;
  color: var(--text-color);
  text-align: left;
  cursor: pointer;
  min-width: 0;
}

.branch-item {
  width: 100%;
  border-bottom: 1px solid var(--box-border-color);
}

.branch-item.active {
  background-color: var(--box-selected-background-color);
  font-weight: 600;
}

.foldout-item-main:hover {
  background-color: var(--box-hover-background-color);
}

.foldout-item-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.foldout-remove-btn {
  padding: 6px 8px;
  background: transparent;
  border: none;
  cursor: pointer;
  color: var(--text-secondary-color);
}

.foldout-remove-btn:hover {
  color: var(--error-color);
}

.foldout-empty {
  padding: 18px;
  text-align: center;
  color: var(--text-secondary-color);
}

.foldout-footer-actions {
  padding: 8px 10px;
  border-top: 1px solid var(--box-border-color);
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.pr-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 8px 10px;
  border-bottom: 1px solid var(--box-border-color);
}

.pr-main {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  min-width: 0;
}

.pr-info {
  min-width: 0;
}

.pr-title {
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.pr-meta {
  font-size: 11px;
  color: var(--text-secondary-color);
}

.toolbar-btn.diverged .ahead-behind {
  background-color: var(--color-deleted, #cf222e);
}

.divergent-foldout {
  width: 310px;
}

.divergent-summary {
  padding: 10px 12px;
  border-bottom: 1px solid var(--box-border-color);
  font-size: 12px;
}

.divergent-summary p {
  margin: 4px 0 0;
  color: var(--text-secondary-color);
  line-height: 1.35;
}

.divergent-actions {
  display: flex;
  flex-direction: column;
  padding: 4px;
  gap: 2px;
}

.divergent-choice {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 2px;
  width: 100%;
  padding: 8px 10px;
  border: none;
  border-radius: 4px;
  background: transparent;
  color: var(--text-color);
  text-align: left;
  cursor: pointer;
}

.divergent-choice:hover {
  background-color: var(--box-hover-background-color);
}

.divergent-choice.danger .choice-title {
  color: var(--error-color, #cf222e);
}

.choice-title {
  font-size: 12px;
  font-weight: 600;
}

.choice-desc {
  font-size: 11px;
  color: var(--text-secondary-color);
  line-height: 1.3;
}
</style>
