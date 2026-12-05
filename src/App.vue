<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, shallowRef, useTemplateRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { useAppState } from './composables/useAppState'
import { useRepository } from './composables/useRepository'
import { parseGitHubOwnerRepo } from './utils/format'
import MenuBar from './components/MenuBar.vue'
import WelcomeView from './components/WelcomeView.vue'
import TopToolbar from './components/TopToolbar.vue'
import NoRepositoriesView from './components/NoRepositoriesView.vue'
import ChangesSidebar from './components/ChangesSidebar.vue'
import HistorySidebar from './components/HistorySidebar.vue'
import DiffViewer from './components/DiffViewer.vue'
import PreferencesModal from './components/PreferencesModal.vue'
import ModalsContainer from './components/ModalsContainer.vue'
import SourcetreeToolsModal from './components/SourcetreeToolsModal.vue'
import type { ActiveModal, ChangedFile, RepositoryEntry } from './types/desktop'

const app = useAppState()
const repoState = useRepository()

const modal = ref<ActiveModal>({ type: 'none' })
const openFoldout = shallowRef<'repo' | 'branch' | null>(null)
const showChangesFilter = shallowRef(true)
const pendingDiscard = ref<{ files: ChangedFile[]; all: boolean } | null>(null)
const resizing = shallowRef(false)
const sidebarWidth = shallowRef(250)

const changesRef = useTemplateRef<InstanceType<typeof ChangesSidebar>>('changesRef')

const activeAccount = computed(() => app.findAccountForRepo(app.selectedRepository.value))

const activeFileConflicted = computed(() => {
  const path = repoState.activeChangedFile.value
  if (!path) return false
  const f = repoState.status.value?.changes.find(c => c.path === path)
  return f?.status === 'conflicted'
})

watch(
  () => app.preferences.value.sidebarWidth,
  w => {
    sidebarWidth.value = Math.max(220, w || 250)
  },
  { immediate: true }
)

watch(
  () => app.selectedRepository.value,
  r => {
    repoState.refreshAll(r, activeAccount.value, app.preferences.value.hideWhitespaceInDiff)
  }
)

watch(
  () => repoState.activeTab.value,
  tab => {
    const repo = app.selectedRepository.value
    if (!repo) return
    const hideWs = app.preferences.value.hideWhitespaceInDiff
    if (tab === 'history') {
      const sha = repoState.selectedCommitSha.value
      if (sha) {
        void repoState.selectCommit(repo.path, sha, hideWs)
      }
    } else {
      const activePath = repoState.activeChangedFile.value
      const file = repoState.status.value?.changes.find(c => c.path === activePath)
      if (file) {
        void repoState.selectChangedFile(repo.path, file, hideWs)
      }
    }
  }
)

function getSelectedEditorCmd(): string {
  if (app.preferences.value.useCustomEditor && app.preferences.value.customEditorPath) {
    return app.preferences.value.customEditorPath
  }
  const found = app.availableEditors.value.find(
    e => e.name === app.preferences.value.externalEditor
  )
  return found?.command ?? app.availableEditors.value[0]?.command ?? 'xdg-open'
}

function getSelectedShellCmd(): string {
  if (app.preferences.value.useCustomShell && app.preferences.value.customShellPath) {
    return app.preferences.value.customShellPath
  }
  const found = app.availableShells.value.find(
    s => s.name === app.preferences.value.shell
  )
  return found?.command ?? app.availableShells.value[0]?.command ?? 'xterm'
}

async function refreshCurrent() {
  await repoState.refreshAll(
    app.selectedRepository.value,
    activeAccount.value,
    app.preferences.value.hideWhitespaceInDiff
  )
}

async function handleSyncAction(
  action: 'fetch' | 'pull' | 'push' | 'publish',
  overrideCreds?: { username: string; password: string }
) {
  const repo = app.selectedRepository.value
  if (!repo) return
  if (action === 'publish') {
    modal.value = { type: 'publish-repo' }
    return
  }
  const token = overrideCreds ? null : (activeAccount.value?.token ?? null)
  const username = overrideCreds?.username ?? null
  const password = overrideCreds?.password ?? null
  repoState.syncingAction.value =
    action === 'fetch' ? 'Fetching origin' : action === 'pull' ? 'Pulling origin' : 'Pushing origin'
  try {
    if (repo.vcs === 'hg') {
      if (action === 'fetch' || action === 'pull') {
        await invoke('hg_pull', { path: repo.path })
        app.showToast('Pulled Mercurial changes')
      } else {
        await invoke('hg_push', { path: repo.path })
        app.showToast('Pushed Mercurial changes')
      }
      await refreshCurrent()
      return
    }
    if (action === 'fetch') {
      await invoke('fetch_origin', { path: repo.path, token, username, password })
      await app.updateRepositoryMeta(repo.id, { lastFetchedAt: Math.floor(Date.now() / 1000) })
      app.showToast('Fetched origin')
    } else if (action === 'pull') {
      await invoke('pull_origin', { path: repo.path, token, username, password })
      await app.updateRepositoryMeta(repo.id, { lastFetchedAt: Math.floor(Date.now() / 1000) })
      app.showToast('Pulled from origin')
    } else {
      const branch = repoState.status.value?.branch ?? 'main'
      const setUpstream = !repoState.status.value?.upstream
      await invoke('push_origin', {
        path: repo.path,
        branch,
        force: false,
        setUpstream,
        token,
        username,
        password,
      })
      app.showToast('Pushed to origin')
    }
    if (overrideCreds) {
      modal.value = { type: 'none' }
    }
    await refreshCurrent()
  } catch (e) {
    const msg = String(e)
    if (!overrideCreds && /authentication|401|403|could not read username|terminal prompts/i.test(msg)) {
      modal.value = {
        type: 'generic-auth',
        remoteUrl: repo.remoteUrl || repo.name,
        retryAction: async (u: string, p: string) => {
          await handleSyncAction(action, { username: u, password: p })
        },
      }
    } else {
      app.showToast(`Sync failed: ${msg}`)
    }
  } finally {
    repoState.syncingAction.value = null
  }
}

async function handleCommit(payload: {
  summary: string
  description: string
  coAuthors: string[]
  amend: boolean
  noVerify: boolean
  signoff: boolean
}) {
  const repo = app.selectedRepository.value
  if (!repo) return
  try {
    if (repo.vcs === 'hg') {
      const msg = payload.description.trim()
        ? `${payload.summary.trim()}\n\n${payload.description.trim()}`
        : payload.summary.trim()
      await invoke('hg_commit', {
        path: repo.path,
        message: msg,
        files: repoState.checkedFilePaths.value,
      })
      app.showToast(`Committed Hg changes to ${repoState.status.value?.branch ?? 'default'}`)
      await refreshCurrent()
      return
    }
    const selectedFiles =
      app.preferences.value.changesViewMode === 'split'
        ? []
        : repoState.checkedFilePaths.value
    await invoke('commit_changes', {
      path: repo.path,
      selectedFiles,
      summary: payload.summary,
      description: payload.description,
      coAuthors: payload.coAuthors,
      amend: payload.amend,
      allowEmpty: false,
      noVerify: payload.noVerify,
      signoff: payload.signoff,
    })
    repoState.undoableCommit.value = {
      summary: payload.summary,
      description: payload.description,
      sha: 'HEAD',
    }
    app.showToast(`Committed to ${repoState.status.value?.branch ?? 'branch'}`)
    await refreshCurrent()
  } catch (e) {
    app.showToast(String(e))
  }
}

async function executeUndoCommit() {
  const repo = app.selectedRepository.value
  if (!repo) return
  try {
    const [sum, desc] = await invoke<[string, string]>('undo_last_commit', { path: repo.path })
    if (changesRef.value) {
      changesRef.value.summary = sum
      changesRef.value.description = desc
    }
    repoState.undoableCommit.value = null
    app.showToast('Undid last commit')
    await refreshCurrent()
  } catch (e) {
    app.showToast(String(e))
  }
}

function handleUndoCommit() {
  if (app.preferences.value.confirmUndoCommit) {
    modal.value = {
      type: 'confirm-action',
      title: 'Undo commit',
      message: 'Undo the most recent commit and place its changes back into Changes?',
      confirmLabel: 'Undo commit',
      onConfirm: executeUndoCommit,
    }
  } else {
    executeUndoCommit()
  }
}

function requestRemoveRepository(repoId: string) {
  const target = app.repositories.value.find(r => r.id === repoId)
  if (!target) return
  if (app.preferences.value.confirmRepositoryRemoval) {
    modal.value = {
      type: 'confirm-action',
      title: 'Remove repository',
      message: `Remove "${target.alias || target.name}" from Valonsy? The files on disk will not be deleted.`,
      confirmLabel: 'Remove',
      danger: true,
      onConfirm: () => app.removeRepository(repoId),
    }
  } else {
    app.removeRepository(repoId)
  }
}

function requestDiscardStash(stashName: string) {
  const repo = app.selectedRepository.value
  if (!repo) return
  const run = async () => {
    await invoke('drop_stash', { path: repo.path, stashRef: stashName })
    repoState.showStashedChanges.value = false
    app.showToast('Discarded stash')
    await refreshCurrent()
  }
  if (app.preferences.value.confirmDiscardStash) {
    modal.value = {
      type: 'confirm-action',
      title: 'Discard stashed changes',
      message: 'Are you sure you want to permanently discard these stashed changes?',
      confirmLabel: 'Discard stash',
      danger: true,
      onConfirm: run,
    }
  } else {
    run()
  }
}

function requestCheckoutCommit(sha: string) {
  const repo = app.selectedRepository.value
  if (!repo) return
  const run = async () => {
    await invoke('checkout_commit', { path: repo.path, sha })
    app.showToast(`Checked out ${sha.slice(0, 7)}`)
    await refreshCurrent()
  }
  if (app.preferences.value.confirmCheckoutCommit) {
    modal.value = {
      type: 'confirm-action',
      title: 'Checkout commit',
      message: `Check out commit ${sha.slice(0, 7)}? This will put the repository in a detached HEAD state.`,
      confirmLabel: 'Checkout',
      onConfirm: run,
    }
  } else {
    run()
  }
}

async function handleUpdateFromDefault() {
  const repo = app.selectedRepository.value
  if (!repo) return
  const defaultBranch = app.preferences.value.defaultBranch || 'main'
  const remoteRef = `origin/${defaultBranch}`
  const targetBranch = repoState.branches.value.some(b => b.name === remoteRef)
    ? remoteRef
    : defaultBranch
  try {
    if (repo.remoteUrl) {
      await invoke('fetch_origin', {
        path: repo.path,
        token: activeAccount.value?.token ?? null,
        username: null,
        password: null,
      })
    }
    await invoke('merge_branch', { path: repo.path, branch: targetBranch })
    app.showToast(`Updated from ${targetBranch}`)
    await refreshCurrent()
  } catch (e) {
    app.showToast(`Update failed: ${String(e)}`)
  }
}

async function requestDiscard(files: ChangedFile[], all: boolean) {
  const repo = app.selectedRepository.value
  if (!repo) return
  if (app.preferences.value.confirmDiscardChanges) {
    pendingDiscard.value = { files, all }
    modal.value = { type: 'confirm-discard', files, all }
  } else {
    await executeDiscard(files, all)
  }
}

async function executeDiscard(files: ChangedFile[], all: boolean) {
  const repo = app.selectedRepository.value
  if (!repo) return
  try {
    if (all) {
      await invoke('discard_all_changes', { path: repo.path })
    } else {
      await invoke('discard_changes', { path: repo.path, files })
    }
    app.showToast('Discarded changes')
    await refreshCurrent()
  } catch (e) {
    app.showToast(String(e))
  }
}

async function handleCheckoutBranch(branchName: string) {
  const repo = app.selectedRepository.value
  if (!repo) return
  const hasChanges = (repoState.status.value?.changes.length ?? 0) > 0
  const stash = hasChanges && app.preferences.value.uncommittedChangesStrategy === 'stash'
  try {
    await invoke('checkout_branch', { path: repo.path, name: branchName, stashChanges: stash })
    app.showToast(`Switched to ${branchName}`)
    await refreshCurrent()
  } catch (e) {
    app.showToast(String(e))
  }
}

async function handleCreateTutorial() {
  try {
    const repo = await invoke<RepositoryEntry>('create_tutorial_repository')
    await app.addRepository(repo)
    app.showToast('Created tutorial repository')
  } catch (e) {
    app.showToast(String(e))
  }
}

function openRepoOnGithub() {
  const repo = app.selectedRepository.value
  if (!repo) return
  const info = parseGitHubOwnerRepo(repo.remoteUrl)
  if (info) {
    invoke('open_external_url', { url: `${info.hostUrl}/${info.owner}/${info.repo}` }).catch(() => {})
  }
}

function openCreatePrOnGithub() {
  const repo = app.selectedRepository.value
  const branch = repoState.status.value?.branch
  if (!repo || !branch) return
  const info = parseGitHubOwnerRepo(repo.remoteUrl)
  if (info) {
    invoke('open_external_url', {
      url: `${info.hostUrl}/${info.owner}/${info.repo}/compare/${encodeURIComponent(branch)}?expand=1`,
    }).catch(() => {})
  }
}

function handleMenuAction(id: string) {
  const repo = app.selectedRepository.value
  switch (id) {
    case 'new-repository':
      modal.value = { type: 'create-repo' }
      break
    case 'add-local-repository':
      modal.value = { type: 'add-local' }
      break
    case 'clone-repository':
      modal.value = { type: 'clone' }
      break
    case 'options':
      modal.value = { type: 'preferences', tab: 'accounts' }
      break
    case 'exit':
      getCurrentWindow().close().catch(() => window.close())
      break
    case 'undo':
      document.execCommand('undo')
      break
    case 'redo':
      document.execCommand('redo')
      break
    case 'copy':
      document.execCommand('copy')
      break
    case 'paste':
      document.execCommand('paste')
      break
    case 'select-all':
      document.execCommand('selectAll')
      break
    case 'find': {
      const searchEl = document.querySelector<HTMLInputElement>(
        '.changes-filter-box input, .history-controls input, .foldout-search input'
      )
      searchEl?.focus()
      break
    }
    case 'show-changes':
      repoState.activeTab.value = 'changes'
      break
    case 'show-history':
      repoState.activeTab.value = 'history'
      break
    case 'show-repo-list':
      openFoldout.value = openFoldout.value === 'repo' ? null : 'repo'
      break
    case 'show-branches':
      openFoldout.value = openFoldout.value === 'branch' ? null : 'branch'
      break
    case 'go-to-summary':
      repoState.activeTab.value = 'changes'
      changesRef.value?.focusSummary()
      break
    case 'toggle-stashed':
      if (repoState.stashes.value.length > 0) {
        repoState.showStashedChanges.value = !repoState.showStashedChanges.value
      }
      break
    case 'toggle-changes-filter':
      showChangesFilter.value = !showChangesFilter.value
      break
    case 'zoom-reset':
      app.adjustZoom('reset')
      break
    case 'zoom-in':
      app.adjustZoom(0.1)
      break
    case 'zoom-out':
      app.adjustZoom(-0.1)
      break
    case 'interface-size':
      modal.value = { type: 'preferences', tab: 'appearance' }
      break
    case 'push':
      handleSyncAction('push')
      break
    case 'pull':
      handleSyncAction('pull')
      break
    case 'fetch':
      handleSyncAction('fetch')
      break
    case 'remove-repository':
      if (repo) requestRemoveRepository(repo.id)
      break
    case 'view-on-github':
      openRepoOnGithub()
      break
    case 'open-in-shell':
      if (repo) invoke('open_in_terminal', { shellCmd: getSelectedShellCmd(), path: repo.path })
      break
    case 'open-file-manager':
      if (repo) invoke('open_in_file_manager', { path: repo.path })
      break
    case 'open-external-editor':
      if (repo) invoke('open_in_editor', { editorCmd: getSelectedEditorCmd(), path: repo.path })
      break
    case 'repo-settings':
      modal.value = { type: 'repo-settings' }
      break
    case 'git-lfs':
      modal.value = { type: 'git-lfs' }
      break
    case 'submodules':
      modal.value = { type: 'submodules' }
      break
    case 'subtree':
      modal.value = { type: 'subtree' }
      break
    case 'patch':
      modal.value = { type: 'patch' }
      break
    case 'archive':
      modal.value = { type: 'archive', refName: repoState.status.value?.branch || 'HEAD' }
      break
    case 'open-bookmarks':
      modal.value = { type: 'bookmarks' }
      break
    case 'remotes':
      modal.value = { type: 'remotes' }
      break
    case 'ssh-keys':
      modal.value = { type: 'ssh-keys' }
      break
    case 'process-manager':
      modal.value = { type: 'process-manager' }
      break
    case 'custom-actions':
      modal.value = { type: 'custom-actions' }
      break
    case 'mercurial':
      modal.value = { type: 'mercurial' }
      break
    case 'network-settings':
      modal.value = { type: 'preferences', tab: 'network' }
      break
    case 'open-accounts':
      modal.value = { type: 'preferences', tab: 'accounts' }
      break
    case 'git-flow':
      modal.value = { type: 'git-flow' }
      break
    case 'interactive-rebase':
      modal.value = { type: 'interactive-rebase' }
      break
    case 'reset-commit': {
      const targetSha = repoState.selectedCommitSha.value || repoState.commits.value[0]?.sha
      if (targetSha) {
        const sum = repoState.commits.value.find(c => c.sha === targetSha)?.summary
        modal.value = { type: 'reset-commit', sha: targetSha, summary: sum }
      }
      break
    }
    case 'new-branch':
      modal.value = { type: 'create-branch' }
      break
    case 'rename-branch':
      if (repoState.status.value?.branch) {
        modal.value = { type: 'rename-branch', branchName: repoState.status.value.branch }
      }
      break
    case 'delete-branch':
      if (repoState.status.value?.branch) {
        modal.value = { type: 'delete-branch', branchName: repoState.status.value.branch }
      }
      break
    case 'discard-all':
      if (repoState.status.value?.changes.length) {
        requestDiscard([...repoState.status.value.changes], true)
      }
      break
    case 'stash-all':
      if (repo) {
        invoke('stash_all_changes', { path: repo.path, message: null }).then(() => {
          app.showToast('Stashed all changes')
          refreshCurrent()
        })
      }
      break
    case 'merge-branch':
      modal.value = { type: 'branch-operation', mode: 'merge' }
      break
    case 'squash-merge-branch':
      modal.value = { type: 'branch-operation', mode: 'squash' }
      break
    case 'rebase-branch':
      modal.value = { type: 'branch-operation', mode: 'rebase' }
      break
    case 'update-from-default':
      handleUpdateFromDefault()
      break
    case 'compare-branch':
      repoState.activeTab.value = 'history'
      break
    case 'create-pr':
      openCreatePrOnGithub()
      break
    case 'about':
      modal.value = { type: 'about' }
      break
    case 'shortcuts':
      modal.value = { type: 'shortcuts' }
      break
  }
}

function onKeyDown(e: KeyboardEvent) {
  if (e.key === 'Escape') {
    if (modal.value.type !== 'none') {
      modal.value = { type: 'none' }
      return
    }
    if (openFoldout.value) {
      openFoldout.value = null
      return
    }
  }
  if (!e.ctrlKey && !e.metaKey) return
  const key = e.key.toLowerCase()
  if (key === ',' && !e.shiftKey) { e.preventDefault(); handleMenuAction('options') }
  else if (key === 'q' && !e.shiftKey) { e.preventDefault(); handleMenuAction('exit') }
  else if (key === 'n' && !e.shiftKey) { e.preventDefault(); handleMenuAction('new-repository') }
  else if (key === 'n' && e.shiftKey) { e.preventDefault(); handleMenuAction('new-branch') }
  else if (key === 'o' && !e.shiftKey) { e.preventDefault(); handleMenuAction('add-local-repository') }
  else if (key === 'o' && e.shiftKey) { e.preventDefault(); handleMenuAction('clone-repository') }
  else if (key === '1') { e.preventDefault(); handleMenuAction('show-changes') }
  else if (key === '2') { e.preventDefault(); handleMenuAction('show-history') }
  else if (key === 't' && !e.shiftKey) { e.preventDefault(); handleMenuAction('show-repo-list') }
  else if (key === 't' && e.shiftKey) { e.preventDefault(); handleMenuAction('fetch') }
  else if (key === 'b' && !e.shiftKey) { e.preventDefault(); handleMenuAction('show-branches') }
  else if (key === 'b' && e.shiftKey) { e.preventDefault(); handleMenuAction('compare-branch') }
  else if (key === 'g' && !e.shiftKey) { e.preventDefault(); handleMenuAction('go-to-summary') }
  else if (key === 'g' && e.shiftKey) { e.preventDefault(); handleMenuAction('view-on-github') }
  else if (key === 'h' && !e.shiftKey) { e.preventDefault(); handleMenuAction('toggle-stashed') }
  else if (key === 'h' && e.shiftKey) { e.preventDefault(); handleMenuAction('squash-merge-branch') }
  else if (key === 'l' && !e.shiftKey) { e.preventDefault(); handleMenuAction('toggle-changes-filter') }
  else if (key === 'p' && !e.shiftKey) { e.preventDefault(); handleMenuAction('push') }
  else if (key === 'p' && e.shiftKey) { e.preventDefault(); handleMenuAction('pull') }
  else if (key === 'r' && !e.shiftKey) { e.preventDefault(); handleMenuAction('create-pr') }
  else if (key === 'r' && e.shiftKey) { e.preventDefault(); handleMenuAction('rename-branch') }
  else if (key === 'd' && e.shiftKey) { e.preventDefault(); handleMenuAction('delete-branch') }
  else if (key === 's' && e.shiftKey) { e.preventDefault(); handleMenuAction('stash-all') }
  else if (key === 'u' && e.shiftKey) { e.preventDefault(); handleMenuAction('update-from-default') }
  else if (key === 'm' && e.shiftKey) { e.preventDefault(); handleMenuAction('merge-branch') }
  else if (key === 'e' && e.shiftKey) { e.preventDefault(); handleMenuAction('rebase-branch') }
  else if (key === 'f' && e.shiftKey) { e.preventDefault(); handleMenuAction('open-file-manager') }
  else if (key === 'a' && e.shiftKey) { e.preventDefault(); handleMenuAction('open-external-editor') }
  else if (key === '`' || e.code === 'Backquote') { e.preventDefault(); handleMenuAction('open-in-shell') }
  else if (e.key === 'Backspace' && !e.shiftKey) { e.preventDefault(); handleMenuAction('remove-repository') }
  else if (e.key === 'Backspace' && e.shiftKey) { e.preventDefault(); handleMenuAction('discard-all') }
  else if (key === '=' || key === '+') { e.preventDefault(); handleMenuAction('zoom-in') }
  else if (key === '-') { e.preventDefault(); handleMenuAction('zoom-out') }
  else if (key === '0') { e.preventDefault(); handleMenuAction('zoom-reset') }
}

function startResize() {
  resizing.value = true
}

function onMouseMove(e: MouseEvent) {
  if (!resizing.value) return
  sidebarWidth.value = Math.min(500, Math.max(220, e.clientX))
}

function onMouseUp() {
  if (resizing.value) {
    resizing.value = false
    app.updatePreferences({ sidebarWidth: sidebarWidth.value })
  }
}

function copySha(sha: string) {
  window.navigator.clipboard?.writeText(sha)
  app.showToast(`Copied ${sha.slice(0, 7)}`)
}

async function handleStageFiles(paths: string[]) {
  const repo = app.selectedRepository.value
  if (!repo || paths.length === 0) return
  try {
    await invoke('stage_files', { path: repo.path, files: paths })
    await refreshCurrent()
  } catch (e) {
    app.showToast(String(e))
  }
}

async function handleUnstageFiles(paths: string[]) {
  const repo = app.selectedRepository.value
  if (!repo || paths.length === 0) return
  try {
    await invoke('unstage_files', { path: repo.path, files: paths })
    await refreshCurrent()
  } catch (e) {
    app.showToast(String(e))
  }
}

function buildHunkPayload(hunkIndex: number) {
  const diff = repoState.currentDiff.value
  if (!diff || !diff.hunks[hunkIndex]) return null
  const h = diff.hunks[hunkIndex]
  return {
    filePath: diff.path,
    hunkHeader: h.header,
    hunkLines: h.lines.map(l => (l.kind === 'add' ? '+' : l.kind === 'delete' ? '-' : ' ') + l.content),
  }
}

async function handleStageHunk(hunkIndex: number) {
  const repo = app.selectedRepository.value
  const p = buildHunkPayload(hunkIndex)
  if (!repo || !p) return
  try {
    await invoke('stage_hunk', { path: repo.path, ...p })
    await refreshCurrent()
  } catch (e) {
    app.showToast(String(e))
  }
}

async function handleUnstageHunk(hunkIndex: number) {
  const repo = app.selectedRepository.value
  const p = buildHunkPayload(hunkIndex)
  if (!repo || !p) return
  try {
    await invoke('unstage_hunk', { path: repo.path, ...p })
    await refreshCurrent()
  } catch (e) {
    app.showToast(String(e))
  }
}

async function handleDiscardHunk(hunkIndex: number) {
  const repo = app.selectedRepository.value
  const p = buildHunkPayload(hunkIndex)
  if (!repo || !p) return
  try {
    await invoke('discard_hunk', { path: repo.path, ...p })
    await refreshCurrent()
  } catch (e) {
    app.showToast(String(e))
  }
}

async function handleResolveConflict(filePath: string, strategy: 'ours' | 'theirs' | 'resolved') {
  const repo = app.selectedRepository.value
  if (!repo) return
  try {
    await invoke('resolve_conflict', {
      path: repo.path,
      filePath,
      strategy: strategy === 'resolved' ? 'mark-resolved' : strategy,
    })
    app.showToast(`Resolved conflict (${strategy})`)
    await refreshCurrent()
  } catch (e) {
    app.showToast(String(e))
  }
}

async function handleExternalDiff(filePath: string) {
  const repo = app.selectedRepository.value
  if (!repo) return
  try {
    await invoke('launch_external_diff', {
      path: repo.path,
      filePath,
      toolCmd: app.preferences.value.externalDiffTool?.trim() || null,
    })
  } catch (e) {
    app.showToast(String(e))
  }
}

async function handleExternalMerge(filePath: string) {
  const repo = app.selectedRepository.value
  if (!repo) return
  try {
    await invoke('launch_external_merge', {
      path: repo.path,
      filePath,
      toolCmd: app.preferences.value.externalMergeTool?.trim() || null,
    })
  } catch (e) {
    app.showToast(String(e))
  }
}

function startScreenshotLoopIfEnabled() {
  if (!(window as unknown as { __GH_DESKTOP_SCREENSHOT_MODE__?: boolean }).__GH_DESKTOP_SCREENSHOT_MODE__) {
    return
  }
  let frames = 0
  const tick = () => {
    frames += 1
    if (frames >= 120) {
      invoke('complete_screenshot_capture').catch(() => {})
      return
    }
    window.requestAnimationFrame(tick)
  }
  window.requestAnimationFrame(tick)
}

let autoReloadTimer: number | null = null
let autoReloadDisposed = false

function clearAutoReloadTimer() {
  if (autoReloadTimer !== null) {
    window.clearTimeout(autoReloadTimer)
    autoReloadTimer = null
  }
}

async function runAutoReloadOnce(): Promise<number> {
  if (
    autoReloadDisposed ||
    document.hidden ||
    !app.loaded.value ||
    !app.welcomeCompleted.value ||
    !app.selectedRepository.value
  ) {
    return 2500
  }
  return repoState.checkForUpdates(
    app.selectedRepository.value,
    activeAccount.value,
    app.preferences.value.hideWhitespaceInDiff
  )
}

function scheduleAutoReload(delayMs = 2500) {
  if (autoReloadDisposed) return
  clearAutoReloadTimer()
  autoReloadTimer = window.setTimeout(async () => {
    const nextDelay = await runAutoReloadOnce()
    scheduleAutoReload(nextDelay)
  }, delayMs)
}

function onWindowFocusOrVisible() {
  if (document.hidden) return
  void runAutoReloadOnce().then(nextDelay => {
    scheduleAutoReload(nextDelay)
  })
}

onMounted(async () => {
  await app.initialize()
  window.addEventListener('keydown', onKeyDown)
  window.addEventListener('mousemove', onMouseMove)
  window.addEventListener('mouseup', onMouseUp)
  const isShotMode = Boolean(
    (window as unknown as { __GH_DESKTOP_SCREENSHOT_MODE__?: boolean }).__GH_DESKTOP_SCREENSHOT_MODE__
  )
  if (!isShotMode) {
    window.addEventListener('focus', onWindowFocusOrVisible)
    document.addEventListener('visibilitychange', onWindowFocusOrVisible)
    scheduleAutoReload(2500)
  }
  startScreenshotLoopIfEnabled()
})

onUnmounted(() => {
  autoReloadDisposed = true
  clearAutoReloadTimer()
  window.removeEventListener('keydown', onKeyDown)
  window.removeEventListener('mousemove', onMouseMove)
  window.removeEventListener('mouseup', onMouseUp)
  window.removeEventListener('focus', onWindowFocusOrVisible)
  document.removeEventListener('visibilitychange', onWindowFocusOrVisible)
})
</script>

<template>
  <div id="desktop-app-container">
    <MenuBar
      :has-repo="Boolean(app.selectedRepository.value)"
      :has-changes="(repoState.status.value?.changes.length ?? 0) > 0"
      :is-github-repo="Boolean(app.selectedRepository.value?.isGithub)"
      :editor-name="app.preferences.value.externalEditor"
      :shell-name="app.preferences.value.shell"
      :default-branch="app.preferences.value.defaultBranch"
      :show-stashed="repoState.showStashedChanges.value"
      @action="handleMenuAction"
    />

    <WelcomeView
      v-if="app.loaded.value && !app.welcomeCompleted.value"
      :accounts="app.accounts.value"
      :global-git-config="app.globalGitConfig.value"
      @authenticated="app.addAccount"
      @save-git-config="(name, email) => app.saveGlobalGitConfig(name, email)"
      @finish="app.completeWelcome"
    />

    <template v-else-if="app.loaded.value">
      <TopToolbar
        v-model:open-foldout="openFoldout"
        :repositories="app.repositories.value"
        :selected-repository="app.selectedRepository.value"
        :open-repository-ids="app.openRepositoryIds.value"
        :bookmark-folders="app.bookmarkFolders.value"
        :status="repoState.status.value"
        :branches="repoState.branches.value"
        :pull-requests="repoState.pullRequests.value"
        :syncing-action="repoState.syncingAction.value"
        :sidebar-width="sidebarWidth"
        @select-repo="app.selectRepository"
        @close-tab="app.closeRepositoryTab"
        @open-bookmarks="modal = { type: 'bookmarks' }"
        @open-clone="modal = { type: 'clone' }"
        @open-create-repo="modal = { type: 'create-repo' }"
        @open-add-local="modal = { type: 'add-local' }"
        @remove-repo="requestRemoveRepository"
        @checkout-branch="handleCheckoutBranch"
        @open-create-branch="modal = { type: 'create-branch' }"
        @open-merge="modal = { type: 'branch-operation', mode: 'merge' }"
        @open-squash-merge="modal = { type: 'branch-operation', mode: 'squash' }"
        @open-rebase="modal = { type: 'branch-operation', mode: 'rebase' }"
        @sync-action="handleSyncAction"
        @open-external-url="url => invoke('open_external_url', { url })"
      />

      <NoRepositoriesView
        v-if="!app.selectedRepository.value"
        :accounts="app.accounts.value"
        :account-repos="app.accountRepos.value"
        @refresh-account-repos="app.loadAccountRepositories"
        @clone-url="url => (modal = { type: 'clone', prefillUrl: url })"
        @create-repo="modal = { type: 'create-repo' }"
        @add-local="modal = { type: 'add-local' }"
        @create-tutorial="handleCreateTutorial"
      />

      <div v-else class="workspace-shell">
        <aside class="repo-sidebar" :style="{ width: sidebarWidth + 'px' }">
          <div class="sidebar-tabs" role="tablist">
            <button
              type="button"
              class="sidebar-tab"
              :class="{ active: repoState.activeTab.value === 'changes' }"
              @click="repoState.activeTab.value = 'changes'"
            >
              <span>Changes</span>
              <span v-if="(repoState.status.value?.changes.length ?? 0) > 0" class="tab-count-badge">
                {{ repoState.status.value?.changes.length }}
              </span>
            </button>
            <button
              type="button"
              class="sidebar-tab"
              :class="{ active: repoState.activeTab.value === 'history' }"
              @click="repoState.activeTab.value = 'history'"
            >
              History
            </button>
          </div>

          <ChangesSidebar
            v-if="repoState.activeTab.value === 'changes'"
            ref="changesRef"
            v-model:filter-text="repoState.changesFilterText.value"
            :changes="repoState.status.value?.changes ?? []"
            :filtered-changes="repoState.filteredChanges.value"
            :active-file-path="repoState.activeChangedFile.value"
            :checked-files="repoState.checkedChangedFiles.value"
            :show-filter="showChangesFilter"
            :current-branch="repoState.status.value?.branch ?? 'main'"
            :author-name="app.globalGitConfig.value.userName"
            :author-email="app.globalGitConfig.value.userEmail"
            :active-account="activeAccount"
            :show-commit-length-warning="app.preferences.value.showCommitLengthWarning"
            :stashes="repoState.stashes.value"
            :show-stashed-changes="repoState.showStashedChanges.value"
            :undoable-commit="repoState.undoableCommit.value"
            :operation-in-progress="repoState.status.value?.operationInProgress ?? null"
            :view-mode="app.preferences.value.changesViewMode"
            :tree-mode="app.preferences.value.changesTreeMode"
            :active-diff-staged="repoState.activeDiffStaged.value"
            @update:view-mode="m => app.updatePreferences({ changesViewMode: m })"
            @update:tree-mode="t => app.updatePreferences({ changesTreeMode: t })"
            @select-file="(f, preferStaged) => app.selectedRepository.value && repoState.selectChangedFile(app.selectedRepository.value.path, f, app.preferences.value.hideWhitespaceInDiff, preferStaged)"
            @stage-files="handleStageFiles"
            @unstage-files="handleUnstageFiles"
            @resolve-conflict="handleResolveConflict"
            @toggle-file-checked="repoState.setFileChecked"
            @toggle-all-checked="repoState.toggleAllFilesChecked"
            @commit="handleCommit"
            @undo-commit="handleUndoCommit"
            @discard-file="f => requestDiscard([f], false)"
            @discard-all="repoState.status.value?.changes.length && requestDiscard([...repoState.status.value.changes], true)"
            @stash-all="handleMenuAction('stash-all')"
            @toggle-stashed="repoState.showStashedChanges.value = !repoState.showStashedChanges.value"
            @open-in-editor="rel => app.selectedRepository.value && invoke('open_in_editor', { editorCmd: getSelectedEditorCmd(), path: `${app.selectedRepository.value.path}/${rel}` })"
            @reveal-in-file-manager="() => app.selectedRepository.value && invoke('open_in_file_manager', { path: app.selectedRepository.value.path })"
            @abort-operation="op => app.selectedRepository.value && invoke('abort_git_operation', { path: app.selectedRepository.value.path, op }).then(refreshCurrent)"
            @continue-operation="op => app.selectedRepository.value && invoke('continue_git_operation', { path: app.selectedRepository.value.path, op }).then(refreshCurrent)"
          />

          <HistorySidebar
            v-else
            :repository-path="app.selectedRepository.value.path"
            :commits="repoState.commits.value"
            :branches="repoState.branches.value"
            :selected-commit-sha="repoState.selectedCommitSha.value"
            :compare-branch="repoState.compareBranch.value"
            :prefer-absolute-dates="app.preferences.value.preferAbsoluteDates"
            @select-commit="sha => app.selectedRepository.value && repoState.selectCommit(app.selectedRepository.value.path, sha, app.preferences.value.hideWhitespaceInDiff)"
            @update:compare-branch="b => { repoState.compareBranch.value = b; refreshCurrent() }"
            @revert-commit="sha => app.selectedRepository.value && invoke('revert_commit', { path: app.selectedRepository.value.path, sha }).then(() => { app.showToast('Reverted commit'); refreshCurrent() })"
            @cherry-pick-commit="sha => app.selectedRepository.value && invoke('cherry_pick_commit', { path: app.selectedRepository.value.path, sha }).then(() => { app.showToast('Cherry-picked commit'); refreshCurrent() })"
            @reset-commit="(sha, summary) => (modal = { type: 'reset-commit', sha, summary })"
            @interactive-rebase="sha => (modal = { type: 'interactive-rebase', ontoSha: sha })"
            @create-patch-from-commit="sha => (modal = { type: 'patch', sha })"
            @archive-commit="sha => (modal = { type: 'archive', refName: sha })"
            @create-branch-from-commit="sha => (modal = { type: 'create-branch', fromSha: sha })"
            @create-tag-from-commit="sha => (modal = { type: 'create-tag', sha })"
            @checkout-commit="requestCheckoutCommit"
            @copy-sha="copySha"
          />
        </aside>

        <div class="sidebar-resizer" @mousedown="startResize" />

        <DiffViewer
          :repository="app.selectedRepository.value"
          :mode="repoState.activeTab.value"
          :show-stashed-changes="repoState.showStashedChanges.value"
          :active-stash="repoState.activeStash.value"
          :selected-stash-file="repoState.selectedStashFile.value"
          :stash-diff="repoState.stashFileDiff.value"
          :diff="repoState.currentDiff.value"
          :selected-commit="repoState.selectedCommit.value"
          :commit-files="repoState.commitFiles.value"
          :selected-commit-file="repoState.selectedCommitFile.value"
          :show-side-by-side="app.preferences.value.showSideBySideDiff"
          :hide-whitespace="app.preferences.value.hideWhitespaceInDiff"
          :tab-size="app.preferences.value.tabSize"
          :prefer-absolute-dates="app.preferences.value.preferAbsoluteDates"
          :editor-name="app.preferences.value.externalEditor"
          :active-file-conflicted="activeFileConflicted"
          :active-diff-staged="repoState.activeDiffStaged.value"
          @toggle-side-by-side="app.updatePreferences({ showSideBySideDiff: !app.preferences.value.showSideBySideDiff })"
          @stage-hunk="handleStageHunk"
          @unstage-hunk="handleUnstageHunk"
          @discard-hunk="handleDiscardHunk"
          @resolve-conflict="handleResolveConflict"
          @launch-external-diff="handleExternalDiff"
          @launch-external-merge="handleExternalMerge"
          @toggle-hide-whitespace="async () => { await app.updatePreferences({ hideWhitespaceInDiff: !app.preferences.value.hideWhitespaceInDiff }); refreshCurrent() }"
          @select-commit-file="fp => app.selectedRepository.value && repoState.selectedCommitSha.value && repoState.loadCommitFileDiff(app.selectedRepository.value.path, repoState.selectedCommitSha.value, fp, app.preferences.value.hideWhitespaceInDiff)"
          @select-stash-file="fp => app.selectedRepository.value && repoState.activeStash.value && repoState.loadStashDiff(app.selectedRepository.value.path, repoState.activeStash.value.name, fp)"
          @restore-stash="name => app.selectedRepository.value && invoke('pop_stash', { path: app.selectedRepository.value.path, stashRef: name }).then(() => { repoState.showStashedChanges.value = false; refreshCurrent() })"
          @discard-stash="requestDiscardStash"
          @close-stash-view="repoState.showStashedChanges.value = false"
          @open-in-editor="rel => app.selectedRepository.value && invoke('open_in_editor', { editorCmd: getSelectedEditorCmd(), path: rel ? `${app.selectedRepository.value.path}/${rel}` : app.selectedRepository.value.path })"
          @open-file-manager="() => app.selectedRepository.value && invoke('open_in_file_manager', { path: app.selectedRepository.value.path })"
          @view-on-github="openRepoOnGithub"
          @create-pull-request="openCreatePrOnGithub"
          @copy-sha="copySha"
          @revert-commit="sha => app.selectedRepository.value && invoke('revert_commit', { path: app.selectedRepository.value.path, sha }).then(() => { app.showToast('Reverted commit'); refreshCurrent() })"
          @reset-commit="(sha, summary) => (modal = { type: 'reset-commit', sha, summary })"
          @create-patch-from-commit="sha => (modal = { type: 'patch', sha })"
          @open-file-log="fp => (modal = { type: 'file-log', filePath: fp })"
          @open-blame="(fp, rev) => (modal = { type: 'blame', filePath: fp, rev })"
        />
      </div>
    </template>

    <PreferencesModal
      v-if="modal.type === 'preferences'"
      :initial-tab="modal.tab"
      :accounts="app.accounts.value"
      :preferences="{ ...app.preferences.value, customActions: [...app.preferences.value.customActions] }"
      :global-git-config="app.globalGitConfig.value"
      :available-editors="app.availableEditors.value"
      :available-shells="app.availableShells.value"
      @close="modal = { type: 'none' }"
      @save-preferences="app.updatePreferences"
      @save-git-config="(n, e, db) => app.saveGlobalGitConfig(n, e, db)"
      @dot-com-sign-in="modal = { type: 'sign-in', mode: 'dotcom' }"
      @enterprise-sign-in="modal = { type: 'sign-in', mode: 'enterprise' }"
      @host-sign-in="provider => (modal = { type: 'sign-in', mode: provider })"
      @logout-account="app.removeAccount"
    />

    <ModalsContainer
      :modal="modal"
      :accounts="app.accounts.value"
      :account-repos="app.accountRepos.value"
      :selected-repository="app.selectedRepository.value"
      :branches="repoState.branches.value"
      :current-branch="repoState.status.value?.branch ?? 'main'"
      :default-branch="app.preferences.value.defaultBranch"
      @close="modal = { type: 'none' }"
      @authenticated="app.addAccount"
      @repo-added="app.addRepository"
      @refresh-status="refreshCurrent"
      @discard-confirmed="pendingDiscard && executeDiscard(pendingDiscard.files, pendingDiscard.all)"
      @open-generic-auth="(remoteUrl, retryAction) => (modal = { type: 'generic-auth', remoteUrl, retryAction })"
      @toast="app.showToast"
    />

    <SourcetreeToolsModal
      :modal="modal"
      :selected-repository="app.selectedRepository.value"
      :repositories="app.repositories.value"
      :bookmark-folders="app.bookmarkFolders.value"
      :custom-actions="app.preferences.value.customActions"
      :active-file-path="repoState.activeChangedFile.value"
      :selected-sha="repoState.selectedCommitSha.value"
      :branches="repoState.branches.value"
      :commits="repoState.commits.value"
      :current-branch="repoState.status.value?.branch ?? 'main'"
      :prefer-absolute-dates="app.preferences.value.preferAbsoluteDates"
      @close="modal = { type: 'none' }"
      @refresh-status="refreshCurrent"
      @toast="app.showToast"
      @switch-modal="m => (modal = m)"
      @create-folder="app.createBookmarkFolder"
      @delete-folder="app.deleteBookmarkFolder"
      @assign-folder="(repoId, folder) => app.updateRepositoryMeta(repoId, { bookmarkFolder: folder })"
      @open-preferences-tab="tab => (modal = { type: 'preferences', tab })"
    />

    <div v-if="app.toastMessage.value" class="toast-banner">
      {{ app.toastMessage.value }}
    </div>
  </div>
</template>

<style scoped>
#desktop-app-container {
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background-color: var(--background-color);
  color: var(--text-color);
}

.workspace-shell {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: row;
}

.repo-sidebar {
  display: flex;
  flex-direction: column;
  flex-shrink: 0;
  min-width: 220px;
  max-width: 500px;
  border-right: 1px solid var(--box-border-color);
  background-color: var(--box-background-color);
}

.sidebar-tabs {
  height: var(--tab-bar-height);
  display: flex;
  border-bottom: 1px solid var(--box-border-color);
  background-color: var(--tab-bar-background-color);
  flex-shrink: 0;
}

.sidebar-tab {
  flex: 1;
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

.sidebar-tab:hover {
  background-color: var(--tab-bar-hover-background-color);
}

.sidebar-tab.active {
  color: var(--text-color);
  border-bottom-color: var(--tab-bar-active-color);
}

.tab-count-badge {
  font-size: 10px;
  padding: 1px 6px;
  border-radius: 10px;
  background-color: var(--tab-bar-count-background-color);
}

.sidebar-resizer {
  width: 4px;
  cursor: col-resize;
  background: transparent;
  margin-left: -2px;
  z-index: 10;
}

.sidebar-resizer:hover {
  background-color: var(--focus-color);
}

.toast-banner {
  position: fixed;
  bottom: 18px;
  right: 18px;
  padding: 8px 14px;
  border-radius: 6px;
  background-color: rgba(27, 31, 35, 0.9);
  color: #ffffff;
  font-weight: 600;
  box-shadow: var(--base-box-shadow);
  z-index: 100;
}
</style>
