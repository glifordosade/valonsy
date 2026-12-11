import { computed, readonly, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { resolveColorTheme } from '../utils/themes'

export const ZOOM_SCALE_STEPS = [67, 75, 80, 90, 100, 110, 125, 150, 175, 200] as const
import type {
  Account,
  GitHubRepoItem,
  GlobalGitConfig,
  PersistedAppState,
  PreferencesState,
  RepositoryEntry,
  ToastItem,
  ToastOptions,
  ToastVariant,
  ToolOption,
} from '../types/desktop'

const defaultPreferences: PreferencesState = {
  theme: 'orchid-citrus',
  uiStyle: 'modern',
  neoBrutalismCorners: 'rounded',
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
  sectionGap: 12,
  externalDiffTool: '',
  externalMergeTool: '',
  proxyMode: 'none',
  proxyHost: '',
  proxyPort: '',
  proxyUsername: '',
  proxyPassword: '',
  sslVerify: true,
  customActions: [],
  changesViewMode: 'unified',
  changesTreeMode: false,
}

export function useAppState() {
  const loaded = shallowRef(false)
  const welcomeCompleted = shallowRef(false)
  const accounts = ref<Account[]>([])
  const repositories = ref<RepositoryEntry[]>([])
  const openRepositoryIds = ref<string[]>([])
  const bookmarkFolders = ref<string[]>([])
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
  const toasts = ref<ToastItem[]>([])
  const toastTimers = new Map<number, number>()
  let nextToastId = 1
  const systemPrefersDark = shallowRef(
    Boolean(window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches)
  )

  if (window.matchMedia) {
    const mq = window.matchMedia('(prefers-color-scheme: dark)')
    mq.addEventListener?.('change', e => {
      systemPrefersDark.value = e.matches
    })
  }

  const selectedRepository = computed(
    () => repositories.value.find(r => r.id === selectedRepositoryId.value) ?? null
  )

  const activeColorPreset = computed(() =>
    resolveColorTheme(preferences.value.theme, systemPrefersDark.value)
  )

  const resolvedTheme = computed<'light' | 'dark'>(() =>
    activeColorPreset.value.isDark ? 'dark' : 'light'
  )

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
    const preset = activeColorPreset.value
    const isDark = preset.isDark
    const styleId = preferences.value.uiStyle || 'modern'
    const brutalCorners =
      preferences.value.neoBrutalismCorners === 'sharp' ? 'sharp' : 'rounded'
    const isSharpBrutal = styleId === 'neo-brutalism' && brutalCorners === 'sharp'
    const rawGap = Number(preferences.value.sectionGap)
    const sectionGap = Number.isFinite(rawGap) ? Math.min(24, Math.max(4, Math.round(rawGap))) : 12

    const rootStyle = document.documentElement.style
    for (const [k, v] of Object.entries(preset.vars)) {
      rootStyle.setProperty(k, v)
    }
    rootStyle.setProperty('--section-gap', `${sectionGap}px`)
    rootStyle.setProperty('--section-gap-sm', `${Math.max(2, Math.round(sectionGap * 0.5))}px`)
    rootStyle.setProperty('--brutal-radius-lg', isSharpBrutal ? '0px' : '16px')
    rootStyle.setProperty('--brutal-radius', isSharpBrutal ? '0px' : '14px')
    rootStyle.setProperty('--brutal-radius-md', isSharpBrutal ? '0px' : '12px')
    rootStyle.setProperty('--brutal-radius-sm', isSharpBrutal ? '0px' : '10px')
    rootStyle.setProperty('--brutal-radius-xs', isSharpBrutal ? '0px' : '8px')
    rootStyle.setProperty('--brutal-pill-radius', isSharpBrutal ? '0px' : '999px')

    for (const el of [document.documentElement, document.body]) {
      el.classList.toggle('theme-dark', isDark)
      el.classList.toggle('style-classic', styleId === 'classic')
      el.classList.toggle('style-modern', styleId === 'modern')
      el.classList.toggle('style-neo-brutalism', styleId === 'neo-brutalism')
      el.classList.toggle('brutal-sharp', isSharpBrutal)
      el.classList.toggle('brutal-rounded', !isSharpBrutal)
    }
    document.body.classList.toggle('underline-links', preferences.value.underlineLinks)
  }

  watch(
    [
      activeColorPreset,
      () => preferences.value.uiStyle,
      () => preferences.value.neoBrutalismCorners,
      () => preferences.value.underlineLinks,
      () => preferences.value.sectionGap,
    ],
    applyThemeToDom,
    { immediate: true }
  )

  watch(
    () => preferences.value.interfaceScale,
    scale => {
      if (loaded.value) {
        applyInterfaceScale(scale)
      }
    }
  )

  function inferToastVariant(msg: string): ToastVariant {
    if (/^(error|failed|sync failed|update failed|cannot|unable)/i.test(msg.trim())) {
      return 'error'
    }
    if (/^(committed|pushed|pulled|fetched|cloned|created|published|completed|resolved|reverted|cherry-picked|stashed|settings saved|signed in|switched|initialized)/i.test(msg.trim())) {
      return 'success'
    }
    return 'info'
  }

  function dismissToast(id: number) {
    const timer = toastTimers.get(id)
    if (timer !== undefined) {
      window.clearTimeout(timer)
      toastTimers.delete(id)
    }
    toasts.value = toasts.value.filter(t => t.id !== id)
  }

  function showToast(msg: string, options?: ToastOptions): number {
    const id = nextToastId++
    const durationMs = options?.durationMs ?? 6_000
    const item: ToastItem = {
      id,
      message: msg,
      detail: options?.detail,
      variant: options?.variant ?? inferToastVariant(msg),
      action: options?.action,
    }
    // Append to end for FIFO stacking: oldest toast stays on top and expires first.
    toasts.value = [...toasts.value, item]
    const timer = window.setTimeout(() => {
      dismissToast(id)
    }, durationMs)
    toastTimers.set(id, timer)
    return id
  }

  async function persist() {
    if (!loaded.value) return
    const payload: PersistedAppState = {
      accounts: accounts.value,
      repositories: repositories.value,
      selectedRepositoryId: selectedRepositoryId.value,
      welcomeCompleted: welcomeCompleted.value,
      preferences: preferences.value,
      openRepositoryIds: openRepositoryIds.value,
      bookmarkFolders: bookmarkFolders.value,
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
    const validIds = new Set(repositories.value.map(r => r.id))
    const savedTabs = (persisted.openRepositoryIds ?? []).filter(id => validIds.has(id))
    if (selectedRepositoryId.value && !savedTabs.includes(selectedRepositoryId.value)) {
      savedTabs.unshift(selectedRepositoryId.value)
    }
    openRepositoryIds.value = savedTabs
    bookmarkFolders.value = persisted.bookmarkFolders ?? []
    welcomeCompleted.value = persisted.welcomeCompleted
    preferences.value = { ...defaultPreferences, ...(persisted.preferences ?? {}) }
    if (!['classic', 'modern', 'neo-brutalism'].includes(preferences.value.uiStyle)) {
      preferences.value.uiStyle = 'modern'
    }
    if (!['rounded', 'sharp'].includes(preferences.value.neoBrutalismCorners)) {
      preferences.value.neoBrutalismCorners = 'rounded'
    }
    const rawScale = Number(preferences.value.interfaceScale) || 100
    preferences.value.interfaceScale = Math.min(250, Math.max(50, Math.round(rawScale)))
    const rawGap = Number(preferences.value.sectionGap)
    preferences.value.sectionGap = Number.isFinite(rawGap)
      ? Math.min(24, Math.max(4, Math.round(rawGap)))
      : 12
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
    void invoke('apply_network_settings', {
      proxyMode: preferences.value.proxyMode || 'none',
      proxyHost: preferences.value.proxyHost || '',
      proxyPort: preferences.value.proxyPort || '',
      proxyUsername: preferences.value.proxyUsername || '',
      proxyPassword: preferences.value.proxyPassword || null,
      sslVerify: preferences.value.sslVerify !== false,
    }).catch(() => {})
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
    if (accountId in accountRepos.value) {
      const nextAccountRepos = { ...accountRepos.value }
      delete nextAccountRepos[accountId]
      accountRepos.value = nextAccountRepos
    }
    if (accounts.value.length === 0) {
      welcomeCompleted.value = false
    }
    await persist()
  }

  async function completeWelcome() {
    welcomeCompleted.value = true
    await persist()
  }

  async function addRepository(repo: RepositoryEntry) {
    const existing = repositories.value.find(r => r.path === repo.path)
    if (existing) {
      existing.remoteUrl = repo.remoteUrl
      existing.owner = repo.owner
      existing.isGithub = repo.isGithub
      selectedRepositoryId.value = existing.id
      if (!openRepositoryIds.value.includes(existing.id)) {
        openRepositoryIds.value.push(existing.id)
      }
    } else {
      repositories.value.unshift(repo)
      selectedRepositoryId.value = repo.id
      if (!openRepositoryIds.value.includes(repo.id)) {
        openRepositoryIds.value.push(repo.id)
      }
    }
    await persist()
  }

  async function selectRepository(repoId: string) {
    selectedRepositoryId.value = repoId
    if (!openRepositoryIds.value.includes(repoId)) {
      openRepositoryIds.value.push(repoId)
    }
    await persist()
  }

  async function closeRepositoryTab(repoId: string) {
    const idx = openRepositoryIds.value.indexOf(repoId)
    if (idx < 0) return
    openRepositoryIds.value = openRepositoryIds.value.filter(id => id !== repoId)
    if (selectedRepositoryId.value === repoId) {
      const nextId =
        openRepositoryIds.value[idx] ??
        openRepositoryIds.value[idx - 1] ??
        openRepositoryIds.value[0] ??
        null
      selectedRepositoryId.value = nextId
    }
    await persist()
  }

  async function createBookmarkFolder(name: string) {
    const clean = name.trim()
    if (!clean || bookmarkFolders.value.includes(clean)) return
    bookmarkFolders.value.push(clean)
    await persist()
  }

  async function deleteBookmarkFolder(name: string) {
    bookmarkFolders.value = bookmarkFolders.value.filter(f => f !== name)
    for (const r of repositories.value) {
      if (r.bookmarkFolder === name) r.bookmarkFolder = null
    }
    await persist()
  }

  async function removeRepository(repoId: string) {
    repositories.value = repositories.value.filter(r => r.id !== repoId)
    openRepositoryIds.value = openRepositoryIds.value.filter(id => id !== repoId)
    if (selectedRepositoryId.value === repoId) {
      selectedRepositoryId.value = openRepositoryIds.value[0] ?? repositories.value[0]?.id ?? null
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
      const repos = await invoke<GitHubRepoItem[]>('fetch_host_repositories', {
        account,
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
      const rawUrl = repo.remoteUrl.toLowerCase()
      const match = accounts.value.find(a => {
        try {
          const host = new URL(a.htmlUrl).host.toLowerCase()
          if (rawUrl.includes(host)) return true
          if (a.provider === 'azure-devops' && (rawUrl.includes('ssh.dev.azure.com') || rawUrl.includes('.visualstudio.com'))) {
            const org = a.endpoint.split('/').pop()?.toLowerCase()
            return !!org && rawUrl.includes(org)
          }
          return false
        } catch {
          return false
        }
      })
      return match ?? null
    }
    return accounts.value[0] ?? null
  }

  function adjustZoom(delta: number | 'reset') {
    if (delta === 'reset') {
      void updatePreferences({ interfaceScale: 100 })
    } else {
      const current = preferences.value.interfaceScale || 100
      const ladder = delta > 0 ? [...ZOOM_SCALE_STEPS] : [...ZOOM_SCALE_STEPS].reverse()
      const nearest = ladder.reduce((best, val) =>
        Math.abs(val - current) < Math.abs(best - current) ? val : best
      )
      const stepped = ladder.find(val => (delta > 0 ? val > nearest : val < nearest)) ?? nearest
      void updatePreferences({ interfaceScale: stepped })
    }
  }

  return {
    loaded: readonly(loaded),
    welcomeCompleted: readonly(welcomeCompleted),
    accounts: readonly(accounts),
    repositories: readonly(repositories),
    openRepositoryIds: readonly(openRepositoryIds),
    bookmarkFolders: readonly(bookmarkFolders),
    selectedRepositoryId: readonly(selectedRepositoryId),
    selectedRepository,
    preferences: readonly(preferences),
    resolvedTheme,
    globalGitConfig: readonly(globalGitConfig),
    availableEditors: readonly(availableEditors),
    availableShells: readonly(availableShells),
    accountRepos: readonly(accountRepos),
    toasts: readonly(toasts),
    initialize,
    showToast,
    dismissToast,
    addAccount,
    removeAccount,
    completeWelcome,
    addRepository,
    selectRepository,
    closeRepositoryTab,
    createBookmarkFolder,
    deleteBookmarkFolder,
    removeRepository,
    updateRepositoryMeta,
    updatePreferences,
    saveGlobalGitConfig,
    loadAccountRepositories,
    findAccountForRepo,
    adjustZoom,
  }
}
