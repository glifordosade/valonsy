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
}

export interface PreferencesState {
  theme: 'light' | 'dark' | 'system'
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
}

export interface PersistedAppState {
  accounts: Account[]
  repositories: RepositoryEntry[]
  selectedRepositoryId: string | null
  welcomeCompleted: boolean
  preferences: PreferencesState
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

export type ActiveModal =
  | { type: 'none' }
  | { type: 'preferences'; tab: PreferencesTabKey }
  | { type: 'sign-in'; mode: 'dotcom' | 'enterprise' }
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
  | { type: 'generic-auth'; remoteUrl: string; retryAction: (username: string, password: string) => Promise<void> }
  | { type: 'confirm-discard'; files: ChangedFile[]; all: boolean }
  | { type: 'confirm-action'; title: string; message: string; confirmLabel: string; danger?: boolean; onConfirm: () => Promise<void> | void }
  | { type: 'about' }
  | { type: 'shortcuts' }

export type PreferencesTabKey =
  | 'accounts'
  | 'integrations'
  | 'copilot'
  | 'git'
  | 'appearance'
  | 'notifications'
  | 'prompts'
  | 'advanced'
  | 'accessibility'
