import { computed, readonly, ref, shallowRef } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { parseHostRemoteUrl, resolveAccountGitCreds } from '../utils/format'
import type {
  Account,
  BranchInfo,
  ChangedFile,
  CommitFileChange,
  CommitInfo,
  FileConflictsData,
  FileDiff,
  GitHubPullRequest,
  RepoStatus,
  RepoWatchFingerprint,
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
  const activeDiffStaged = shallowRef(false)
  const checkedChangedFiles = ref<Record<string, boolean>>({})
  const changesFilterText = shallowRef('')

  const selectedCommitSha = shallowRef<string | null>(null)
  const commitFiles = ref<CommitFileChange[]>([])
  const selectedCommitFile = shallowRef<string | null>(null)
  const compareBranch = shallowRef<string | null>(null)

  const currentDiff = ref<FileDiff | null>(null)
  const fileConflicts = ref<FileConflictsData | null>(null)
  const loadingRepo = shallowRef(false)
  const syncingAction = shallowRef<string | null>(null)
  const lastError = shallowRef<string | null>(null)
  const undoableCommit = ref<{ summary: string; description: string; sha: string } | null>(null)

  let refreshSeq = 0
  let diffSeq = 0
  let commitSeq = 0
  let stashSeq = 0
  let lastRepoPath: string | null = null
  let lastRepoVcs: 'git' | 'hg' = 'git'
  let lastFingerprint: string | null = null
  let lastActiveFileStamp: string | null = null
  let checkingUpdates = false
  let fetchingRemote = false
  const lastRemoteFetchAt = new Map<string, number>()

  function markRemoteFetched(repoPath: string) {
    lastRemoteFetchAt.set(repoPath, Date.now())
  }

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
    ignoreWhitespace: boolean,
    quiet = false
  ) {
    const reqId = ++refreshSeq
    if (!repo) {
      lastRepoPath = null
      lastRepoVcs = 'git'
      lastFingerprint = null
      lastActiveFileStamp = null
      status.value = null
      branches.value = []
      commits.value = []
      stashes.value = []
      pullRequests.value = []
      currentDiff.value = null
      return
    }

    if (lastRepoPath !== repo.path) {
      lastRepoPath = repo.path
      lastFingerprint = null
      lastActiveFileStamp = null
    }
    lastRepoVcs = repo.vcs === 'hg' ? 'hg' : 'git'

    if (!quiet) {
      loadingRepo.value = true
    }
    lastError.value = null
    try {
      let repoStatus: RepoStatus
      let branchList: BranchInfo[]
      let commitList: CommitInfo[]
      let stashList: StashInfo[]
      if (repo.vcs === 'hg') {
        const [hgSt, hgBranches, hgCommits] = await Promise.all([
          invoke<RepoStatus>('hg_get_status', { path: repo.path }),
          invoke<BranchInfo[]>('hg_list_branches', { path: repo.path }).catch(() => branches.value),
          invoke<CommitInfo[]>('hg_log', { path: repo.path, limit: 120 }),
        ])
        repoStatus = hgSt
        branchList = hgBranches
        commitList = hgCommits
        stashList = []
      } else {
        ;[repoStatus, branchList, commitList, stashList] = await Promise.all([
          invoke<RepoStatus>('get_repo_status', { path: repo.path }),
          invoke<BranchInfo[]>('list_branches', { path: repo.path }).catch(() => branches.value),
          invoke<CommitInfo[]>('get_commit_history', {
            path: repo.path,
            limit: 120,
            branchRef: compareBranch.value ? `${compareBranch.value}..HEAD` : null,
          }).catch(() => []),
          invoke<StashInfo[]>('list_stashes', { path: repo.path }).catch(() => []),
        ])
      }

      if (reqId !== refreshSeq) return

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

      let targetChangedFile: ChangedFile | null = null
      if (repoStatus.changes.length > 0) {
        const stillExists = repoStatus.changes.some(c => c.path === activeChangedFile.value)
        const target = stillExists ? activeChangedFile.value! : repoStatus.changes[0].path
        activeChangedFile.value = target
        selectedChangedFiles.value = [target]
        targetChangedFile = repoStatus.changes.find(c => c.path === target) ?? null
      } else {
        activeChangedFile.value = null
        selectedChangedFiles.value = []
        if (activeTab.value === 'changes') {
          currentDiff.value = null
          fileConflicts.value = null
        }
      }

      let targetCommitSha: string | null = null
      if (commitList.length > 0) {
        const commitStillExists = commitList.some(c => c.sha === selectedCommitSha.value)
        targetCommitSha = commitStillExists ? selectedCommitSha.value! : commitList[0].sha
        selectedCommitSha.value = targetCommitSha
      } else {
        selectedCommitSha.value = null
        commitFiles.value = []
        if (activeTab.value === 'history') {
          currentDiff.value = null
        }
      }

      if (!quiet) {
        loadingRepo.value = false
      }

      if (activeTab.value === 'changes' && targetChangedFile) {
        const useStaged =
          activeDiffStaged.value && targetChangedFile.staged
            ? true
            : (targetChangedFile.staged && !targetChangedFile.unstaged)
        activeDiffStaged.value = useStaged
        void loadChangedFileDiff(repo.path, targetChangedFile, ignoreWhitespace, useStaged)
      } else if (activeTab.value === 'history' && targetCommitSha) {
        void selectCommit(repo.path, targetCommitSha, ignoreWhitespace)
      }

      if (repo.vcs === 'hg') return

      void invoke<RepoWatchFingerprint>('check_repo_fingerprint', {
        path: repo.path,
        lastFingerprint: null,
        activeFile: targetChangedFile?.path ?? null,
        lastActiveFileStamp: null,
      })
        .then(fp => {
          if (reqId === refreshSeq && lastRepoPath === repo.path) {
            lastFingerprint = fp.fingerprint
            lastActiveFileStamp = fp.activeFileStamp
          }
        })
        .catch(() => {})

      if (!quiet) {
        const parsedRemote = parseHostRemoteUrl(repoStatus.remoteUrl)
        if (parsedRemote) {
          invoke<GitHubPullRequest[]>('fetch_host_pull_requests', {
            account,
            remoteUrl: repoStatus.remoteUrl,
          })
            .then(prs => {
              if (reqId === refreshSeq) pullRequests.value = prs
            })
            .catch(() => {
              if (reqId === refreshSeq) pullRequests.value = []
            })
        } else {
          pullRequests.value = []
        }
      }
    } catch (e) {
      if (reqId === refreshSeq && !quiet) {
        lastError.value = String(e)
      }
    } finally {
      if (reqId === refreshSeq && !quiet) {
        loadingRepo.value = false
      }
    }
  }

  async function fetchRemoteQuiet(
    repo: RepositoryEntry | null,
    account: Account | null,
    minIntervalMs = 15000
  ): Promise<boolean> {
    if (!repo || repo.vcs === 'hg' || syncingAction.value || fetchingRemote) {
      return false
    }
    const remoteUrl = repo.remoteUrl || status.value?.remoteUrl || ''
    if (!remoteUrl.trim()) {
      return false
    }
    const now = Date.now()
    const prevFetch = lastRemoteFetchAt.get(repo.path) ?? 0
    if (now - prevFetch < minIntervalMs) {
      return false
    }
    fetchingRemote = true
    const targetPath = repo.path
    try {
      const creds = resolveAccountGitCreds(account)
      await invoke('fetch_origin', {
        path: targetPath,
        token: creds.token,
        username: creds.username,
        password: creds.password,
      })
      lastRemoteFetchAt.set(targetPath, Date.now())
      return true
    } catch {
      // Throttle failed/offline background fetches using normal cooldown to avoid retry storms.
      lastRemoteFetchAt.set(targetPath, Date.now())
      return false
    } finally {
      fetchingRemote = false
    }
  }

  async function checkForUpdates(
    repo: RepositoryEntry | null,
    account: Account | null,
    ignoreWhitespace: boolean,
    options?: {
      checkRemote?: boolean
      minRemoteIntervalMs?: number
      onRemoteFetched?: (fetchedAtSec: number) => void
    }
  ): Promise<number> {
    if (!repo || loadingRepo.value || syncingAction.value || checkingUpdates) {
      return 2500
    }
    checkingUpdates = true
    const reqAtStart = refreshSeq
    const activePath =
      activeTab.value === 'changes' && !showStashedChanges.value ? activeChangedFile.value : null
    try {
      const fp = await invoke<RepoWatchFingerprint>('check_repo_fingerprint', {
        path: repo.path,
        lastFingerprint,
        activeFile: activePath,
        lastActiveFileStamp,
      })
      if (reqAtStart !== refreshSeq || lastRepoPath !== repo.path) {
        return 2500
      }
      lastFingerprint = fp.fingerprint
      lastActiveFileStamp = fp.activeFileStamp

      if (fp.statusChanged) {
        await refreshAll(repo, account, ignoreWhitespace, true)
      } else if (fp.activeFileChanged && activePath) {
        const fileObj = status.value?.changes.find(c => c.path === activePath)
        if (fileObj) {
          await loadChangedFileDiff(repo.path, fileObj, ignoreWhitespace, activeDiffStaged.value)
        }
      }

      if (options?.checkRemote !== false) {
        const fetched = await fetchRemoteQuiet(
          repo,
          account,
          options?.minRemoteIntervalMs ?? 15000
        )
        if (fetched && reqAtStart === refreshSeq && lastRepoPath === repo.path) {
          options?.onRemoteFetched?.(Math.floor(Date.now() / 1000))
          const postFetchFp = await invoke<RepoWatchFingerprint>('check_repo_fingerprint', {
            path: repo.path,
            lastFingerprint,
            activeFile: activePath,
            lastActiveFileStamp,
          })
          if (reqAtStart === refreshSeq && lastRepoPath === repo.path) {
            lastFingerprint = postFetchFp.fingerprint
            lastActiveFileStamp = postFetchFp.activeFileStamp
            if (postFetchFp.statusChanged) {
              await refreshAll(repo, account, ignoreWhitespace, true)
            }
          }
        }
      }
      return Math.min(15000, Math.max(2500, (fp.elapsedMs || 0) * 10))
    } catch {
      return 4000
    } finally {
      checkingUpdates = false
    }
  }

  async function loadChangedFileDiff(
    repoPath: string,
    file: ChangedFile,
    ignoreWhitespace: boolean,
    preferStaged?: boolean
  ) {
    const id = ++diffSeq
    const stagedFlag = preferStaged !== undefined ? preferStaged : (file.staged && !file.unstaged)
    try {
      const diff =
        lastRepoVcs === 'hg'
          ? await invoke<FileDiff>('hg_get_file_diff', {
              path: repoPath,
              filePath: file.path,
              status: file.status,
              ignoreWhitespace,
            })
          : await invoke<FileDiff>('get_file_diff', {
              path: repoPath,
              filePath: file.path,
              status: file.status,
              staged: stagedFlag,
              ignoreWhitespace,
            })
      if (id === diffSeq) {
        currentDiff.value = diff
      }
      if (lastRepoVcs === 'git' && file.status === 'conflicted') {
        try {
          const conflictsData = await invoke<FileConflictsData>('read_file_conflicts', {
            path: repoPath,
            filePath: file.path,
          })
          if (id === diffSeq) {
            fileConflicts.value = conflictsData
          }
        } catch {
          if (id === diffSeq) {
            fileConflicts.value = null
          }
        }
      } else if (id === diffSeq) {
        fileConflicts.value = null
      }
    } catch (e) {
      if (id === diffSeq) lastError.value = String(e)
    }
  }

  async function selectChangedFile(
    repoPath: string,
    file: ChangedFile,
    ignoreWhitespace: boolean,
    preferStaged?: boolean
  ) {
    showStashedChanges.value = false
    activeChangedFile.value = file.path
    selectedChangedFiles.value = [file.path]
    const stagedFlag = preferStaged !== undefined ? preferStaged : (file.staged && !file.unstaged)
    activeDiffStaged.value = stagedFlag
    await loadChangedFileDiff(repoPath, file, ignoreWhitespace, stagedFlag)
  }

  async function selectCommit(repoPath: string, sha: string, ignoreWhitespace: boolean) {
    const id = ++commitSeq
    selectedCommitSha.value = sha
    try {
      const files =
        lastRepoVcs === 'hg'
          ? await invoke<CommitFileChange[]>('hg_get_commit_files', { path: repoPath, sha })
          : await invoke<CommitFileChange[]>('get_commit_files', { path: repoPath, sha })
      if (id !== commitSeq) return
      commitFiles.value = files
      if (files.length > 0) {
        selectedCommitFile.value = files[0].path
        await loadCommitFileDiff(repoPath, sha, files[0].path, ignoreWhitespace)
      } else {
        selectedCommitFile.value = null
        if (activeTab.value === 'history') currentDiff.value = null
      }
    } catch (e) {
      if (id === commitSeq) lastError.value = String(e)
    }
  }

  async function loadCommitFileDiff(
    repoPath: string,
    sha: string,
    filePath: string,
    ignoreWhitespace: boolean
  ) {
    const id = ++diffSeq
    selectedCommitFile.value = filePath
    try {
      const diff =
        lastRepoVcs === 'hg'
          ? await invoke<FileDiff>('hg_get_commit_file_diff', {
              path: repoPath,
              sha,
              filePath,
              ignoreWhitespace,
            })
          : await invoke<FileDiff>('get_commit_file_diff', {
              path: repoPath,
              sha,
              filePath,
              ignoreWhitespace,
            })
      if (id === diffSeq) {
        currentDiff.value = diff
        fileConflicts.value = null
      }
    } catch (e) {
      if (id === diffSeq) lastError.value = String(e)
    }
  }

  async function loadStashDiff(repoPath: string, stashName: string, filePath: string) {
    const id = ++stashSeq
    selectedStashFile.value = filePath
    try {
      const diff = await invoke<FileDiff>('get_stash_file_diff', {
        path: repoPath,
        stashRef: stashName,
        filePath,
      })
      if (id === stashSeq) {
        stashFileDiff.value = diff
      }
    } catch (e) {
      if (id === stashSeq) lastError.value = String(e)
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

  async function refreshBranches(repoPath: string) {
    try {
      const cmd = lastRepoVcs === 'hg' ? 'hg_list_branches' : 'list_branches'
      const branchList = await invoke<BranchInfo[]>(cmd, { path: repoPath })
      if (lastRepoPath === repoPath) {
        branches.value = branchList
      }
    } catch {
      // keep existing list
    }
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
    activeDiffStaged: readonly(activeDiffStaged),
    checkedChangedFiles: readonly(checkedChangedFiles),
    changesFilterText,
    selectedCommitSha: readonly(selectedCommitSha),
    selectedCommit,
    commitFiles: readonly(commitFiles),
    selectedCommitFile: readonly(selectedCommitFile),
    compareBranch,
    currentDiff: readonly(currentDiff),
    fileConflicts: readonly(fileConflicts),
    loadingRepo: readonly(loadingRepo),
    syncingAction,
    lastError,
    undoableCommit,
    activeStash,
    filteredChanges,
    checkedFilePaths,
    refreshAll,
    refreshBranches,
    checkForUpdates,
    markRemoteFetched,
    selectChangedFile,
    selectCommit,
    loadCommitFileDiff,
    loadStashDiff,
    setFileChecked,
    toggleAllFilesChecked,
  }
}
