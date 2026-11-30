import { computed, readonly, ref, shallowRef } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { parseGitHubOwnerRepo } from '../utils/format'
import type {
  Account,
  BranchInfo,
  ChangedFile,
  CommitFileChange,
  CommitInfo,
  FileDiff,
  GitHubPullRequest,
  RepoStatus,
  RepositoryEntry,
  StashInfo,
} from '../types/desktop'

export function useRepository() {
  const status = ref<RepoStatus | null>(null)
  const branches = ref<BranchInfo[]>([])
  const commits = ref<CommitInfo[]>([])
  const stashes = ref<StashInfo[]>([])
  const pullRequests = ref<GitHubPullRequest[]>([])

  const activeTab = shallowRef<'changes' | 'history'>('changes')
  const showStashedChanges = shallowRef(false)
  const selectedStashIndex = shallowRef<number>(0)
  const selectedStashFile = shallowRef<string | null>(null)
  const stashFileDiff = ref<FileDiff | null>(null)

  const selectedChangedFiles = ref<string[]>([])
  const activeChangedFile = shallowRef<string | null>(null)
  const checkedChangedFiles = ref<Record<string, boolean>>({})
  const changesFilterText = shallowRef('')

  const selectedCommitSha = shallowRef<string | null>(null)
  const commitFiles = ref<CommitFileChange[]>([])
  const selectedCommitFile = shallowRef<string | null>(null)
  const compareBranch = shallowRef<string | null>(null)

  const currentDiff = ref<FileDiff | null>(null)
  const loadingRepo = shallowRef(false)
  const syncingAction = shallowRef<string | null>(null)
  const lastError = shallowRef<string | null>(null)
  const undoableCommit = ref<{ summary: string; description: string; sha: string } | null>(null)

  const selectedCommit = computed(
    () => commits.value.find(c => c.sha === selectedCommitSha.value) ?? null
  )

  const activeStash = computed(
    () => stashes.value[selectedStashIndex.value] ?? stashes.value[0] ?? null
  )

  const filteredChanges = computed(() => {
    const q = changesFilterText.value.trim().toLowerCase()
    const list = status.value?.changes ?? []
    if (!q) return list
    return list.filter(f => f.path.toLowerCase().includes(q))
  })

  const checkedFilePaths = computed(() => {
    const list = status.value?.changes ?? []
    return list.filter(f => checkedChangedFiles.value[f.path] !== false).map(f => f.path)
  })

  async function refreshAll(
    repo: RepositoryEntry | null,
    account: Account | null,
    ignoreWhitespace: boolean
  ) {
    if (!repo) {
      status.value = null
      branches.value = []
      commits.value = []
      stashes.value = []
      pullRequests.value = []
      currentDiff.value = null
      return
    }

    loadingRepo.value = true
    lastError.value = null
    try {
      const [repoStatus, branchList, commitList, stashList] = await Promise.all([
        invoke<RepoStatus>('get_repo_status', { path: repo.path }),
        invoke<BranchInfo[]>('list_branches', { path: repo.path }),
        invoke<CommitInfo[]>('get_commit_history', {
          path: repo.path,
          limit: 120,
          branchRef: compareBranch.value ? `${compareBranch.value}..HEAD` : null,
        }),
        invoke<StashInfo[]>('list_stashes', { path: repo.path }),
      ])

      status.value = repoStatus
      branches.value = branchList
      commits.value = commitList
      stashes.value = stashList

      // Preserve check states for existing files, default new files to checked
      const nextChecked: Record<string, boolean> = {}
      for (const f of repoStatus.changes) {
        nextChecked[f.path] = checkedChangedFiles.value[f.path] ?? true
      }
      checkedChangedFiles.value = nextChecked

      if (repoStatus.changes.length > 0) {
        const stillExists = repoStatus.changes.some(c => c.path === activeChangedFile.value)
        const target = stillExists ? activeChangedFile.value! : repoStatus.changes[0].path
        activeChangedFile.value = target
        selectedChangedFiles.value = [target]
        const fileObj = repoStatus.changes.find(c => c.path === target)!
        await loadChangedFileDiff(repo.path, fileObj, ignoreWhitespace)
      } else {
        activeChangedFile.value = null
        selectedChangedFiles.value = []
        if (activeTab.value === 'changes') {
          currentDiff.value = null
        }
      }

      if (commitList.length > 0) {
        const commitStillExists = commitList.some(c => c.sha === selectedCommitSha.value)
        const targetSha = commitStillExists ? selectedCommitSha.value! : commitList[0].sha
        await selectCommit(repo.path, targetSha, ignoreWhitespace)
      } else {
        selectedCommitSha.value = null
        commitFiles.value = []
      }

      const gh = parseGitHubOwnerRepo(repoStatus.remoteUrl)
      if (gh) {
        const apiBase = account ? account.endpoint : 'https://api.github.com'
        invoke<GitHubPullRequest[]>('fetch_pull_requests', {
          endpoint: apiBase,
          token: account?.token ?? null,
          owner: gh.owner,
          repo: gh.repo,
        })
          .then(prs => {
            pullRequests.value = prs
          })
          .catch(() => {
            pullRequests.value = []
          })
      } else {
        pullRequests.value = []
      }
    } catch (e) {
      lastError.value = String(e)
    } finally {
      loadingRepo.value = false
    }
  }

  async function loadChangedFileDiff(repoPath: string, file: ChangedFile, ignoreWhitespace: boolean) {
    try {
      currentDiff.value = await invoke<FileDiff>('get_file_diff', {
        path: repoPath,
        filePath: file.path,
        status: file.status,
        staged: file.staged && !file.unstaged,
        ignoreWhitespace,
      })
    } catch (e) {
      lastError.value = String(e)
    }
  }

  async function selectChangedFile(repoPath: string, file: ChangedFile, ignoreWhitespace: boolean) {
    showStashedChanges.value = false
    activeChangedFile.value = file.path
    selectedChangedFiles.value = [file.path]
    await loadChangedFileDiff(repoPath, file, ignoreWhitespace)
  }

  async function selectCommit(repoPath: string, sha: string, ignoreWhitespace: boolean) {
    selectedCommitSha.value = sha
    try {
      const files = await invoke<CommitFileChange[]>('get_commit_files', { path: repoPath, sha })
      commitFiles.value = files
      if (files.length > 0) {
        selectedCommitFile.value = files[0].path
        await loadCommitFileDiff(repoPath, sha, files[0].path, ignoreWhitespace)
      } else {
        selectedCommitFile.value = null
        if (activeTab.value === 'history') currentDiff.value = null
      }
    } catch (e) {
      lastError.value = String(e)
    }
  }

  async function loadCommitFileDiff(
    repoPath: string,
    sha: string,
    filePath: string,
    ignoreWhitespace: boolean
  ) {
    selectedCommitFile.value = filePath
    try {
      currentDiff.value = await invoke<FileDiff>('get_commit_file_diff', {
        path: repoPath,
        sha,
        filePath,
        ignoreWhitespace,
      })
    } catch (e) {
      lastError.value = String(e)
    }
  }

  async function loadStashDiff(repoPath: string, stashName: string, filePath: string) {
    selectedStashFile.value = filePath
    try {
      stashFileDiff.value = await invoke<FileDiff>('get_stash_file_diff', {
        path: repoPath,
        stashRef: stashName,
        filePath,
      })
    } catch (e) {
      lastError.value = String(e)
    }
  }

  function setFileChecked(path: string, checked: boolean) {
    checkedChangedFiles.value = { ...checkedChangedFiles.value, [path]: checked }
  }

  function toggleAllFilesChecked(checked: boolean) {
    const next: Record<string, boolean> = {}
    for (const f of status.value?.changes ?? []) {
      next[f.path] = checked
    }
    checkedChangedFiles.value = next
  }

  return {
    status: readonly(status),
    branches: readonly(branches),
    commits: readonly(commits),
    stashes: readonly(stashes),
    pullRequests: readonly(pullRequests),
    activeTab,
    showStashedChanges,
    selectedStashIndex,
    selectedStashFile,
    stashFileDiff: readonly(stashFileDiff),
    selectedChangedFiles: readonly(selectedChangedFiles),
    activeChangedFile: readonly(activeChangedFile),
    checkedChangedFiles: readonly(checkedChangedFiles),
    changesFilterText,
    selectedCommitSha: readonly(selectedCommitSha),
    selectedCommit,
    commitFiles: readonly(commitFiles),
    selectedCommitFile: readonly(selectedCommitFile),
    compareBranch,
    currentDiff: readonly(currentDiff),
    loadingRepo: readonly(loadingRepo),
    syncingAction,
    lastError,
    undoableCommit,
    activeStash,
    filteredChanges,
    checkedFilePaths,
    refreshAll,
    selectChangedFile,
    selectCommit,
    loadCommitFileDiff,
    loadStashDiff,
    setFileChecked,
    toggleAllFilesChecked,
  }
}
