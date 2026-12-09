<script setup lang="ts">
import { computed, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { formatRelativeTime } from '../utils/format'
import CodeLine from './CodeLine.vue'
import type {
  ActiveModal,
  BlameLine,
  BranchInfo,
  CommitInfo,
  CustomAction,
  FileDiff,
  GitFlowStatus,
  HgShelveEntry,
  LfsStatus,
  PreferencesTabKey,
  ProcessLogEntry,
  RebaseTodoItem,
  RemoteInfo,
  RepositoryEntry,
  SshAgentStatus,
  SshKeyInfo,
  SubmoduleInfo,
  SubtreeEntry,
} from '../types/desktop'

const props = defineProps<{
  modal: ActiveModal
  selectedRepository: RepositoryEntry | null
  repositories?: readonly RepositoryEntry[]
  bookmarkFolders?: readonly string[]
  customActions?: readonly CustomAction[]
  activeFilePath?: string | null
  selectedSha?: string | null
  branches: readonly BranchInfo[]
  commits: readonly CommitInfo[]
  currentBranch: string
  preferAbsoluteDates: boolean
}>()

const emit = defineEmits<{
  close: []
  refreshStatus: []
  toast: [msg: string]
  switchModal: [m: ActiveModal]
  createFolder: [name: string]
  deleteFolder: [name: string]
  assignFolder: [repoId: string, folder: string | null]
  openPreferencesTab: [tab: PreferencesTabKey]
}>()

const busy = shallowRef(false)
const error = shallowRef<string | null>(null)
const infoMsg = shallowRef<string | null>(null)

// Git Flow
const flowStatus = ref<GitFlowStatus | null>(null)
const flowMaster = shallowRef('main')
const flowDevelop = shallowRef('develop')
const flowFeatPrefix = shallowRef('feature/')
const flowRelPrefix = shallowRef('release/')
const flowHotPrefix = shallowRef('hotfix/')
const flowVerPrefix = shallowRef('')
const flowActionKind = shallowRef<'feature' | 'release' | 'hotfix'>('feature')
const flowName = shallowRef('')
const flowDeleteFinish = shallowRef(true)

// Interactive Rebase
const rebaseOntoSha = shallowRef('')
const rebaseItems = ref<Array<RebaseTodoItem & { summary: string; authorName: string; shortSha: string }>>([])

// Reset Commit
const resetMode = shallowRef<'soft' | 'mixed' | 'hard'>('mixed')

// File Log & Diff
const logFilePath = shallowRef('')
const fileLogCommits = ref<CommitInfo[]>([])
const selectedFileLogSha = shallowRef<string | null>(null)
const fileLogDiff = ref<FileDiff | null>(null)

// Blame
const blameFilePath = shallowRef('')
const blameRev = shallowRef('')
const blameLines = ref<BlameLine[]>([])

// Git LFS
const lfsStatus = ref<LfsStatus | null>(null)
const lfsTrackPattern = shallowRef('')

// Submodules
const submodules = ref<SubmoduleInfo[]>([])
const subUrl = shallowRef('')
const subPath = shallowRef('')

// Subtree
const subtrees = ref<SubtreeEntry[]>([])
const subtreeMode = shallowRef<'add' | 'pull' | 'push'>('add')
const subtreePrefix = shallowRef('')
const subtreeUrl = shallowRef('')
const subtreeRef = shallowRef('main')
const subtreeSquash = shallowRef(true)

// Patch
const patchTab = shallowRef<'create' | 'apply'>('create')
const patchCreateMode = shallowRef<'working' | 'commit' | 'range'>('working')
const patchRefSpec = shallowRef('')
const patchOutPath = shallowRef('')
const patchInPath = shallowRef('')
const patchApplyMode = shallowRef<'apply' | '3way' | 'am'>('apply')
const patchCheckPreview = shallowRef('')

// Archive
const archiveRef = shallowRef('HEAD')
const archiveFormat = shallowRef<'zip' | 'tar.gz'>('zip')
const archiveOutPath = shallowRef('')

// Remotes
const remotesList = ref<RemoteInfo[]>([])
const newRemoteName = shallowRef('')
const newRemoteUrl = shallowRef('')

// SSH Keys & Agent
const sshKeys = ref<SshKeyInfo[]>([])
const sshAgentStatus = ref<SshAgentStatus>({ running: false, loadedKeys: [] })
const newSshKeyName = shallowRef('id_ed25519_valonsy')
const newSshKeyComment = shallowRef('')
const newSshKeyType = shallowRef<'ed25519' | 'rsa'>('ed25519')

// Process Manager
const processLogs = ref<ProcessLogEntry[]>([])

// Bookmark Folders
const newFolderName = shallowRef('')

// Custom Actions Runner
const customActionOutput = shallowRef('')

// Mercurial (Hg)
const hgVersion = shallowRef<string | null>(null)
const hgShelves = ref<HgShelveEntry[]>([])
const hgShelveName = shallowRef('')
const hgGraftRev = shallowRef('')
const hgStripRev = shallowRef('')
const hgOutput = shallowRef('')

const isToolModal = computed(() =>
  [
    'git-flow',
    'interactive-rebase',
    'reset-commit',
    'file-log',
    'blame',
    'git-lfs',
    'submodules',
    'subtree',
    'patch',
    'archive',
    'remotes',
    'ssh-keys',
    'process-manager',
    'bookmarks',
    'custom-actions',
    'mercurial',
  ].includes(props.modal.type)
)

const activeFlowBranches = computed(() => {
  if (!flowStatus.value) return []
  const prefix =
    flowActionKind.value === 'feature'
      ? flowStatus.value.featurePrefix
      : flowActionKind.value === 'release'
        ? flowStatus.value.releasePrefix
        : flowStatus.value.hotfixPrefix
  return props.branches.filter(b => !b.isRemote && b.name.startsWith(prefix))
})

watch(
  () => props.modal,
  async m => {
    error.value = null
    infoMsg.value = null
    busy.value = false
    if (m.type === 'ssh-keys') {
      await loadSshInfo()
      return
    }
    if (m.type === 'process-manager') {
      await loadProcessLogs()
      return
    }
    if (m.type === 'bookmarks') {
      newFolderName.value = ''
      return
    }
    const repo = props.selectedRepository
    if (!repo) return

    if (m.type === 'git-flow') {
      await loadFlowStatus()
    } else if (m.type === 'interactive-rebase') {
      const base =
        m.ontoSha ||
        (props.commits.length > 5
          ? props.commits[5].sha
          : props.commits[props.commits.length - 1]?.sha || '')
      rebaseOntoSha.value = base
      await loadRebaseList()
    } else if (m.type === 'reset-commit') {
      resetMode.value = 'mixed'
    } else if (m.type === 'file-log') {
      logFilePath.value = m.filePath
      await loadFileLog()
    } else if (m.type === 'blame') {
      blameFilePath.value = m.filePath
      blameRev.value = m.rev ?? ''
      await loadBlame()
    } else if (m.type === 'git-lfs') {
      await loadLfsStatus()
    } else if (m.type === 'submodules') {
      await loadSubmodules()
    } else if (m.type === 'subtree') {
      await loadSubtrees()
    } else if (m.type === 'patch') {
      patchCreateMode.value = m.sha ? 'commit' : 'working'
      patchRefSpec.value = m.sha ?? ''
      patchCheckPreview.value = ''
    } else if (m.type === 'archive') {
      archiveRef.value = m.refName || 'HEAD'
    } else if (m.type === 'remotes') {
      await loadRemotes()
    } else if (m.type === 'custom-actions') {
      customActionOutput.value = ''
    } else if (m.type === 'mercurial') {
      hgOutput.value = ''
      await loadHgData()
    }
  },
  { immediate: true }
)

async function loadFlowStatus() {
  const repo = props.selectedRepository
  if (!repo) return
  try {
    const st = await invoke<GitFlowStatus>('get_git_flow_status', { path: repo.path })
    flowStatus.value = st
    flowMaster.value = st.masterBranch
    flowDevelop.value = st.developBranch
    flowFeatPrefix.value = st.featurePrefix
    flowRelPrefix.value = st.releasePrefix
    flowHotPrefix.value = st.hotfixPrefix
    flowVerPrefix.value = st.versionPrefix
  } catch (e) {
    error.value = String(e)
  }
}

async function handleInitGitFlow() {
  const repo = props.selectedRepository
  if (!repo) return
  busy.value = true
  error.value = null
  try {
    await invoke('init_git_flow', {
      path: repo.path,
      masterBranch: flowMaster.value,
      developBranch: flowDevelop.value,
      featurePrefix: flowFeatPrefix.value,
      releasePrefix: flowRelPrefix.value,
      hotfixPrefix: flowHotPrefix.value,
      versionPrefix: flowVerPrefix.value,
    })
    infoMsg.value = 'Git Flow initialized.'
    await loadFlowStatus()
    emit('refreshStatus')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function handleFlowStart() {
  const repo = props.selectedRepository
  if (!repo) return
  busy.value = true
  error.value = null
  try {
    const created = await invoke<string>('git_flow_start', {
      path: repo.path,
      kind: flowActionKind.value,
      name: flowName.value,
    })
    flowName.value = ''
    infoMsg.value = `Started ${created}`
    await loadFlowStatus()
    emit('refreshStatus')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function handleFlowFinish() {
  const repo = props.selectedRepository
  if (!repo) return
  busy.value = true
  error.value = null
  try {
    await invoke('git_flow_finish', {
      path: repo.path,
      kind: flowActionKind.value,
      name: flowName.value,
      deleteBranch: flowDeleteFinish.value,
    })
    infoMsg.value = `Finished ${flowActionKind.value} ${flowName.value}`
    flowName.value = ''
    await loadFlowStatus()
    emit('refreshStatus')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function loadRebaseList() {
  const repo = props.selectedRepository
  if (!repo || !rebaseOntoSha.value) return
  busy.value = true
  error.value = null
  try {
    const list = await invoke<CommitInfo[]>('get_rebase_commits', {
      path: repo.path,
      ontoSha: rebaseOntoSha.value,
    })
    rebaseItems.value = list.map(c => ({
      sha: c.sha,
      shortSha: c.shortSha,
      summary: c.summary,
      authorName: c.authorName,
      action: 'pick',
      newMessage: c.summary,
    }))
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

function moveRebaseItem(idx: number, dir: -1 | 1) {
  const target = idx + dir
  if (target < 0 || target >= rebaseItems.value.length) return
  const arr = [...rebaseItems.value]
  const [item] = arr.splice(idx, 1)
  arr.splice(target, 0, item)
  rebaseItems.value = arr
}

async function handleRunInteractiveRebase() {
  const repo = props.selectedRepository
  if (!repo || rebaseItems.value.length === 0) return
  const emptyReword = rebaseItems.value.find(i => i.action === 'reword' && !(i.newMessage ?? '').trim())
  if (emptyReword) {
    error.value = `Please enter a commit message for reword on ${emptyReword.shortSha}.`
    return
  }
  busy.value = true
  error.value = null
  try {
    await invoke<string>('run_interactive_rebase', {
      path: repo.path,
      ontoSha: rebaseOntoSha.value,
      items: rebaseItems.value.map(i => ({
        sha: i.sha,
        action: i.action,
        newMessage: i.action === 'reword' ? i.newMessage : null,
      })),
    })
    emit('toast', 'Interactive rebase completed')
    emit('refreshStatus')
    emit('close')
  } catch (e) {
    error.value = String(e)
    emit('refreshStatus')
  } finally {
    busy.value = false
  }
}

async function handleResetCommit() {
  const repo = props.selectedRepository
  if (!repo || props.modal.type !== 'reset-commit') return
  busy.value = true
  error.value = null
  try {
    await invoke('reset_to_commit', {
      path: repo.path,
      sha: props.modal.sha,
      mode: resetMode.value,
    })
    emit('toast', `Reset branch (${resetMode.value}) to ${props.modal.sha.slice(0, 7)}`)
    emit('refreshStatus')
    emit('close')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function loadFileLog() {
  const repo = props.selectedRepository
  if (!repo || !logFilePath.value.trim()) return
  busy.value = true
  error.value = null
  try {
    const list = await invoke<CommitInfo[]>('get_file_history', {
      path: repo.path,
      filePath: logFilePath.value.trim(),
      limit: 120,
    })
    fileLogCommits.value = list
    if (list.length > 0) {
      await selectFileLogCommit(list[0].sha)
    } else {
      selectedFileLogSha.value = null
      fileLogDiff.value = null
    }
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function selectFileLogCommit(sha: string) {
  const repo = props.selectedRepository
  if (!repo) return
  selectedFileLogSha.value = sha
  error.value = null
  try {
    fileLogDiff.value = await invoke<FileDiff>('get_commit_file_diff', {
      path: repo.path,
      sha,
      filePath: logFilePath.value.trim(),
      ignoreWhitespace: false,
    })
  } catch (e) {
    fileLogDiff.value = null
    error.value = String(e)
  }
}

async function loadBlame() {
  const repo = props.selectedRepository
  if (!repo || !blameFilePath.value.trim()) return
  busy.value = true
  error.value = null
  try {
    blameLines.value = await invoke<BlameLine[]>('get_file_blame', {
      path: repo.path,
      filePath: blameFilePath.value.trim(),
      rev: blameRev.value.trim() || null,
    })
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function loadLfsStatus() {
  const repo = props.selectedRepository
  if (!repo) return
  try {
    lfsStatus.value = await invoke<LfsStatus>('get_lfs_status', { path: repo.path })
  } catch (e) {
    error.value = String(e)
  }
}

async function runLfsCommand(cmd: string, arg?: string) {
  const repo = props.selectedRepository
  if (!repo) return
  busy.value = true
  error.value = null
  infoMsg.value = null
  try {
    let out = ''
    if (cmd === 'install') out = await invoke('lfs_install', { path: repo.path })
    else if (cmd === 'track') {
      out = await invoke('lfs_track', { path: repo.path, pattern: arg ?? '' })
      lfsTrackPattern.value = ''
    } else if (cmd === 'untrack') {
      out = await invoke('lfs_untrack', { path: repo.path, pattern: arg ?? '' })
    } else {
      out = await invoke('lfs_action', { path: repo.path, action: cmd })
    }
    infoMsg.value = out || `LFS ${cmd} succeeded`
    await loadLfsStatus()
    emit('refreshStatus')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function loadSubmodules() {
  const repo = props.selectedRepository
  if (!repo) return
  try {
    submodules.value = await invoke<SubmoduleInfo[]>('list_submodules', { path: repo.path })
  } catch (e) {
    error.value = String(e)
  }
}

async function handleAddSubmodule() {
  const repo = props.selectedRepository
  if (!repo) return
  busy.value = true
  error.value = null
  try {
    await invoke('add_submodule', { path: repo.path, url: subUrl.value, subPath: subPath.value })
    subUrl.value = ''
    subPath.value = ''
    infoMsg.value = 'Submodule added.'
    await loadSubmodules()
    emit('refreshStatus')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function handleUpdateSubmodules() {
  const repo = props.selectedRepository
  if (!repo) return
  busy.value = true
  error.value = null
  try {
    const out = await invoke<string>('update_submodules', { path: repo.path })
    infoMsg.value = out || 'Submodules updated.'
    await loadSubmodules()
    emit('refreshStatus')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function handleRemoveSubmodule(sp: string) {
  const repo = props.selectedRepository
  if (!repo) return
  busy.value = true
  error.value = null
  try {
    await invoke('remove_submodule', { path: repo.path, subPath: sp })
    infoMsg.value = `Removed submodule ${sp}`
    await loadSubmodules()
    emit('refreshStatus')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function loadSubtrees() {
  const repo = props.selectedRepository
  if (!repo) return
  try {
    subtrees.value = await invoke<SubtreeEntry[]>('list_subtrees', { path: repo.path })
  } catch (e) {
    error.value = String(e)
  }
}

async function handleSubtreeSubmit() {
  const repo = props.selectedRepository
  if (!repo) return
  busy.value = true
  error.value = null
  try {
    const fn =
      subtreeMode.value === 'add'
        ? 'subtree_add'
        : subtreeMode.value === 'pull'
          ? 'subtree_pull'
          : 'subtree_push'
    const out = await invoke<string>(fn, {
      path: repo.path,
      prefix: subtreePrefix.value,
      repoUrl: subtreeUrl.value,
      branchRef: subtreeRef.value,
      squash: subtreeSquash.value,
    })
    infoMsg.value = out || `Subtree ${subtreeMode.value} completed.`
    await loadSubtrees()
    emit('refreshStatus')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function browseSavePatch() {
  const p = await invoke<string | null>('save_file_dialog', {
    title: 'Save Patch File',
    defaultName: 'changes.patch',
  })
  if (p) patchOutPath.value = p
}

async function browseOpenPatch() {
  const p = await invoke<string | null>('pick_file_dialog', {
    title: 'Select Patch File',
    filterPattern: '*.patch *.diff',
  })
  if (p) patchInPath.value = p
}

async function handleCreatePatch() {
  const repo = props.selectedRepository
  if (!repo) return
  busy.value = true
  error.value = null
  try {
    const out = await invoke<string>('create_patch', {
      path: repo.path,
      mode: patchCreateMode.value,
      refSpec: patchRefSpec.value,
      outputPath: patchOutPath.value,
    })
    infoMsg.value = `Saved patch to ${out}`
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function handleCheckPatch() {
  const repo = props.selectedRepository
  if (!repo) return
  busy.value = true
  error.value = null
  try {
    patchCheckPreview.value = await invoke<string>('check_patch', {
      path: repo.path,
      patchPath: patchInPath.value,
    })
    infoMsg.value = 'Patch check passed cleanly.'
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function handleApplyPatch() {
  const repo = props.selectedRepository
  if (!repo) return
  busy.value = true
  error.value = null
  try {
    await invoke<string>('apply_patch', {
      path: repo.path,
      patchPath: patchInPath.value,
      mode: patchApplyMode.value,
    })
    emit('toast', 'Patch applied')
    emit('refreshStatus')
    emit('close')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function browseArchiveDest() {
  const repoName = props.selectedRepository?.name || 'repository'
  const ext = archiveFormat.value === 'zip' ? 'zip' : 'tar.gz'
  const p = await invoke<string | null>('save_file_dialog', {
    title: 'Export Repository Archive',
    defaultName: `${repoName}.${ext}`,
  })
  if (p) archiveOutPath.value = p
}

async function handleArchive() {
  const repo = props.selectedRepository
  if (!repo) return
  busy.value = true
  error.value = null
  try {
    const out = await invoke<string>('archive_repository', {
      path: repo.path,
      treeIsh: archiveRef.value,
      format: archiveFormat.value,
      outputPath: archiveOutPath.value,
    })
    emit('toast', `Archive exported to ${out}`)
    emit('close')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function loadRemotes() {
  const repo = props.selectedRepository
  if (!repo) return
  try {
    remotesList.value = await invoke<RemoteInfo[]>('list_remotes', { path: repo.path })
  } catch (e) {
    error.value = String(e)
  }
}

async function handleAddRemote() {
  const repo = props.selectedRepository
  if (!repo || !newRemoteName.value.trim() || !newRemoteUrl.value.trim()) return
  busy.value = true
  error.value = null
  try {
    await invoke('add_remote', { path: repo.path, name: newRemoteName.value, url: newRemoteUrl.value })
    newRemoteName.value = ''
    newRemoteUrl.value = ''
    infoMsg.value = 'Remote added.'
    await loadRemotes()
    emit('refreshStatus')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function handleUpdateRemoteUrl(name: string, url: string) {
  const repo = props.selectedRepository
  if (!repo || !url.trim()) return
  busy.value = true
  error.value = null
  try {
    await invoke('set_remote_url', { path: repo.path, name, url })
    infoMsg.value = `Updated ${name}`
    await loadRemotes()
    emit('refreshStatus')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function handleRemoveRemote(name: string) {
  const repo = props.selectedRepository
  if (!repo) return
  busy.value = true
  error.value = null
  try {
    await invoke('remove_remote', { path: repo.path, name })
    infoMsg.value = `Removed remote ${name}`
    await loadRemotes()
    emit('refreshStatus')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function handleFetchRemote(name: string) {
  const repo = props.selectedRepository
  if (!repo) return
  busy.value = true
  error.value = null
  try {
    await invoke('fetch_remote', { path: repo.path, name })
    infoMsg.value = `Fetched ${name}`
    emit('refreshStatus')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function loadSshInfo() {
  try {
    const [keys, agent] = await Promise.all([
      invoke<SshKeyInfo[]>('list_ssh_keys'),
      invoke<SshAgentStatus>('get_ssh_agent_status'),
    ])
    sshKeys.value = keys
    sshAgentStatus.value = agent
  } catch (e) {
    error.value = String(e)
  }
}

async function handleGenerateSshKey() {
  busy.value = true
  error.value = null
  try {
    await invoke<SshKeyInfo>('generate_ssh_key', {
      name: newSshKeyName.value,
      comment: newSshKeyComment.value,
      keyType: newSshKeyType.value,
    })
    infoMsg.value = `Generated SSH key ${newSshKeyName.value}`
    await loadSshInfo()
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function handleAddSshToAgent(keyPath: string) {
  busy.value = true
  error.value = null
  try {
    sshAgentStatus.value = await invoke<SshAgentStatus>('add_ssh_key_to_agent', { keyPath })
    infoMsg.value = 'Added key to SSH agent.'
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

function copyPublicKey(pub: string) {
  window.navigator.clipboard?.writeText(pub)
  emit('toast', 'Copied public key to clipboard')
}

async function loadProcessLogs() {
  try {
    processLogs.value = await invoke<ProcessLogEntry[]>('list_process_logs')
  } catch (e) {
    error.value = String(e)
  }
}

async function handleClearProcessLogs() {
  await invoke('clear_process_logs')
  processLogs.value = []
}

async function handleRunCustomAction(act: CustomAction) {
  const repo = props.selectedRepository
  if (!repo) return
  busy.value = true
  error.value = null
  try {
    const out = await invoke<string>('run_custom_action', {
      repoPath: repo.path,
      command: act.command,
      args: act.args,
      filePath: props.activeFilePath ?? null,
      sha: props.selectedSha ?? null,
      branch: props.currentBranch,
    })
    customActionOutput.value = out
    infoMsg.value = `Ran ${act.name}`
    emit('refreshStatus')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function loadHgData() {
  try {
    hgVersion.value = await invoke<string | null>('hg_check_installed')
    if (hgVersion.value && props.selectedRepository?.vcs === 'hg') {
      hgShelves.value = await invoke<HgShelveEntry[]>('hg_list_shelves', {
        path: props.selectedRepository.path,
      })
    } else {
      hgShelves.value = []
    }
  } catch (e) {
    error.value = String(e)
  }
}

async function handleHgShelve() {
  const repo = props.selectedRepository
  if (!repo) return
  busy.value = true
  error.value = null
  try {
    hgOutput.value = await invoke<string>('hg_shelve', {
      path: repo.path,
      name: hgShelveName.value.trim() || null,
    })
    hgShelveName.value = ''
    await loadHgData()
    emit('refreshStatus')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function handleHgUnshelve(name: string, keep: boolean) {
  const repo = props.selectedRepository
  if (!repo) return
  busy.value = true
  error.value = null
  try {
    hgOutput.value = await invoke<string>('hg_unshelve', { path: repo.path, name, keep })
    await loadHgData()
    emit('refreshStatus')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function handleHgDeleteShelve(name: string) {
  const repo = props.selectedRepository
  if (!repo) return
  busy.value = true
  error.value = null
  try {
    hgOutput.value = await invoke<string>('hg_delete_shelve', { path: repo.path, name })
    await loadHgData()
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function handleHgGraft() {
  const repo = props.selectedRepository
  if (!repo || !hgGraftRev.value.trim()) return
  busy.value = true
  error.value = null
  try {
    hgOutput.value = await invoke<string>('hg_graft', { path: repo.path, rev: hgGraftRev.value })
    hgGraftRev.value = ''
    emit('refreshStatus')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function handleHgStrip() {
  const repo = props.selectedRepository
  if (!repo || !hgStripRev.value.trim()) return
  busy.value = true
  error.value = null
  try {
    hgOutput.value = await invoke<string>('hg_strip', { path: repo.path, rev: hgStripRev.value })
    hgStripRev.value = ''
    emit('refreshStatus')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div v-if="isToolModal" class="modal-backdrop" @mousedown.self="emit('close')">
    <div
      class="modal-dialog tool-dialog"
      :class="{
        'wide-dialog':
          modal.type === 'file-log' ||
          modal.type === 'blame' ||
          modal.type === 'interactive-rebase' ||
          modal.type === 'process-manager' ||
          modal.type === 'ssh-keys',
      }"
      role="dialog"
    >
      <div class="modal-header">
        <h2>
          <template v-if="modal.type === 'git-flow'">Git Flow</template>
          <template v-else-if="modal.type === 'interactive-rebase'">Interactive Rebase</template>
          <template v-else-if="modal.type === 'reset-commit'">Reset Current Branch</template>
          <template v-else-if="modal.type === 'file-log'">File Log — {{ logFilePath }}</template>
          <template v-else-if="modal.type === 'blame'">Blame / Annotate — {{ blameFilePath }}</template>
          <template v-else-if="modal.type === 'git-lfs'">Git LFS (Large File Storage)</template>
          <template v-else-if="modal.type === 'submodules'">Submodules</template>
          <template v-else-if="modal.type === 'subtree'">Git Subtree</template>
          <template v-else-if="modal.type === 'patch'">Create / Apply Patch</template>
          <template v-else-if="modal.type === 'archive'">Archive Repository</template>
          <template v-else-if="modal.type === 'remotes'">Multi-Remote Manager</template>
          <template v-else-if="modal.type === 'ssh-keys'">SSH Keys &amp; SSH Agent</template>
          <template v-else-if="modal.type === 'process-manager'">Process Manager</template>
          <template v-else-if="modal.type === 'bookmarks'">Bookmark Folders</template>
          <template v-else-if="modal.type === 'custom-actions'">Custom Actions</template>
          <template v-else-if="modal.type === 'mercurial'">Mercurial (Hg Shelve / Graft)</template>
        </h2>
        <button type="button" class="close-x" @click="emit('close')">×</button>
      </div>

      <div v-if="error" class="modal-error">{{ error }}</div>
      <div v-if="infoMsg" class="modal-info">{{ infoMsg }}</div>

      <!-- 1. Git Flow -->
      <div v-if="modal.type === 'git-flow' && flowStatus" class="modal-body">
        <p class="muted-note">
          Branch saat ini: <strong>{{ flowStatus.currentBranch }}</strong> · Status:
          <strong>{{ flowStatus.initialized ? 'Initialized' : 'Not initialized' }}</strong>
        </p>

        <div class="section-box">
          <h4>Repository Git Flow Configuration</h4>
          <div class="two-col-grid">
            <label class="field">
              <span>Production branch (master/main)</span>
              <input v-model="flowMaster" class="gh-input" />
            </label>
            <label class="field">
              <span>Development branch</span>
              <input v-model="flowDevelop" class="gh-input" />
            </label>
            <label class="field">
              <span>Feature prefix</span>
              <input v-model="flowFeatPrefix" class="gh-input" />
            </label>
            <label class="field">
              <span>Release prefix</span>
              <input v-model="flowRelPrefix" class="gh-input" />
            </label>
            <label class="field">
              <span>Hotfix prefix</span>
              <input v-model="flowHotPrefix" class="gh-input" />
            </label>
            <label class="field">
              <span>Version tag prefix</span>
              <input v-model="flowVerPrefix" class="gh-input" />
            </label>
          </div>
          <div class="inline-actions">
            <button type="button" class="gh-btn gh-btn-primary" :disabled="busy" @click="handleInitGitFlow">
              {{ flowStatus.initialized ? 'Save / Re-initialize Git Flow' : 'Initialize Git Flow' }}
            </button>
          </div>
        </div>

        <div v-if="flowStatus.initialized" class="section-box">
          <h4>Start or Finish Flow Branch</h4>
          <div class="two-col-grid">
            <label class="field">
              <span>Flow Type</span>
              <select v-model="flowActionKind" class="gh-select">
                <option value="feature">Feature</option>
                <option value="release">Release</option>
                <option value="hotfix">Hotfix</option>
              </select>
            </label>
            <label class="field">
              <span>Name (or existing branch)</span>
              <input v-model="flowName" class="gh-input" placeholder="e.g. login-ui or 1.2.0" />
            </label>
          </div>
          <div v-if="activeFlowBranches.length > 0" class="quick-pills">
            <span class="muted-note">Active {{ flowActionKind }} branches:</span>
            <button
              v-for="b in activeFlowBranches"
              :key="b.name"
              type="button"
              class="gh-btn"
              @click="flowName = b.name"
            >
              {{ b.name }}
            </button>
          </div>
          <label class="checkbox-row">
            <input v-model="flowDeleteFinish" type="checkbox" />
            <span>Delete branch after finishing</span>
          </label>
          <div class="inline-actions">
            <button type="button" class="gh-btn gh-btn-primary" :disabled="busy || !flowName.trim()" @click="handleFlowStart">
              Start {{ flowActionKind }}
            </button>
            <button type="button" class="gh-btn" :disabled="busy || !flowName.trim()" @click="handleFlowFinish">
              Finish {{ flowActionKind }}
            </button>
          </div>
        </div>
      </div>

      <!-- 2. Interactive Rebase -->
      <div v-else-if="modal.type === 'interactive-rebase'" class="modal-body">
        <div class="path-row">
          <label class="field" style="flex: 1">
            <span>Rebase commits onto base SHA / ref</span>
            <select v-model="rebaseOntoSha" class="gh-select" @change="loadRebaseList">
              <option v-for="c in commits.slice(1, 30)" :key="c.sha" :value="c.sha">
                {{ c.shortSha }} — {{ c.summary }}
              </option>
            </select>
          </label>
          <button type="button" class="gh-btn" style="align-self: flex-end" @click="loadRebaseList">Reload</button>
        </div>

        <div class="rebase-list">
          <div v-if="rebaseItems.length === 0" class="muted-note">No commits in selected range.</div>
          <div v-for="(item, idx) in rebaseItems" :key="item.sha" class="rebase-row">
            <select v-model="item.action" class="gh-select rebase-action-select">
              <option value="pick">pick</option>
              <option value="reword">reword</option>
              <option value="edit">edit</option>
              <option value="squash">squash</option>
              <option value="fixup">fixup</option>
              <option value="drop">drop</option>
            </select>
            <span class="sha-pill">{{ item.shortSha }}</span>
            <div class="rebase-msg-col">
              <div class="rebase-summary">{{ item.summary }}</div>
              <input
                v-if="item.action === 'reword'"
                v-model="item.newMessage"
                class="gh-input"
                placeholder="New commit message"
              />
            </div>
            <div class="rebase-order-btns">
              <button type="button" class="gh-btn" :disabled="idx === 0" @click="moveRebaseItem(idx, -1)">↑</button>
              <button type="button" class="gh-btn" :disabled="idx === rebaseItems.length - 1" @click="moveRebaseItem(idx, 1)">↓</button>
            </div>
          </div>
        </div>
      </div>

      <!-- 3. Reset Commit -->
      <div v-else-if="modal.type === 'reset-commit'" class="modal-body">
        <p>
          Reset current branch <strong>{{ currentBranch }}</strong> to commit
          <strong>{{ modal.sha.slice(0, 7) }}</strong>
          <span v-if="modal.summary"> (“{{ modal.summary }}”)</span>:
        </p>
        <div class="reset-modes">
          <label class="reset-card" :class="{ selected: resetMode === 'soft' }">
            <input v-model="resetMode" type="radio" value="soft" />
            <div>
              <strong>Soft (--soft)</strong>
              <p class="muted-note">Keep all file changes and keep them staged.</p>
            </div>
          </label>
          <label class="reset-card" :class="{ selected: resetMode === 'mixed' }">
            <input v-model="resetMode" type="radio" value="mixed" />
            <div>
              <strong>Mixed (--mixed)</strong>
              <p class="muted-note">Keep modified files in working directory, unstage changes.</p>
            </div>
          </label>
          <label class="reset-card" :class="{ selected: resetMode === 'hard' }">
            <input v-model="resetMode" type="radio" value="hard" />
            <div>
              <strong>Hard (--hard)</strong>
              <p class="muted-note">Discard ALL working tree & staged changes back to this commit.</p>
            </div>
          </label>
        </div>
      </div>

      <!-- 4. File Log -->
      <div v-else-if="modal.type === 'file-log'" class="modal-body file-log-body">
        <div class="path-row">
          <input v-model="logFilePath" class="gh-input" placeholder="Relative file path" @keydown.enter="loadFileLog" />
          <button type="button" class="gh-btn gh-btn-primary" :disabled="busy" @click="loadFileLog">Load</button>
          <button
            type="button"
            class="gh-btn"
            @click="emit('switchModal', { type: 'blame', filePath: logFilePath, rev: selectedFileLogSha ?? undefined })"
          >
            Blame
          </button>
        </div>
        <div class="split-tool-pane">
          <div class="tool-commit-list">
            <div v-if="fileLogCommits.length === 0" class="muted-note" style="padding: 12px">No commits found for this file.</div>
            <button
              v-for="c in fileLogCommits"
              :key="c.sha"
              type="button"
              class="tool-commit-item"
              :class="{ active: selectedFileLogSha === c.sha }"
              @click="selectFileLogCommit(c.sha)"
            >
              <div class="tool-commit-title">{{ c.summary }}</div>
              <div class="tool-commit-meta">
                {{ c.shortSha }} · {{ c.authorName }} · {{ formatRelativeTime(c.timestamp, preferAbsoluteDates) }}
              </div>
            </button>
          </div>
          <div class="tool-diff-pane">
            <div v-if="fileLogDiff?.isTooLarge" class="muted-note" style="padding: 14px">File diff is too large to display cleanly.</div>
            <div v-else-if="fileLogDiff?.isBinary" class="muted-note" style="padding: 14px">Binary file changed in this commit.</div>
            <template v-else-if="fileLogDiff && fileLogDiff.hunks.length > 0">
              <template v-for="(hunk, hi) in fileLogDiff.hunks" :key="hi">
                <div class="diff-hunk-header">{{ hunk.header }}</div>
                <div v-for="(line, li) in hunk.lines" :key="li" class="diff-row" :class="`diff-${line.kind}`">
                  <span class="diff-ln">{{ line.oldLine ?? '' }}</span>
                  <span class="diff-ln">{{ line.newLine ?? '' }}</span>
                  <span class="diff-marker">{{ line.kind === 'add' ? '+' : line.kind === 'delete' ? '-' : ' ' }}</span>
                  <span class="diff-code"><CodeLine :content="line.content" :file-path="fileLogDiff.path" /></span>
                </div>
              </template>
            </template>
            <div v-else-if="selectedFileLogSha && fileLogDiff" class="muted-note" style="padding: 14px">No textual differences in this commit.</div>
            <div v-else class="muted-note" style="padding: 14px">Select a commit to preview file diff.</div>
          </div>
        </div>
      </div>

      <!-- 5. Blame / Annotate -->
      <div v-else-if="modal.type === 'blame'" class="modal-body blame-body">
        <div class="path-row">
          <input v-model="blameFilePath" class="gh-input" placeholder="Relative file path" @keydown.enter="loadBlame" />
          <input v-model="blameRev" class="gh-input" style="max-width: 150px" placeholder="Rev (HEAD)" @keydown.enter="loadBlame" />
          <button type="button" class="gh-btn gh-btn-primary" :disabled="busy" @click="loadBlame">Annotate</button>
          <button type="button" class="gh-btn" @click="emit('switchModal', { type: 'file-log', filePath: blameFilePath })">
            File Log
          </button>
        </div>
        <div class="blame-table-wrap">
          <div v-if="blameLines.length === 0" class="muted-note" style="padding: 14px">No blame lines found.</div>
          <div
            v-for="bl in blameLines"
            :key="bl.lineNumber"
            class="blame-row"
            :title="`${bl.sha} — ${bl.summary}`"
          >
            <span class="blame-sha">{{ bl.shortSha }}</span>
            <span class="blame-author">{{ bl.author }}</span>
            <span class="blame-date">{{ formatRelativeTime(bl.timestamp, preferAbsoluteDates) }}</span>
            <span class="blame-ln">{{ bl.lineNumber }}</span>
            <span class="blame-code"><CodeLine :content="bl.content" :file-path="blameFilePath" /></span>
          </div>
        </div>
      </div>

      <!-- 6. Git LFS -->
      <div v-else-if="modal.type === 'git-lfs'" class="modal-body">
        <div v-if="lfsStatus" class="section-box">
          <div class="status-line">
            <span>Git LFS CLI: <strong>{{ lfsStatus.installed ? lfsStatus.version : 'Not installed' }}</strong></span>
            <button type="button" class="gh-btn" :disabled="busy || !lfsStatus.installed" @click="runLfsCommand('install')">
              Initialize LFS
            </button>
          </div>
          <div class="inline-actions" style="margin-top: 8px">
            <button type="button" class="gh-btn" :disabled="busy || !lfsStatus.installed" @click="runLfsCommand('fetch')">Fetch</button>
            <button type="button" class="gh-btn" :disabled="busy || !lfsStatus.installed" @click="runLfsCommand('pull')">Pull</button>
            <button type="button" class="gh-btn" :disabled="busy || !lfsStatus.installed" @click="runLfsCommand('checkout')">Checkout</button>
            <button type="button" class="gh-btn" :disabled="busy || !lfsStatus.installed" @click="runLfsCommand('prune')">Prune</button>
          </div>
        </div>

        <div class="section-box">
          <h4>Track File Pattern</h4>
          <div class="path-row">
            <input v-model="lfsTrackPattern" class="gh-input" placeholder="e.g. *.psd, *.zip, assets/*.png" />
            <button type="button" class="gh-btn gh-btn-primary" :disabled="busy || !lfsTrackPattern.trim()" @click="runLfsCommand('track', lfsTrackPattern)">
              Track
            </button>
          </div>
          <div v-if="lfsStatus?.trackedPatterns.length" class="list-stack" style="margin-top: 8px">
            <div v-for="pat in lfsStatus.trackedPatterns" :key="pat" class="item-row">
              <code>{{ pat }}</code>
              <button type="button" class="gh-btn" :disabled="busy" @click="runLfsCommand('untrack', pat)">Untrack</button>
            </div>
          </div>
        </div>

        <div v-if="lfsStatus?.files.length" class="section-box">
          <h4>Tracked LFS Files ({{ lfsStatus.files.length }})</h4>
          <div class="list-stack">
            <div v-for="f in lfsStatus.files" :key="f.path" class="item-row">
              <span>{{ f.path }}</span>
              <span class="muted-note">{{ f.pointer ? 'pointer' : 'downloaded' }} · {{ f.oid.slice(0, 8) }}</span>
            </div>
          </div>
        </div>
      </div>

      <!-- 7. Submodules -->
      <div v-else-if="modal.type === 'submodules'" class="modal-body">
        <div class="inline-actions">
          <button type="button" class="gh-btn gh-btn-primary" :disabled="busy" @click="handleUpdateSubmodules">
            Update / Init All (--recursive)
          </button>
        </div>
        <div class="section-box">
          <h4>Existing Submodules ({{ submodules.length }})</h4>
          <div v-if="submodules.length === 0" class="muted-note">No submodules configured.</div>
          <div v-for="sm in submodules" :key="sm.path" class="item-row">
            <div>
              <strong>{{ sm.path }}</strong> <span class="muted-note">({{ sm.sha }} · {{ sm.status }})</span>
              <div class="muted-note">{{ sm.url }}</div>
            </div>
            <button type="button" class="gh-btn gh-btn-danger" :disabled="busy" @click="handleRemoveSubmodule(sm.path)">
              Remove
            </button>
          </div>
        </div>
        <div class="section-box">
          <h4>Add Submodule</h4>
          <div class="two-col-grid">
            <label class="field">
              <span>Repository URL</span>
              <input v-model="subUrl" class="gh-input" placeholder="https://github.com/org/lib.git" />
            </label>
            <label class="field">
              <span>Local relative path</span>
              <input v-model="subPath" class="gh-input" placeholder="vendor/lib" />
            </label>
          </div>
          <div class="inline-actions">
            <button type="button" class="gh-btn gh-btn-primary" :disabled="busy || !subUrl.trim() || !subPath.trim()" @click="handleAddSubmodule">
              Add Submodule
            </button>
          </div>
        </div>
      </div>

      <!-- 8. Subtree -->
      <div v-else-if="modal.type === 'subtree'" class="modal-body">
        <div v-if="subtrees.length > 0" class="section-box">
          <h4>Detected Subtrees</h4>
          <div v-for="st in subtrees" :key="st.prefix" class="item-row">
            <div>
              <strong>{{ st.prefix }}</strong> <span class="muted-note">({{ st.lastSha }})</span>
              <div class="muted-note">{{ st.summary }}</div>
            </div>
            <button type="button" class="gh-btn" @click="subtreePrefix = st.prefix">Use Prefix</button>
          </div>
        </div>
        <div class="section-box">
          <div class="inline-actions">
            <button type="button" class="gh-btn" :class="{ 'gh-btn-primary': subtreeMode === 'add' }" @click="subtreeMode = 'add'">Add</button>
            <button type="button" class="gh-btn" :class="{ 'gh-btn-primary': subtreeMode === 'pull' }" @click="subtreeMode = 'pull'">Pull</button>
            <button type="button" class="gh-btn" :class="{ 'gh-btn-primary': subtreeMode === 'push' }" @click="subtreeMode = 'push'">Push</button>
          </div>
          <div class="two-col-grid" style="margin-top: 8px">
            <label class="field">
              <span>Local folder prefix</span>
              <input v-model="subtreePrefix" class="gh-input" placeholder="packages/shared" />
            </label>
            <label class="field">
              <span>Remote name or repository URL</span>
              <input v-model="subtreeUrl" class="gh-input" placeholder="https://github.com/org/shared.git" />
            </label>
            <label class="field">
              <span>Branch / Tag / Ref</span>
              <input v-model="subtreeRef" class="gh-input" placeholder="main" />
            </label>
          </div>
          <label v-if="subtreeMode !== 'push'" class="checkbox-row">
            <input v-model="subtreeSquash" type="checkbox" />
            <span>Squash subtree history (--squash)</span>
          </label>
          <div class="inline-actions">
            <button
              type="button"
              class="gh-btn gh-btn-primary"
              :disabled="busy || !subtreePrefix.trim() || !subtreeUrl.trim() || !subtreeRef.trim()"
              @click="handleSubtreeSubmit"
            >
              Run Subtree {{ subtreeMode }}
            </button>
          </div>
        </div>
      </div>

      <!-- 9. Patch -->
      <div v-else-if="modal.type === 'patch'" class="modal-body">
        <div class="inline-actions">
          <button type="button" class="gh-btn" :class="{ 'gh-btn-primary': patchTab === 'create' }" @click="patchTab = 'create'">Create Patch</button>
          <button type="button" class="gh-btn" :class="{ 'gh-btn-primary': patchTab === 'apply' }" @click="patchTab = 'apply'">Apply Patch</button>
        </div>

        <template v-if="patchTab === 'create'">
          <label class="field">
            <span>Source</span>
            <select v-model="patchCreateMode" class="gh-select">
              <option value="working">Uncommitted working tree changes (HEAD)</option>
              <option value="commit">Specific commit (format-patch)</option>
              <option value="range">Commit range (e.g. main..HEAD)</option>
            </select>
          </label>
          <label v-if="patchCreateMode !== 'working'" class="field">
            <span>Commit SHA or Range</span>
            <input v-model="patchRefSpec" class="gh-input" placeholder="SHA or base..head" />
          </label>
          <label class="field">
            <span>Save patch to</span>
            <div class="path-row">
              <input v-model="patchOutPath" class="gh-input" placeholder="/path/to/changes.patch" />
              <button type="button" class="gh-btn" @click="browseSavePatch">Browse…</button>
            </div>
          </label>
        </template>

        <template v-else>
          <label class="field">
            <span>Patch file</span>
            <div class="path-row">
              <input v-model="patchInPath" class="gh-input" placeholder="/path/to/changes.patch" />
              <button type="button" class="gh-btn" @click="browseOpenPatch">Browse…</button>
            </div>
          </label>
          <label class="field">
            <span>Apply method</span>
            <select v-model="patchApplyMode" class="gh-select">
              <option value="apply">Apply to working tree (git apply)</option>
              <option value="3way">3-way merge apply (git apply --3way)</option>
              <option value="am">Apply mailbox commits (git am --3way)</option>
            </select>
          </label>
          <div class="inline-actions">
            <button type="button" class="gh-btn" :disabled="busy || !patchInPath.trim()" @click="handleCheckPatch">
              Dry-Run Check
            </button>
          </div>
          <pre v-if="patchCheckPreview" class="patch-preview">{{ patchCheckPreview }}</pre>
        </template>
      </div>

      <!-- 10. Archive -->
      <div v-else-if="modal.type === 'archive'" class="modal-body">
        <label class="field">
          <span>Branch, tag, or commit to archive</span>
          <input v-model="archiveRef" class="gh-input" placeholder="HEAD or branch/tag/SHA" />
        </label>
        <label class="field">
          <span>Archive format</span>
          <select v-model="archiveFormat" class="gh-select">
            <option value="zip">ZIP (.zip)</option>
            <option value="tar.gz">Tar Gzip (.tar.gz)</option>
          </select>
        </label>
        <label class="field">
          <span>Save archive as</span>
          <div class="path-row">
            <input v-model="archiveOutPath" class="gh-input" placeholder="/path/to/archive.zip" />
            <button type="button" class="gh-btn" @click="browseArchiveDest">Browse…</button>
          </div>
        </label>
      </div>

      <!-- 11. Multi-Remote Manager -->
      <div v-else-if="modal.type === 'remotes'" class="modal-body">
        <div class="section-box">
          <h4>Configured Remotes</h4>
          <div v-if="remotesList.length === 0" class="muted-note">No remotes configured yet.</div>
          <div v-for="rem in remotesList" :key="rem.name" class="remote-card">
            <div class="remote-card-head">
              <strong>{{ rem.name }}</strong>
              <div class="inline-actions">
                <button type="button" class="gh-btn" :disabled="busy" @click="handleFetchRemote(rem.name)">Fetch</button>
                <button type="button" class="gh-btn" :disabled="busy" @click="handleRemoveRemote(rem.name)">Remove</button>
              </div>
            </div>
            <div class="path-row">
              <input v-model="rem.fetchUrl" class="gh-input" />
              <button type="button" class="gh-btn" :disabled="busy" @click="handleUpdateRemoteUrl(rem.name, rem.fetchUrl)">Update URL</button>
            </div>
          </div>
        </div>
        <div class="section-box">
          <h4>Add Remote</h4>
          <div class="two-col-grid">
            <label class="field">
              <span>Remote Name</span>
              <input v-model="newRemoteName" class="gh-input" placeholder="upstream" />
            </label>
            <label class="field">
              <span>URL</span>
              <input v-model="newRemoteUrl" class="gh-input" placeholder="https://github.com/org/repo.git" />
            </label>
          </div>
          <div class="inline-actions">
            <button type="button" class="gh-btn gh-btn-primary" :disabled="busy || !newRemoteName.trim() || !newRemoteUrl.trim()" @click="handleAddRemote">
              Add Remote
            </button>
          </div>
        </div>
      </div>

      <!-- 12. SSH Keys & SSH Agent -->
      <div v-else-if="modal.type === 'ssh-keys'" class="modal-body">
        <div class="section-box">
          <h4>SSH Agent Status</h4>
          <p class="muted-note">
            Agent running: <strong>{{ sshAgentStatus.running ? 'Yes' : 'Not detected (SSH_AUTH_SOCK missing)' }}</strong>
            · Loaded keys: <strong>{{ sshAgentStatus.loadedKeys.length }}</strong>
          </p>
          <div v-for="lk in sshAgentStatus.loadedKeys" :key="lk" class="muted-note" style="font-family: var(--font-family-monospace)">
            {{ lk }}
          </div>
        </div>

        <div class="section-box">
          <h4>Local Keys (~/.ssh)</h4>
          <div v-if="sshKeys.length === 0" class="muted-note">No public SSH keys found in ~/.ssh.</div>
          <div v-for="k in sshKeys" :key="k.name" class="remote-card">
            <div class="remote-card-head">
              <strong>{{ k.name }}</strong>
              <div class="inline-actions">
                <button type="button" class="gh-btn" @click="copyPublicKey(k.publicKey)">Copy Public Key</button>
                <button v-if="k.hasPrivate" type="button" class="gh-btn gh-btn-primary" :disabled="busy" @click="handleAddSshToAgent(k.path)">
                  Add to Agent
                </button>
              </div>
            </div>
            <div class="muted-note" style="word-break: break-all; font-family: var(--font-family-monospace)">{{ k.publicKey }}</div>
          </div>
        </div>

        <div class="section-box">
          <h4>Generate New SSH Key</h4>
          <div class="two-col-grid">
            <label class="field">
              <span>Key filename</span>
              <input v-model="newSshKeyName" class="gh-input" placeholder="id_ed25519_work" />
            </label>
            <label class="field">
              <span>Algorithm</span>
              <select v-model="newSshKeyType" class="gh-select">
                <option value="ed25519">Ed25519 (Recommended)</option>
                <option value="rsa">RSA 4096</option>
              </select>
            </label>
          </div>
          <label class="field">
            <span>Comment (e.g. email)</span>
            <input v-model="newSshKeyComment" class="gh-input" placeholder="you@example.com" />
          </label>
          <div class="inline-actions">
            <button type="button" class="gh-btn gh-btn-primary" :disabled="busy || !newSshKeyName.trim()" @click="handleGenerateSshKey">
              Generate Key Pair
            </button>
          </div>
        </div>
      </div>

      <!-- 13. Process Manager -->
      <div v-else-if="modal.type === 'process-manager'" class="modal-body">
        <div class="inline-actions">
          <button type="button" class="gh-btn" @click="loadProcessLogs">Refresh</button>
          <button type="button" class="gh-btn" @click="handleClearProcessLogs">Clear Logs</button>
        </div>
        <div v-if="processLogs.length === 0" class="muted-note">No commands recorded in this session yet.</div>
        <div v-for="entry in processLogs" :key="entry.id" class="remote-card">
          <div class="remote-card-head">
            <strong style="font-family: var(--font-family-monospace)">{{ entry.command }} {{ entry.args.join(' ') }}</strong>
            <span class="muted-note">
              {{ entry.status.toUpperCase() }} (exit {{ entry.exitCode ?? '-' }})
            </span>
          </div>
          <div class="muted-note">{{ entry.cwd || 'global' }}</div>
          <pre v-if="entry.output" class="proc-output">{{ entry.output }}</pre>
        </div>
      </div>

      <!-- 14. Bookmark Folders -->
      <div v-else-if="modal.type === 'bookmarks'" class="modal-body">
        <div class="section-box">
          <h4>Create Bookmark Folder</h4>
          <div class="path-row">
            <input v-model="newFolderName" class="gh-input" placeholder="Work / Client / Open Source" />
            <button
              type="button"
              class="gh-btn gh-btn-primary"
              :disabled="!newFolderName.trim()"
              @click="emit('createFolder', newFolderName); newFolderName = ''"
            >
              Create Folder
            </button>
          </div>
          <div v-if="(bookmarkFolders ?? []).length > 0" class="quick-pills" style="margin-top: 6px">
            <span v-for="f in bookmarkFolders" :key="f" class="folder-chip">
              📁 {{ f }}
              <button type="button" class="chip-del" @click="emit('deleteFolder', f)">×</button>
            </span>
          </div>
        </div>

        <div class="section-box">
          <h4>Assign Repositories to Folders</h4>
          <div v-if="(repositories ?? []).length === 0" class="muted-note">No repositories added yet.</div>
          <div v-for="r in repositories ?? []" :key="r.id" class="remote-card-head" style="padding: 4px 0">
            <span>{{ r.alias || r.name }}</span>
            <select
              class="gh-select"
              style="width: 200px"
              :value="r.bookmarkFolder || ''"
              @change="emit('assignFolder', r.id, ($event.target as HTMLSelectElement).value || null)"
            >
              <option value="">Ungrouped</option>
              <option v-for="f in bookmarkFolders ?? []" :key="f" :value="f">{{ f }}</option>
            </select>
          </div>
        </div>
      </div>

      <!-- 15. Custom Actions Runner -->
      <div v-else-if="modal.type === 'custom-actions'" class="modal-body">
        <div class="inline-actions" style="justify-content: space-between">
          <span class="muted-note">Run configured scripts on <strong>{{ selectedRepository?.name }}</strong></span>
          <button type="button" class="gh-btn" @click="emit('openPreferencesTab', 'custom-actions')">
            Configure Custom Actions…
          </button>
        </div>
        <div v-if="(customActions ?? []).length === 0" class="muted-note">
          No custom actions defined yet. Click “Configure Custom Actions…” to add your own scripts.
        </div>
        <div v-for="act in customActions ?? []" :key="act.id" class="remote-card">
          <div class="remote-card-head">
            <div>
              <strong>{{ act.name }}</strong>
              <div class="muted-note">{{ act.command }} {{ act.args }}</div>
            </div>
            <button type="button" class="gh-btn gh-btn-primary" :disabled="busy" @click="handleRunCustomAction(act)">
              Run
            </button>
          </div>
        </div>
        <pre v-if="customActionOutput" class="proc-output">{{ customActionOutput }}</pre>
      </div>

      <!-- 16. Mercurial (Hg Shelve / Graft) -->
      <div v-else-if="modal.type === 'mercurial'" class="modal-body">
        <p class="muted-note">
          Mercurial CLI: <strong>{{ hgVersion || 'Not installed (install hg package to use Mercurial features)' }}</strong>
          · Repo mode: <strong>{{ selectedRepository?.vcs === 'hg' ? 'Mercurial (.hg)' : 'Git' }}</strong>
        </p>

        <div v-if="hgVersion" class="section-box">
          <h4>Shelve (Hg Stash)</h4>
          <div class="path-row">
            <input v-model="hgShelveName" class="gh-input" placeholder="Shelve name (optional)" />
            <button type="button" class="gh-btn gh-btn-primary" :disabled="busy || selectedRepository?.vcs !== 'hg'" @click="handleHgShelve">
              Shelve Changes
            </button>
          </div>
          <div v-if="hgShelves.length === 0" class="muted-note">No shelves found.</div>
          <div v-for="sh in hgShelves" :key="sh.name" class="remote-card-head">
            <span><strong>{{ sh.name }}</strong> — {{ sh.summary }}</span>
            <div class="inline-actions">
              <button type="button" class="gh-btn" :disabled="busy" @click="handleHgUnshelve(sh.name, false)">Unshelve</button>
              <button type="button" class="gh-btn" :disabled="busy" @click="handleHgUnshelve(sh.name, true)">Unshelve (--keep)</button>
              <button type="button" class="gh-btn" :disabled="busy" @click="handleHgDeleteShelve(sh.name)">Delete</button>
            </div>
          </div>
        </div>

        <div v-if="hgVersion" class="section-box">
          <h4>Graft &amp; Strip Changesets</h4>
          <div class="two-col-grid">
            <div class="path-row">
              <input v-model="hgGraftRev" class="gh-input" placeholder="Revision for Graft (cherry-pick)" />
              <button type="button" class="gh-btn" :disabled="busy || !hgGraftRev.trim() || selectedRepository?.vcs !== 'hg'" @click="handleHgGraft">
                Graft
              </button>
            </div>
            <div class="path-row">
              <input v-model="hgStripRev" class="gh-input" placeholder="Revision for Strip" />
              <button type="button" class="gh-btn" :disabled="busy || !hgStripRev.trim() || selectedRepository?.vcs !== 'hg'" @click="handleHgStrip">
                Strip
              </button>
            </div>
          </div>
        </div>
        <pre v-if="hgOutput" class="proc-output">{{ hgOutput }}</pre>
      </div>

      <div class="modal-footer">
        <button type="button" class="gh-btn" @click="emit('close')">Close</button>
        <button
          v-if="modal.type === 'interactive-rebase'"
          type="button"
          class="gh-btn gh-btn-primary"
          :disabled="busy || rebaseItems.length === 0"
          @click="handleRunInteractiveRebase"
        >
          {{ busy ? 'Rebasing…' : 'Start Rebase' }}
        </button>
        <button
          v-else-if="modal.type === 'reset-commit'"
          type="button"
          class="gh-btn gh-btn-danger"
          :disabled="busy"
          @click="handleResetCommit"
        >
          {{ busy ? 'Resetting…' : `Reset (${resetMode})` }}
        </button>
        <button
          v-else-if="modal.type === 'patch' && patchTab === 'create'"
          type="button"
          class="gh-btn gh-btn-primary"
          :disabled="busy || !patchOutPath.trim()"
          @click="handleCreatePatch"
        >
          Create Patch
        </button>
        <button
          v-else-if="modal.type === 'patch' && patchTab === 'apply'"
          type="button"
          class="gh-btn gh-btn-primary"
          :disabled="busy || !patchInPath.trim()"
          @click="handleApplyPatch"
        >
          Apply Patch
        </button>
        <button
          v-else-if="modal.type === 'archive'"
          type="button"
          class="gh-btn gh-btn-primary"
          :disabled="busy || !archiveOutPath.trim()"
          @click="handleArchive"
        >
          {{ busy ? 'Archiving…' : 'Export Archive' }}
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.modal-backdrop {
  position: fixed;
  inset: 0;
  background-color: var(--overlay-background-color);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 82;
}

.tool-dialog {
  width: 600px;
  max-width: 94vw;
  max-height: 88vh;
  background-color: var(--box-background-color);
  border: 1px solid var(--box-border-color);
  border-radius: 8px;
  box-shadow: var(--base-box-shadow);
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.tool-dialog.wide-dialog {
  width: 900px;
  height: 640px;
}

.modal-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 12px 16px;
  border-bottom: 1px solid var(--box-border-color);
}

.modal-header h2 {
  margin: 0;
  font-size: 14px;
  font-weight: 600;
}

.close-x {
  background: transparent;
  border: none;
  font-size: 20px;
  color: var(--text-secondary-color);
  cursor: pointer;
}

.modal-error {
  padding: 8px 16px;
  background-color: var(--form-error-background);
  color: var(--form-error-text-color);
}

.modal-info {
  padding: 8px 16px;
  background-color: var(--diff-add-background-color);
  color: var(--text-color);
}

.modal-body {
  padding: 16px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 12px;
  flex: 1;
  min-height: 0;
}

.modal-footer {
  padding: 10px 16px;
  border-top: 1px solid var(--box-border-color);
  background-color: var(--box-alt-background-color);
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}

.section-box {
  border: 1px solid var(--box-border-color);
  border-radius: 6px;
  padding: 12px;
  background-color: var(--box-alt-background-color);
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.section-box h4 {
  margin: 0;
  font-size: 12px;
  font-weight: 600;
}

.two-col-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.field span {
  font-size: 11px;
  font-weight: 600;
}

.remote-card {
  border: 1px solid var(--box-border-color);
  border-radius: 6px;
  padding: 8px 10px;
  background-color: var(--box-background-color);
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.remote-card-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.proc-output {
  margin: 4px 0 0 0;
  padding: 8px;
  border-radius: 4px;
  background-color: var(--box-alt-background-color);
  border: 1px solid var(--box-border-color);
  font-family: var(--font-family-monospace);
  font-size: 11px;
  max-height: 160px;
  overflow: auto;
  white-space: pre-wrap;
}

.folder-chip {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 3px 8px;
  border-radius: 12px;
  border: 1px solid var(--box-border-color);
  background-color: var(--box-background-color);
  font-size: 11px;
}

.chip-del {
  background: transparent;
  border: none;
  color: var(--text-secondary-color);
  cursor: pointer;
  padding: 0 2px;
}

.path-row {
  display: flex;
  gap: 6px;
  align-items: center;
}

.path-row .gh-input {
  flex: 1;
}

.inline-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  align-items: center;
}

.quick-pills {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  align-items: center;
}

.status-line,
.item-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 6px 8px;
  border: 1px solid var(--box-border-color);
  border-radius: 6px;
  background-color: var(--box-background-color);
}

.list-stack {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.rebase-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
  overflow-y: auto;
  flex: 1;
}

.rebase-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 8px;
  border: 1px solid var(--box-border-color);
  border-radius: 6px;
  background-color: var(--box-alt-background-color);
}

.rebase-action-select {
  width: 96px;
  flex-shrink: 0;
}

.sha-pill {
  font-family: var(--font-family-monospace);
  font-size: 11px;
  padding: 2px 6px;
  border-radius: 4px;
  background-color: var(--box-background-color);
  border: 1px solid var(--box-border-color);
}

.rebase-msg-col {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.rebase-summary {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.rebase-order-btns {
  display: flex;
  gap: 4px;
}

.reset-modes {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.reset-card {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 10px 12px;
  border: 1px solid var(--box-border-color);
  border-radius: 6px;
  background-color: var(--box-alt-background-color);
  cursor: pointer;
}

.reset-card.selected {
  border-color: var(--focus-color);
  box-shadow: 0 0 0 1px var(--focus-color);
}

.split-tool-pane {
  display: flex;
  flex: 1;
  min-height: 0;
  border: 1px solid var(--box-border-color);
  border-radius: 6px;
  overflow: hidden;
}

.tool-commit-list {
  width: 280px;
  border-right: 1px solid var(--box-border-color);
  overflow-y: auto;
  display: flex;
  flex-direction: column;
}

.tool-commit-item {
  text-align: left;
  background: transparent;
  border: none;
  border-bottom: 1px solid var(--box-border-color);
  padding: 8px 10px;
  cursor: pointer;
  color: var(--text-color);
}

.tool-commit-item.active {
  background-color: var(--box-selected-active-background-color);
  color: var(--box-selected-active-text-color);
}

.tool-commit-title {
  font-weight: 600;
  font-size: 12px;
  margin-bottom: 2px;
}

.tool-commit-meta {
  font-size: 11px;
  opacity: 0.8;
}

.tool-diff-pane {
  flex: 1;
  overflow: auto;
  font-family: var(--font-family-monospace);
  font-size: 12px;
}

.blame-table-wrap {
  flex: 1;
  overflow: auto;
  border: 1px solid var(--box-border-color);
  border-radius: 6px;
  font-family: var(--font-family-monospace);
  font-size: 12px;
}

.blame-row {
  display: grid;
  grid-template-columns: 64px 120px 96px 46px 1fr;
  gap: 8px;
  padding: 2px 8px;
  border-bottom: 1px solid var(--box-border-color);
  align-items: baseline;
}

.blame-sha {
  color: var(--link-button-color);
  font-weight: 600;
}

.blame-author,
.blame-date {
  color: var(--text-secondary-color);
  font-family: var(--font-family-sans-serif);
  font-size: 11px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.blame-ln {
  text-align: right;
  color: var(--diff-line-number-color);
}

.blame-code {
  white-space: pre;
}

.diff-hunk-header {
  padding: 3px 10px;
  background-color: var(--diff-hunk-background-color);
  color: var(--diff-hunk-text-color);
}

.diff-row {
  display: flex;
  padding: 0 8px;
}

.diff-add {
  background-color: var(--diff-add-background-color);
}

.diff-delete {
  background-color: var(--diff-delete-background-color);
}

.diff-ln {
  width: 42px;
  text-align: right;
  padding-right: 6px;
  color: var(--diff-line-number-color);
  flex-shrink: 0;
}

.diff-marker {
  width: 14px;
  flex-shrink: 0;
}

.diff-code {
  white-space: pre;
}

.patch-preview {
  margin: 0;
  padding: 10px;
  border-radius: 6px;
  border: 1px solid var(--box-border-color);
  background-color: var(--box-alt-background-color);
  font-family: var(--font-family-monospace);
  font-size: 11px;
  max-height: 160px;
  overflow: auto;
}

.checkbox-row {
  display: flex;
  align-items: center;
  gap: 8px;
  cursor: pointer;
}

.muted-note {
  margin: 0;
  color: var(--text-secondary-color);
  font-size: 11px;
}
</style>
