export type HostProvider = 'github' | 'github-enterprise' | 'bitbucket' | 'gitlab' | 'azure-devops'

export interface Account {
  id: string
  login: string
  name: string
  email: string
  avatarUrl: string
  endpoint: string
  htmlUrl: string
  token: string
  isEnterprise: boolean
  provider?: HostProvider
}

export interface RepositoryEntry {
  id: string
  name: string
  path: string
  alias: string | null
  remoteUrl: string | null
  owner: string | null
  isGithub: boolean
  isTutorial: boolean
  lastFetchedAt: number | null
  vcs?: 'git' | 'hg'
  bookmarkFolder?: string | null
}

export interface CustomAction {
  id: string
  name: string
  command: string
  args: string
  showOutput: boolean
}

export interface PreferencesState {
  theme: string
  uiStyle: 'classic' | 'modern' | 'neo-brutalism'
  neoBrutalismCorners: 'rounded' | 'sharp'
  tabSize: number
  externalEditor: string
  customEditorPath: string
  customEditorArgs: string
  useCustomEditor: boolean
  shell: string
  customShellPath: string
  customShellArgs: string
  useCustomShell: boolean
  defaultBranch: string
  confirmRepositoryRemoval: boolean
  confirmDiscardChanges: boolean
  confirmDiscardStash: boolean
  confirmCheckoutCommit: boolean
  confirmForcePush: boolean
  confirmUndoCommit: boolean
  showCommitLengthWarning: boolean
  uncommittedChangesStrategy: 'ask' | 'stash' | 'leave'
  notificationsEnabled: boolean
  optOutUsageTracking: boolean
  repositoryIndicatorsEnabled: boolean
  underlineLinks: boolean
  showDiffCheckMarks: boolean
  preferAbsoluteDates: boolean
  showSideBySideDiff: boolean
  hideWhitespaceInDiff: boolean
  sidebarWidth: number
  interfaceScale: number
  sectionGap: number
  externalDiffTool: string
  externalMergeTool: string
  proxyMode: 'none' | 'http' | 'socks5'
  proxyHost: string
  proxyPort: string
  proxyUsername: string
  proxyPassword: string
  sslVerify: boolean
  customActions: CustomAction[]
  changesViewMode: 'unified' | 'split'
  changesTreeMode: boolean
}

export interface PersistedAppState {
  accounts: Account[]
  repositories: RepositoryEntry[]
  selectedRepositoryId: string | null
  welcomeCompleted: boolean
  preferences: PreferencesState
  openRepositoryIds?: string[]
  bookmarkFolders?: string[]
}

export interface GlobalGitConfig {
  userName: string
  userEmail: string
  defaultBranch: string
  gitVersion: string | null
}

export interface ChangedFile {
  path: string
  oldPath: string | null
  status: 'added' | 'modified' | 'deleted' | 'renamed' | 'conflicted' | 'copied'
  staged: boolean
  unstaged: boolean
}

export interface RepoStatus {
  branch: string
  detached: boolean
  upstream: string | null
  ahead: number
  behind: number
  changes: readonly ChangedFile[]
  operationInProgress: string | null
  hasCommits: boolean
  remoteUrl: string | null
}

export interface DiffLine {
  kind: 'context' | 'add' | 'delete' | 'hunk'
  oldLine: number | null
  newLine: number | null
  content: string
}

export interface DiffHunk {
  header: string
  oldStart: number
  oldLines: number
  newStart: number
  newLines: number
  lines: readonly DiffLine[]
}

export interface FileDiff {
  path: string
  isBinary: boolean
  isTooLarge: boolean
  additions: number
  deletions: number
  hunks: readonly DiffHunk[]
  rawPatch: string
}

export interface CommitInfo {
  sha: string
  shortSha: string
  summary: string
  body: string
  authorName: string
  authorEmail: string
  timestamp: number
  refs: readonly string[]
  parents: readonly string[]
}

export interface CommitFileChange {
  path: string
  oldPath: string | null
  status: string
}

export interface BranchInfo {
  name: string
  isRemote: boolean
  isCurrent: boolean
  upstream: string | null
  lastCommitSha: string
  lastCommitTimestamp: number
  lastCommitAuthor: string
}

export interface StashInfo {
  index: number
  name: string
  branch: string
  message: string
  sha: string
  timestamp: number
  files: readonly string[]
}

export interface RepoSettingsInfo {
  remoteName: string
  remoteUrl: string
  gitignoreContent: string
}

export interface GitHubRepoItem {
  id: number
  name: string
  fullName: string
  ownerLogin: string
  cloneUrl: string
  sshUrl: string
  htmlUrl: string
  private: boolean
  fork: boolean
  defaultBranch: string
  description: string | null
  updatedAt: string
}

export interface GitHubPullRequest {
  number: number
  title: string
  state: string
  draft: boolean
  htmlUrl: string
  userLogin: string
  headRef: string
  baseRef: string
  updatedAt: string
}

export interface ToolOption {
  id: string
  name: string
  command: string
}

export interface RepoWatchFingerprint {
  statusChanged: boolean
  activeFileChanged: boolean
  fingerprint: string
  activeFileStamp: string | null
  elapsedMs: number
}

export interface GitFlowStatus {
  initialized: boolean
  hasGitFlowCli: boolean
  masterBranch: string
  developBranch: string
  featurePrefix: string
  releasePrefix: string
  hotfixPrefix: string
  versionPrefix: string
  currentBranch: string
}

export interface RebaseTodoItem {
  sha: string
  action: 'pick' | 'reword' | 'edit' | 'squash' | 'fixup' | 'drop'
  newMessage?: string | null
}

export interface BlameLine {
  lineNumber: number
  sha: string
  shortSha: string
  author: string
  timestamp: number
  summary: string
  content: string
}

export interface LfsFileInfo {
  oid: string
  path: string
  pointer: boolean
}

export interface LfsStatus {
  installed: boolean
  version: string | null
  initialized: boolean
  trackedPatterns: string[]
  files: LfsFileInfo[]
}

export interface SubmoduleInfo {
  name: string
  path: string
  sha: string
  url: string
  status: string
}

export interface SubtreeEntry {
  prefix: string
  lastSha: string
  summary: string
}

export interface RemoteInfo {
  name: string
  fetchUrl: string
  pushUrl: string
}

export interface ProcessLogEntry {
  id: number
  command: string
  args: string[]
  cwd: string
  status: string
  exitCode: number | null
  output: string
  timestamp: number
}

export interface SshKeyInfo {
  name: string
  path: string
  publicKeyPath: string
  publicKey: string
  hasPrivate: boolean
}

export interface SshAgentStatus {
  running: boolean
  loadedKeys: string[]
}

export interface HgShelveEntry {
  name: string
  summary: string
}

export type ActiveModal =
  | { type: 'none' }
  | { type: 'preferences'; tab: PreferencesTabKey }
  | { type: 'sign-in'; mode: 'dotcom' | 'enterprise' | 'bitbucket' | 'gitlab' | 'azure-devops' }
  | { type: 'clone'; prefillUrl?: string }
  | { type: 'create-repo' }
  | { type: 'add-local' }
  | { type: 'create-branch'; fromSha?: string }
  | { type: 'rename-branch'; branchName: string }
  | { type: 'delete-branch'; branchName: string }
  | { type: 'branch-operation'; mode: 'merge' | 'squash' | 'rebase' }
  | { type: 'repo-settings' }
  | { type: 'publish-repo' }
  | { type: 'create-tag'; sha: string }
  | { type: 'git-flow' }
  | { type: 'interactive-rebase'; ontoSha?: string }
  | { type: 'reset-commit'; sha: string; summary?: string }
  | { type: 'file-log'; filePath: string }
  | { type: 'blame'; filePath: string; rev?: string }
  | { type: 'git-lfs' }
  | { type: 'submodules' }
  | { type: 'subtree' }
  | { type: 'patch'; sha?: string }
  | { type: 'archive'; refName?: string }
  | { type: 'remotes' }
  | { type: 'ssh-keys' }
  | { type: 'process-manager' }
  | { type: 'bookmarks' }
  | { type: 'custom-actions' }
  | { type: 'mercurial' }
  | { type: 'generic-auth'; remoteUrl: string; retryAction: (username: string, password: string) => Promise<void> }
  | { type: 'confirm-discard'; files: ChangedFile[]; all: boolean }
  | { type: 'confirm-action'; title: string; message: string; confirmLabel: string; danger?: boolean; onConfirm: () => Promise<void> | void }
  | { type: 'about' }
  | { type: 'shortcuts' }
  | { type: 'guide-push' }

export type PreferencesTabKey =
  | 'accounts'
  | 'integrations'
  | 'copilot'
  | 'git'
  | 'appearance'
  | 'notifications'
  | 'prompts'
  | 'network'
  | 'custom-actions'
  | 'shortcuts'
  | 'advanced'
  | 'accessibility'

export type ToastVariant = 'info' | 'success' | 'warning' | 'error'

export interface ToastAction {
  label: string
  onClick: () => void | Promise<void>
}

export interface ToastOptions {
  detail?: string
  variant?: ToastVariant
  action?: ToastAction
  durationMs?: number
}

export interface ToastItem {
  id: number
  message: string
  detail?: string
  variant: ToastVariant
  action?: ToastAction
}

export interface ConflictBlock {
  index: number
  startLine: number
  sepLine: number
  endLine: number
  currentLabel: string
  incomingLabel: string
  currentLines: readonly string[]
  baseLines: readonly string[]
  incomingLines: readonly string[]
}

export interface FileConflictsData {
  path: string
  isBinary: boolean
  isTooLarge: boolean
  fileLines: readonly string[]
  conflicts: readonly ConflictBlock[]
}

export type ConflictHunkChoice =
  | 'current'
  | 'incoming'
  | 'both'
  | 'incoming-then-current'
  | 'all-current'
  | 'all-incoming'
  | 'all-both'

export type DivergentPullStrategy = 'merge' | 'rebase' | 'ff-only'
