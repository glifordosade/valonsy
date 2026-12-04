import { computed, readonly, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import type {
  Account,
  GitHubRepoItem,
  GlobalGitConfig,
  PersistedAppState,
  PreferencesState,
  RepositoryEntry,
  ToolOption,
} from '../types/desktop'

const defaultPreferences: PreferencesState = {
  theme: 'system',
  tabSize: 4,
  externalEditor: 'Visual Studio Code',
  customEditorPath: '',
  customEditorArgs: '$path',
  useCustomEditor: false,
  shell: 'Default Terminal',
  customShellPath: '',
  customShellArgs: '',
  useCustomShell: false,
  defaultBranch: 'main',
  confirmRepositoryRemoval: true,
  confirmDiscardChanges: true,
  confirmDiscardStash: true,
  confirmCheckoutCommit: true,
  confirmForcePush: true,
  confirmUndoCommit: true,
  showCommitLengthWarning: true,
  uncommittedChangesStrategy: 'ask',
  notificationsEnabled: true,
  optOutUsageTracking: false,
  repositoryIndicatorsEnabled: true,
  underlineLinks: false,
  showDiffCheckMarks: true,
  preferAbsoluteDates: false,
  showSideBySideDiff: false,
  hideWhitespaceInDiff: false,
  sidebarWidth: 250,
  interfaceScale: 100,
}

export function useAppState() {
  const loaded = shallowRef(false)
  const welcomeCompleted = shallowRef(false)
  const accounts = ref<Account[]>([])
  const repositories = ref<RepositoryEntry[]>([])
  const selectedRepositoryId = shallowRef<string | null>(null)
  const preferences = ref<PreferencesState>({ ...defaultPreferences })
  const globalGitConfig = ref<GlobalGitConfig>({
    userName: '',
    userEmail: '',
    defaultBranch: 'main',
    gitVersion: null,
  })
  const availableEditors = ref<ToolOption[]>([])
  const availableShells = ref<ToolOption[]>([])
  const accountRepos = ref<Record<string, { loading: boolean; error: string | null; repos: GitHubRepoItem[] }>>({})
  const toastMessage = shallowRef<string | null>(null)
  let toastTimer: number | null = null

  const selectedRepository = computed(
    () => repositories.value.find(r => r.id === selectedRepositoryId.value) ?? null
  )

  const resolvedTheme = computed<'light' | 'dark'>(() => {
    if (preferences.value.theme === 'dark') return 'dark'
    if (preferences.value.theme === 'light') return 'light'
    return window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches
      ? 'dark'
      : 'light'
  })

  function applyInterfaceScale(scalePercent: number) {
    const clamped = Math.min(250, Math.max(50, Math.round(scalePercent || 100)))
    invoke('set_interface_scale', { scalePercent: clamped })
      .then(() => {
        document.documentElement.style.zoom = ''
      })
      .catch(() => {
        document.documentElement.style.zoom = String(clamped / 100)
      })
  }

  function applyThemeToDom() {
    const isDark = resolvedTheme.value === 'dark'
    document.documentElement.classList.toggle('theme-dark', isDark)
    document.body.classList.toggle('theme-dark', isDark)
    document.body.classList.toggle('underline-links', preferences.value.underlineLinks)
  }

  watch([resolvedTheme, () => preferences.value.underlineLinks], applyThemeToDom, {
    immediate: true,
  })

  watch(
    () => preferences.value.interfaceScale,
    scale => {
      if (loaded.value) {
        applyInterfaceScale(scale)
      }
    }
  )

  function showToast(msg: string) {
    toastMessage.value = msg
    if (toastTimer !== null) window.clearTimeout(toastTimer)
    toastTimer = window.setTimeout(() => {
      toastMessage.value = null
    }, 2600)
  }

  async function persist() {
    if (!loaded.value) return
    const payload: PersistedAppState = {
      accounts: accounts.value,
      repositories: repositories.value,
      selectedRepositoryId: selectedRepositoryId.value,
      welcomeCompleted: welcomeCompleted.value,
      preferences: preferences.value,
    }
    try {
      await invoke('save_app_state', { state: payload })
    } catch (e) {
      console.error('Failed to persist state:', e)
    }
  }

  async function initialize() {
    const [persisted, gitCfg, editors, shells] = await Promise.all([
      invoke<PersistedAppState>('load_app_state'),
      invoke<GlobalGitConfig>('get_global_git_config'),
      invoke<ToolOption[]>('detect_available_editors'),
      invoke<ToolOption[]>('detect_available_shells'),
    ])
    accounts.value = persisted.accounts ?? []
    repositories.value = persisted.repositories ?? []
    selectedRepositoryId.value = persisted.selectedRepositoryId ?? (repositories.value[0]?.id ?? null)
    welcomeCompleted.value = persisted.welcomeCompleted
    preferences.value = { ...defaultPreferences, ...(persisted.preferences ?? {}) }
    const rawScale = Number(preferences.value.interfaceScale) || 100
    preferences.value.interfaceScale = Math.min(250, Math.max(50, Math.round(rawScale)))
    if (editors.length > 0 && !editors.some(e => e.name === preferences.value.externalEditor)) {
      preferences.value.externalEditor = editors[0].name
    }
    if (shells.length > 0 && !shells.some(s => s.name === preferences.value.shell)) {
      preferences.value.shell = shells[0].name
    }
    globalGitConfig.value = gitCfg
    availableEditors.value = editors
    availableShells.value = shells
    loaded.value = true
    applyThemeToDom()
    applyInterfaceScale(preferences.value.interfaceScale)
  }

  async function addAccount(account: Account) {
    const idx = accounts.value.findIndex(a => a.id === account.id)
    if (idx >= 0) {
      accounts.value[idx] = account
    } else {
      accounts.value.push(account)
    }
    await persist()
  }

  async function removeAccount(accountId: string) {
    accounts.value = accounts.value.filter(a => a.id !== accountId)
    await persist()
  }

  async function completeWelcome() {
    welcomeCompleted.value = true
    await persist()
  }

  async function addRepository(repo: RepositoryEntry) {
    const existing = repositories.value.find(r => r.path === repo.path)
    if (existing) {
      selectedRepositoryId.value = existing.id
    } else {
      repositories.value.unshift(repo)
      selectedRepositoryId.value = repo.id
    }
    await persist()
  }

  async function selectRepository(repoId: string) {
    selectedRepositoryId.value = repoId
    await persist()
  }

  async function removeRepository(repoId: string) {
    repositories.value = repositories.value.filter(r => r.id !== repoId)
    if (selectedRepositoryId.value === repoId) {
      selectedRepositoryId.value = repositories.value[0]?.id ?? null
    }
    await persist()
  }

  async function updateRepositoryMeta(repoId: string, patch: Partial<RepositoryEntry>) {
    const target = repositories.value.find(r => r.id === repoId)
    if (target) {
      Object.assign(target, patch)
      await persist()
    }
  }

  async function updatePreferences(patch: Partial<PreferencesState>) {
    preferences.value = { ...preferences.value, ...patch }
    await persist()
  }

  async function saveGlobalGitConfig(userName: string, userEmail: string, defaultBranch?: string) {
    await invoke('set_global_git_config', { userName, userEmail, defaultBranch: defaultBranch ?? null })
    globalGitConfig.value = await invoke<GlobalGitConfig>('get_global_git_config')
    if (defaultBranch) {
      await updatePreferences({ defaultBranch })
    }
  }

  async function loadAccountRepositories(account: Account) {
    accountRepos.value[account.id] = {
      loading: true,
      error: null,
      repos: accountRepos.value[account.id]?.repos ?? [],
    }
    try {
      const repos = await invoke<GitHubRepoItem[]>('fetch_github_repositories', {
        endpoint: account.endpoint,
        token: account.token,
      })
      accountRepos.value[account.id] = { loading: false, error: null, repos }
    } catch (err) {
      accountRepos.value[account.id] = {
        loading: false,
        error: String(err),
        repos: accountRepos.value[account.id]?.repos ?? [],
      }
    }
  }

  function findAccountForRepo(repo: RepositoryEntry | null): Account | null {
    if (!repo || accounts.value.length === 0) return null
    if (repo.remoteUrl) {
      const match = accounts.value.find(a => {
        try {
          const host = new URL(a.htmlUrl).host.toLowerCase()
          return repo.remoteUrl!.toLowerCase().includes(host)
        } catch {
          return false
        }
      })
      if (match) return match
    }
    return accounts.value[0] ?? null
  }

  function adjustZoom(delta: number | 'reset') {
    if (delta === 'reset') {
      void updatePreferences({ interfaceScale: 100 })
      showToast('Zoom reset to 100%')
    } else {
      const current = preferences.value.interfaceScale || 100
      const next = Math.min(200, Math.max(75, Math.round(current + delta * 100)))
      void updatePreferences({ interfaceScale: next })
      showToast(`Zoom ${next}%`)
    }
  }

  return {
    loaded: readonly(loaded),
    welcomeCompleted: readonly(welcomeCompleted),
    accounts: readonly(accounts),
    repositories: readonly(repositories),
    selectedRepositoryId: readonly(selectedRepositoryId),
    selectedRepository,
    preferences: readonly(preferences),
    resolvedTheme,
    globalGitConfig: readonly(globalGitConfig),
    availableEditors: readonly(availableEditors),
    availableShells: readonly(availableShells),
    accountRepos: readonly(accountRepos),
    toastMessage: readonly(toastMessage),
    initialize,
    showToast,
    addAccount,
    removeAccount,
    completeWelcome,
    addRepository,
    selectRepository,
    removeRepository,
    updateRepositoryMeta,
    updatePreferences,
    saveGlobalGitConfig,
    loadAccountRepositories,
    findAccountForRepo,
    adjustZoom,
  }
}
