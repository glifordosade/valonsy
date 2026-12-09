<script setup lang="ts">
import { computed, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import OcticonIcon from './OcticonIcon.vue'
import { getInitials } from '../utils/format'
import { COLOR_THEMES, UI_STYLE_OPTIONS, type ColorThemePreset } from '../utils/themes'
import { SHORTCUT_GROUPS } from '../utils/shortcuts'
import { ZOOM_SCALE_STEPS } from '../composables/useAppState'
import type {
  Account,
  GlobalGitConfig,
  PreferencesState,
  PreferencesTabKey,
  ToolOption,
} from '../types/desktop'

const colorThemeGroups = computed(() => {
  const order: Array<ColorThemePreset['group']> = [
    'Standard',
    'Twilight',
    'Capture Studio',
    'VS Code',
  ]
  return order
    .map((group) => ({
      group,
      themes: COLOR_THEMES.filter((item) => item.group === group),
    }))
    .filter((entry) => entry.themes.length > 0)
})

const props = defineProps<{
  initialTab: PreferencesTabKey
  accounts: readonly Account[]
  preferences: PreferencesState
  globalGitConfig: GlobalGitConfig
  availableEditors: readonly ToolOption[]
  availableShells: readonly ToolOption[]
}>()

const emit = defineEmits<{
  close: []
  savePreferences: [patch: Partial<PreferencesState>]
  saveGitConfig: [name: string, email: string, defaultBranch: string]
  dotComSignIn: []
  enterpriseSignIn: []
  hostSignIn: [provider: 'bitbucket' | 'gitlab' | 'azure-devops']
  logoutAccount: [accountId: string]
  toast: [msg: string]
}>()

const activeTab = shallowRef<PreferencesTabKey>(props.initialTab)
const draft = ref<PreferencesState>({
  ...props.preferences,
  proxyPassword: props.preferences.proxyPassword ?? '',
  customActions: [...(props.preferences.customActions ?? [])],
})
const newActionName = shallowRef('')
const newActionCommand = shallowRef('')
const newActionArgs = shallowRef('')
const newActionShowOutput = shallowRef(true)
const gitName = shallowRef(props.globalGitConfig.userName)
const gitEmail = shallowRef(props.globalGitConfig.userEmail)
const gitDefaultBranch = shallowRef(props.globalGitConfig.defaultBranch || 'main')
const saving = shallowRef(false)
const errorMsg = shallowRef<string | null>(null)

const baseScalePresets: number[] = [...ZOOM_SCALE_STEPS]
const sectionGapPresets = [4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24]
const interfaceScaleOptions = computed(() => {
  const current = Number(draft.value.interfaceScale) || 100
  if (baseScalePresets.includes(current)) {
    return baseScalePresets
  }
  return [...baseScalePresets, current].sort((a, b) => a - b)
})

watch(
  () => props.preferences.interfaceScale,
  val => {
    draft.value.interfaceScale = val
  }
)

watch(
  () => [
    draft.value.theme,
    draft.value.uiStyle,
    draft.value.neoBrutalismCorners,
    draft.value.interfaceScale,
    draft.value.sectionGap,
    draft.value.preferAbsoluteDates,
    draft.value.tabSize,
  ],
  () => {
    const p = props.preferences
    const d = draft.value
    if (
      d.theme === p.theme &&
      d.uiStyle === p.uiStyle &&
      d.neoBrutalismCorners === p.neoBrutalismCorners &&
      d.interfaceScale === p.interfaceScale &&
      d.sectionGap === p.sectionGap &&
      d.preferAbsoluteDates === p.preferAbsoluteDates &&
      d.tabSize === p.tabSize
    ) {
      return
    }
    emit('savePreferences', {
      theme: d.theme,
      uiStyle: d.uiStyle,
      neoBrutalismCorners: d.neoBrutalismCorners,
      interfaceScale: d.interfaceScale,
      sectionGap: d.sectionGap,
      preferAbsoluteDates: d.preferAbsoluteDates,
      tabSize: d.tabSize,
    })
  }
)

const tabs: Array<{ key: PreferencesTabKey; label: string; icon: string }> = [
  { key: 'accounts', label: 'Accounts', icon: 'person' },
  { key: 'integrations', label: 'Integrations', icon: 'code' },
  { key: 'copilot', label: 'Copilot', icon: 'mortar-board' },
  { key: 'git', label: 'Git', icon: 'git-commit' },
  { key: 'appearance', label: 'Appearance', icon: 'gear' },
  { key: 'network', label: 'Network', icon: 'globe' },
  { key: 'custom-actions', label: 'Custom Actions', icon: 'zap' },
  { key: 'shortcuts', label: 'Shortcuts', icon: 'keyboard' },
  { key: 'notifications', label: 'Notifications', icon: 'bell' },
  { key: 'prompts', label: 'Prompts', icon: 'alert' },
  { key: 'advanced', label: 'Advanced', icon: 'terminal' },
  { key: 'accessibility', label: 'Accessibility', icon: 'check' },
]

const dotComAccounts = computed(() => props.accounts.filter(a => (a.provider || 'github') === 'github' && !a.isEnterprise))
const enterpriseAccounts = computed(() => props.accounts.filter(a => (a.provider === 'github-enterprise') || a.isEnterprise))
const bitbucketAccounts = computed(() => props.accounts.filter(a => a.provider === 'bitbucket'))
const gitlabAccounts = computed(() => props.accounts.filter(a => a.provider === 'gitlab'))
const azureAccounts = computed(() => props.accounts.filter(a => a.provider === 'azure-devops'))

function addCustomAction() {
  const name = newActionName.value.trim()
  const command = newActionCommand.value.trim()
  if (!name || !command) return
  draft.value.customActions = [
    ...(draft.value.customActions ?? []),
    {
      id: `ca-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
      name,
      command,
      args: newActionArgs.value.trim(),
      showOutput: newActionShowOutput.value,
    },
  ]
  newActionName.value = ''
  newActionCommand.value = ''
  newActionArgs.value = ''
  newActionShowOutput.value = true
}

function removeCustomAction(id: string) {
  draft.value.customActions = (draft.value.customActions ?? []).filter(a => a.id !== id)
}

async function pickCustomPath(target: 'editor' | 'shell') {
  const chosen = await invoke<string | null>('pick_file_dialog', {
    title: target === 'editor' ? 'Select Custom Editor' : 'Select Custom Shell',
  })
  if (chosen) {
    if (target === 'editor') draft.value.customEditorPath = chosen
    else draft.value.customShellPath = chosen
  }
}

async function saveSettings() {
  saving.value = true
  errorMsg.value = null
  try {
    await invoke('apply_network_settings', {
      proxyMode: draft.value.proxyMode || 'none',
      proxyHost: draft.value.proxyHost || '',
      proxyPort: draft.value.proxyPort || '',
      proxyUsername: draft.value.proxyUsername || '',
      proxyPassword: draft.value.proxyPassword || null,
      sslVerify: draft.value.sslVerify !== false,
    })
    emit('savePreferences', { ...draft.value })
    emit('saveGitConfig', gitName.value, gitEmail.value, gitDefaultBranch.value)
    emit('toast', 'Settings saved')
  } catch (e) {
    errorMsg.value = String(e)
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <div class="modal-backdrop" @mousedown.self="emit('close')">
    <div class="modal-dialog prefs-dialog" role="dialog" aria-label="Options">
      <div class="modal-header">
        <h2>Options</h2>
        <button type="button" class="close-x" @click="emit('close')">×</button>
      </div>

      <div v-if="errorMsg" class="modal-error">{{ errorMsg }}</div>

      <div class="prefs-body">
        <aside class="prefs-tabs">
          <button
            v-for="t in tabs"
            :key="t.key"
            type="button"
            class="prefs-tab-btn"
            :class="{ active: activeTab === t.key }"
            @click="activeTab = t.key"
          >
            <OcticonIcon :name="t.icon" :size="14" />
            <span>{{ t.label }}</span>
          </button>
        </aside>

        <section class="prefs-content">
          <!-- Accounts Tab -->
          <div v-if="activeTab === 'accounts'" class="tab-panel">
            <h3>GitHub.com</h3>
            <div v-if="dotComAccounts.length === 0" class="cta-box">
              <p>Sign in to your GitHub.com account to access your repositories.</p>
              <button type="button" class="gh-btn gh-btn-primary" @click="emit('dotComSignIn')">
                Sign into GitHub.com
              </button>
            </div>
            <div v-else class="accounts-list">
              <div v-for="acc in dotComAccounts" :key="acc.id" class="account-row">
                <div class="acc-left">
                  <div class="acc-avatar">
                    <img v-if="acc.avatarUrl" :src="acc.avatarUrl" alt="" />
                    <span v-else>{{ getInitials(acc.name || acc.login) }}</span>
                  </div>
                  <div>
                    <div class="acc-name">{{ acc.name }}</div>
                    <div class="acc-login">@{{ acc.login }}</div>
                  </div>
                </div>
                <button type="button" class="gh-btn" @click="emit('logoutAccount', acc.id)">
                  Sign out
                </button>
              </div>
              <button type="button" class="gh-btn" @click="emit('dotComSignIn')">
                Add GitHub.com account
              </button>
            </div>

            <h3 class="section-spacer">GitHub Enterprise</h3>
            <div v-if="enterpriseAccounts.length === 0" class="cta-box">
              <p>If you are using GitHub Enterprise at work, sign in to it to get access to your repositories.</p>
              <button type="button" class="gh-btn gh-btn-primary" @click="emit('enterpriseSignIn')">
                Sign into GitHub Enterprise
              </button>
            </div>
            <div v-else class="accounts-list">
              <div v-for="acc in enterpriseAccounts" :key="acc.id" class="account-row">
                <div class="acc-left">
                  <div class="acc-avatar">{{ getInitials(acc.name || acc.login) }}</div>
                  <div>
                    <div class="acc-name">{{ acc.name }} ({{ acc.htmlUrl }})</div>
                    <div class="acc-login">@{{ acc.login }}</div>
                  </div>
                </div>
                <button type="button" class="gh-btn" @click="emit('logoutAccount', acc.id)">
                  Sign out
                </button>
              </div>
              <button type="button" class="gh-btn" @click="emit('enterpriseSignIn')">
                Add GitHub Enterprise account
              </button>
            </div>

            <h3 class="section-spacer">Bitbucket Cloud</h3>
            <div v-if="bitbucketAccounts.length === 0" class="cta-box">
              <p>Connect your Bitbucket Cloud account with an App Password or token.</p>
              <button type="button" class="gh-btn gh-btn-primary" @click="emit('hostSignIn', 'bitbucket')">
                Connect Bitbucket
              </button>
            </div>
            <div v-else class="accounts-list">
              <div v-for="acc in bitbucketAccounts" :key="acc.id" class="account-row">
                <div class="acc-left">
                  <div class="acc-avatar">{{ getInitials(acc.name || acc.login) }}</div>
                  <div>
                    <div class="acc-name">{{ acc.name }}</div>
                    <div class="acc-login">@{{ acc.login }} · Bitbucket</div>
                  </div>
                </div>
                <button type="button" class="gh-btn" @click="emit('logoutAccount', acc.id)">Sign out</button>
              </div>
              <button type="button" class="gh-btn" @click="emit('hostSignIn', 'bitbucket')">Add Bitbucket account</button>
            </div>

            <h3 class="section-spacer">GitLab (Cloud / Self-Hosted)</h3>
            <div v-if="gitlabAccounts.length === 0" class="cta-box">
              <p>Connect GitLab.com or your self-hosted GitLab server using a Personal Access Token.</p>
              <button type="button" class="gh-btn gh-btn-primary" @click="emit('hostSignIn', 'gitlab')">
                Connect GitLab
              </button>
            </div>
            <div v-else class="accounts-list">
              <div v-for="acc in gitlabAccounts" :key="acc.id" class="account-row">
                <div class="acc-left">
                  <div class="acc-avatar">{{ getInitials(acc.name || acc.login) }}</div>
                  <div>
                    <div class="acc-name">{{ acc.name }} ({{ acc.htmlUrl }})</div>
                    <div class="acc-login">@{{ acc.login }} · GitLab</div>
                  </div>
                </div>
                <button type="button" class="gh-btn" @click="emit('logoutAccount', acc.id)">Sign out</button>
              </div>
              <button type="button" class="gh-btn" @click="emit('hostSignIn', 'gitlab')">Add GitLab account</button>
            </div>

            <h3 class="section-spacer">Azure DevOps</h3>
            <div v-if="azureAccounts.length === 0" class="cta-box">
              <p>Connect your Azure DevOps organization with a Personal Access Token.</p>
              <button type="button" class="gh-btn gh-btn-primary" @click="emit('hostSignIn', 'azure-devops')">
                Connect Azure DevOps
              </button>
            </div>
            <div v-else class="accounts-list">
              <div v-for="acc in azureAccounts" :key="acc.id" class="account-row">
                <div class="acc-left">
                  <div class="acc-avatar">{{ getInitials(acc.name || acc.login) }}</div>
                  <div>
                    <div class="acc-name">{{ acc.name }}</div>
                    <div class="acc-login">{{ acc.htmlUrl }}</div>
                  </div>
                </div>
                <button type="button" class="gh-btn" @click="emit('logoutAccount', acc.id)">Sign out</button>
              </div>
              <button type="button" class="gh-btn" @click="emit('hostSignIn', 'azure-devops')">Add Azure DevOps account</button>
            </div>
          </div>

          <!-- Integrations Tab -->
          <div v-else-if="activeTab === 'integrations'" class="tab-panel">
            <h3>Applications</h3>
            <label class="form-field">
              <span>External editor</span>
              <select v-model="draft.externalEditor" class="gh-select">
                <option v-for="ed in availableEditors" :key="ed.id" :value="ed.name">
                  {{ ed.name }}
                </option>
              </select>
            </label>
            <label class="checkbox-row">
              <input v-model="draft.useCustomEditor" type="checkbox" />
              <span>Use custom editor command</span>
            </label>
            <div v-if="draft.useCustomEditor" class="sub-box">
              <label class="form-field">
                <span>Executable path</span>
                <div class="path-picker">
                  <input v-model="draft.customEditorPath" type="text" class="gh-input" placeholder="/usr/bin/code" />
                  <button type="button" class="gh-btn" @click="pickCustomPath('editor')">Browse</button>
                </div>
              </label>
              <label class="form-field">
                <span>Arguments (optional, use %TARGET_PATH% or $path for target folder/file)</span>
                <input v-model="draft.customEditorArgs" type="text" class="gh-input" placeholder="%TARGET_PATH%" />
              </label>
            </div>

            <h3 class="section-spacer">Shell</h3>
            <label class="form-field">
              <span>Shell</span>
              <select v-model="draft.shell" class="gh-select">
                <option v-for="sh in availableShells" :key="sh.id" :value="sh.name">
                  {{ sh.name }}
                </option>
              </select>
            </label>
            <label class="checkbox-row">
              <input v-model="draft.useCustomShell" type="checkbox" />
              <span>Use custom shell command</span>
            </label>
            <div v-if="draft.useCustomShell" class="sub-box">
              <label class="form-field">
                <span>Executable path</span>
                <div class="path-picker">
                  <input v-model="draft.customShellPath" type="text" class="gh-input" placeholder="/usr/bin/kitty" />
                  <button type="button" class="gh-btn" @click="pickCustomPath('shell')">Browse</button>
                </div>
              </label>
              <label class="form-field">
                <span>Arguments (optional, use %TARGET_PATH% or $path for repository folder)</span>
                <input v-model="draft.customShellArgs" type="text" class="gh-input" placeholder="--working-directory %TARGET_PATH%" />
              </label>
            </div>

            <h3 class="section-spacer">External Diff &amp; Merge Tools</h3>
            <label class="form-field">
              <span>External Diff Tool (blank = Auto-detect meld / kdiff3 / code)</span>
              <input v-model="draft.externalDiffTool" type="text" class="gh-input" placeholder="meld, kdiff3, code --diff, opendiff..." />
            </label>
            <label class="form-field">
              <span>External Merge Tool (blank = Auto-detect git mergetool / meld / kdiff3)</span>
              <input v-model="draft.externalMergeTool" type="text" class="gh-input" placeholder="meld, kdiff3, code --wait..." />
            </label>
          </div>

          <!-- Copilot Tab -->
          <div v-else-if="activeTab === 'copilot'" class="tab-panel">
            <h3>GitHub Copilot in Desktop</h3>
            <p class="muted-note">
              Sign in with a GitHub account that has Copilot access to enable commit message suggestions and conflict insights when online.
            </p>
            <div v-if="accounts.length === 0" class="cta-box">
              <p>No GitHub account connected yet.</p>
              <button type="button" class="gh-btn gh-btn-primary" @click="activeTab = 'accounts'">
                Go to Accounts
              </button>
            </div>
            <div v-else class="cta-box">
              <p>Connected as <strong>@{{ accounts[0].login }}</strong>.</p>
            </div>
          </div>

          <!-- Git Tab -->
          <div v-else-if="activeTab === 'git'" class="tab-panel">
            <h3>Git Config</h3>
            <label class="form-field">
              <span>Name</span>
              <input v-model="gitName" type="text" class="gh-input" placeholder="Your Name" />
            </label>
            <label class="form-field">
              <span>Email</span>
              <input v-model="gitEmail" type="email" class="gh-input" placeholder="you@example.com" />
            </label>
            <label class="form-field">
              <span>Default branch name for new repositories</span>
              <input v-model="gitDefaultBranch" type="text" class="gh-input" placeholder="main" />
            </label>
            <p v-if="globalGitConfig.gitVersion" class="muted-note">
              System Git: {{ globalGitConfig.gitVersion }}
            </p>
          </div>

          <!-- Appearance Tab -->
          <div v-else-if="activeTab === 'appearance'" class="tab-panel">
            <h3>UI Design</h3>
            <div class="style-grid">
              <label
                v-for="opt in UI_STYLE_OPTIONS"
                :key="opt.id"
                class="style-card"
                :class="{ selected: draft.uiStyle === opt.id }"
              >
                <input v-model="draft.uiStyle" type="radio" :value="opt.id" />
                <div class="style-mini" :class="`style-mini-${opt.id}`">
                  <div class="mini-bar" />
                  <div class="mini-cols">
                    <div class="mini-side" />
                    <div class="mini-main">
                      <span class="mini-pill" />
                      <span class="mini-block" />
                    </div>
                  </div>
                </div>
                <div class="style-meta">
                  <strong>{{ opt.label }}</strong>
                  <span>{{ opt.description }}</span>
                </div>
              </label>
            </div>

            <div
              class="brutal-corners-panel"
              :class="{ disabled: draft.uiStyle !== 'neo-brutalism' }"
            >
              <div class="brutal-corners-header">
                <strong>Neo-Brutalism Section Corners</strong>
                <span class="muted-note">
                  {{
                    draft.uiStyle === 'neo-brutalism'
                      ? 'Choose rounded or sharp (siku) corners for sections'
                      : 'Select Neo-Brutalism above to enable this option'
                  }}
                </span>
              </div>
              <div class="brutal-check-group" role="group" aria-label="Neo-Brutalism section corners">
                <button
                  type="button"
                  class="brutal-check-btn"
                  :class="{ checked: draft.neoBrutalismCorners !== 'sharp' }"
                  :disabled="draft.uiStyle !== 'neo-brutalism'"
                  @click="draft.neoBrutalismCorners = 'rounded'"
                >
                  <span class="check-indicator">
                    <span v-if="draft.neoBrutalismCorners !== 'sharp'">✓</span>
                  </span>
                  <span>Rounded</span>
                </button>
                <button
                  type="button"
                  class="brutal-check-btn"
                  :class="{ checked: draft.neoBrutalismCorners === 'sharp' }"
                  :disabled="draft.uiStyle !== 'neo-brutalism'"
                  @click="draft.neoBrutalismCorners = 'sharp'"
                >
                  <span class="check-indicator">
                    <span v-if="draft.neoBrutalismCorners === 'sharp'">✓</span>
                  </span>
                  <span>Siku (Sharp)</span>
                </button>
              </div>
            </div>

            <h3 class="mt-16">Color Theme</h3>
            <div class="theme-system-row">
              <label class="palette-card system-card" :class="{ selected: draft.theme === 'system' }">
                <input v-model="draft.theme" type="radio" value="system" />
                <div class="palette-dots">
                  <span class="palette-dot" style="background-color: #ffffff" />
                  <span class="palette-dot" style="background-color: #24292e" />
                  <span class="palette-dot" style="background-color: #0366d6" />
                </div>
                <div class="palette-info">
                  <span class="palette-name">System</span>
                  <span class="palette-tone">Auto Light / Dark</span>
                </div>
              </label>
            </div>

            <div v-for="section in colorThemeGroups" :key="section.group" class="theme-group">
              <div class="theme-group-title">{{ section.group }}</div>
              <div class="palette-grid">
                <label
                  v-for="preset in section.themes"
                  :key="preset.id"
                  class="palette-card"
                  :class="{ selected: draft.theme === preset.id }"
                >
                  <input v-model="draft.theme" type="radio" :value="preset.id" />
                  <div class="palette-dots">
                    <span
                      v-for="(swatchColor, idx) in preset.preview"
                      :key="idx"
                      class="palette-dot"
                      :style="{ backgroundColor: swatchColor }"
                    />
                  </div>
                  <div class="palette-info">
                    <span class="palette-name">{{ preset.name }}</span>
                    <span class="palette-tone">{{ preset.isDark ? 'Dark' : 'Light' }}</span>
                  </div>
                </label>
              </div>
            </div>

            <h3 class="section-spacer">Interface Size</h3>
            <label class="form-field">
              <span>Interface scale</span>
              <select v-model.number="draft.interfaceScale" class="gh-select" aria-label="Interface scale">
                <option v-for="pct in interfaceScaleOptions" :key="pct" :value="pct">
                  {{ pct === 100 ? '100% (default)' : `${pct}%` }}
                </option>
              </select>
            </label>
            <p class="muted-note">
              Resize the entire application interface by percentage. You can also use Ctrl+=, Ctrl+-, and Ctrl+0.
            </p>

            <h3 class="section-spacer">Section &amp; Menu Gap</h3>
            <div class="gap-control-row">
              <label class="form-field gap-select-field">
                <span>Gap size</span>
                <select v-model.number="draft.sectionGap" class="gh-select" aria-label="Section gap">
                  <option v-for="px in sectionGapPresets" :key="px" :value="px">
                    {{ px === 12 ? '12px (default)' : `${px}px` }}
                  </option>
                </select>
              </label>
              <div class="gap-slider-wrap">
                <input
                  v-model.number="draft.sectionGap"
                  type="range"
                  min="4"
                  max="24"
                  step="2"
                  aria-label="Adjust section gap slider"
                />
                <span class="gap-value-badge">{{ draft.sectionGap }}px</span>
              </div>
            </div>
            <p class="muted-note">
              Controls uniform spacing between panels, menus, sidebars, and setting sections.
            </p>

            <h3 class="section-spacer">Formatting &amp; Diff</h3>
            <label class="checkbox-row">
              <input v-model="draft.preferAbsoluteDates" type="checkbox" />
              <span>Prefer absolute dates over relative</span>
            </label>
            <label class="form-field">
              <span>Diff tab size</span>
              <select v-model.number="draft.tabSize" class="gh-select">
                <option v-for="n in [1, 2, 3, 4, 5, 6, 8, 10, 12]" :key="n" :value="n">
                  {{ n === 4 ? '4 (default)' : n }}
                </option>
              </select>
            </label>
          </div>

          <!-- Network & Proxy Tab -->
          <div v-else-if="activeTab === 'network'" class="tab-panel">
            <h3>HTTP / SOCKS Proxy Settings</h3>
            <label class="form-field">
              <span>Proxy Mode</span>
              <select v-model="draft.proxyMode" class="gh-select">
                <option value="none">Direct connection (No proxy)</option>
                <option value="http">Manual HTTP/HTTPS Proxy</option>
                <option value="socks5">Manual SOCKS5 Proxy</option>
              </select>
            </label>
            <div v-if="draft.proxyMode === 'http' || draft.proxyMode === 'socks5'" class="sub-box">
              <label class="form-field">
                <span>Proxy Host</span>
                <input v-model="draft.proxyHost" type="text" class="gh-input" placeholder="127.0.0.1 or proxy.company.com" />
              </label>
              <label class="form-field">
                <span>Proxy Port</span>
                <input v-model="draft.proxyPort" type="text" class="gh-input" placeholder="8080" />
              </label>
              <label class="form-field">
                <span>Proxy Username (optional)</span>
                <input v-model="draft.proxyUsername" type="text" class="gh-input" />
              </label>
              <label class="form-field">
                <span>Proxy Password (optional)</span>
                <input v-model="draft.proxyPassword" type="password" class="gh-input" />
              </label>
            </div>
            <h3 class="section-spacer">SSL / TLS Verification</h3>
            <label class="checkbox-row">
              <input v-model="draft.sslVerify" type="checkbox" />
              <span>Verify SSL certificates (uncheck only for trusted self-signed corporate proxies)</span>
            </label>
          </div>

          <!-- Custom Actions Tab -->
          <div v-else-if="activeTab === 'custom-actions'" class="tab-panel">
            <h3>Custom Actions</h3>
            <p class="muted-note">
              Define reusable scripts or commands. Available variables: <code>$REPO</code>, <code>$FILE</code>, <code>$SHA</code>, <code>$BRANCH</code>.
            </p>
            <div class="sub-box" style="margin-bottom: 12px">
              <label class="form-field">
                <span>Menu caption</span>
                <input v-model="newActionName" type="text" class="gh-input" placeholder="e.g., Run Tests on Branch" />
              </label>
              <label class="form-field">
                <span>Script / Executable</span>
                <input v-model="newActionCommand" type="text" class="gh-input" placeholder="npm test --prefix $REPO" />
              </label>
              <label class="form-field">
                <span>Parameters (optional)</span>
                <input v-model="newActionArgs" type="text" class="gh-input" placeholder="$FILE $SHA" />
              </label>
              <label class="checkbox-row">
                <input v-model="newActionShowOutput" type="checkbox" />
                <span>Show command output after execution</span>
              </label>
              <div>
                <button type="button" class="gh-btn gh-btn-primary" @click="addCustomAction">
                  Add Custom Action
                </button>
              </div>
            </div>
            <div v-if="(draft.customActions ?? []).length === 0" class="muted-note">No custom actions configured yet.</div>
            <div v-else class="accounts-list">
              <div v-for="act in draft.customActions" :key="act.id" class="account-row">
                <div>
                  <div class="acc-name">{{ act.name }}</div>
                  <div class="acc-login">{{ act.command }} {{ act.args }}</div>
                </div>
                <button type="button" class="gh-btn" @click="removeCustomAction(act.id)">Delete</button>
              </div>
            </div>
          </div>

          <!-- Notifications Tab -->
          <div v-else-if="activeTab === 'notifications'" class="tab-panel">
            <h3>Notifications</h3>
            <label class="checkbox-row">
              <input v-model="draft.notificationsEnabled" type="checkbox" />
              <span>Enable desktop notifications for pull requests and sync events</span>
            </label>
          </div>

          <!-- Prompts Tab -->
          <div v-else-if="activeTab === 'prompts'" class="tab-panel">
            <h3>Show a confirmation dialog before…</h3>
            <label class="checkbox-row">
              <input v-model="draft.confirmRepositoryRemoval" type="checkbox" />
              <span>Removing repositories</span>
            </label>
            <label class="checkbox-row">
              <input v-model="draft.confirmDiscardChanges" type="checkbox" />
              <span>Discarding changes</span>
            </label>
            <label class="checkbox-row">
              <input v-model="draft.confirmDiscardStash" type="checkbox" />
              <span>Discarding stash</span>
            </label>
            <label class="checkbox-row">
              <input v-model="draft.confirmCheckoutCommit" type="checkbox" />
              <span>Checking out a commit</span>
            </label>
            <label class="checkbox-row">
              <input v-model="draft.confirmForcePush" type="checkbox" />
              <span>Force pushing</span>
            </label>
            <label class="checkbox-row">
              <input v-model="draft.confirmUndoCommit" type="checkbox" />
              <span>Undoing a commit</span>
            </label>
            <label class="checkbox-row">
              <input v-model="draft.showCommitLengthWarning" type="checkbox" />
              <span>Show commit summary length warning (&gt; 50 chars)</span>
            </label>

            <h3 class="section-spacer">If I have changes and I switch branches…</h3>
            <select v-model="draft.uncommittedChangesStrategy" class="gh-select">
              <option value="ask">Ask me where I want the changes to go</option>
              <option value="stash">Always stash and restore changes on current branch</option>
              <option value="leave">Always bring my changes to the new branch</option>
            </select>
          </div>

          <!-- Advanced Tab -->
          <div v-else-if="activeTab === 'advanced'" class="tab-panel">
            <h3>Background updates &amp; privacy</h3>
            <label class="checkbox-row">
              <input v-model="draft.repositoryIndicatorsEnabled" type="checkbox" />
              <span>Show status indicators in repository list</span>
            </label>
            <label class="checkbox-row">
              <input v-model="draft.optOutUsageTracking" type="checkbox" />
              <span>Opt out of usage tracking</span>
            </label>
          </div>

          <!-- Accessibility Tab -->
          <div v-else-if="activeTab === 'accessibility'" class="tab-panel">
            <h3>Accessibility</h3>
            <label class="checkbox-row">
              <input v-model="draft.underlineLinks" type="checkbox" />
              <span>Underline links</span>
            </label>
            <label class="checkbox-row">
              <input v-model="draft.showDiffCheckMarks" type="checkbox" />
              <span>Show diff check marks</span>
            </label>
          </div>

          <!-- Shortcuts Tab (Fixed / Read-only) -->
          <div v-else-if="activeTab === 'shortcuts'" class="tab-panel">
            <div class="shortcuts-lock-banner">
              <OcticonIcon name="lock" :size="14" />
              <span>Keyboard shortcuts are fixed and cannot be changed.</span>
            </div>

            <div
              v-for="group in SHORTCUT_GROUPS"
              :key="group.title"
              class="shortcut-group"
            >
              <div class="theme-group-title">{{ group.title }}</div>
              <div class="shortcut-rows">
                <div
                  v-for="item in group.items"
                  :key="item.description"
                  class="shortcut-row"
                >
                  <span class="shortcut-desc">{{ item.description }}</span>
                  <span class="shortcut-keys">
                    <template v-for="(k, ki) in item.keys" :key="`${item.description}-${ki}`">
                      <span v-if="ki > 0" class="shortcut-plus">+</span>
                      <kbd class="shortcut-kbd">{{ k }}</kbd>
                    </template>
                  </span>
                </div>
              </div>
            </div>
          </div>
        </section>
      </div>

      <div class="modal-footer">
        <button type="button" class="gh-btn" @click="emit('close')">Close</button>
        <button type="button" class="gh-btn gh-btn-primary" :disabled="saving" @click="saveSettings">
          Save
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
  z-index: 80;
}

.prefs-dialog {
  width: 740px;
  max-width: 94vw;
  height: 590px;
  max-height: 90vh;
  background-color: var(--box-background-color);
  border: 1px solid var(--box-border-color);
  border-radius: 8px;
  box-shadow: var(--base-box-shadow);
  display: flex;
  flex-direction: column;
  overflow: hidden;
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
  color: var(--text-secondary-color);
  font-size: 20px;
  cursor: pointer;
  line-height: 1;
}

.close-x:hover {
  color: var(--text-color);
}

.modal-error {
  padding: 8px 16px;
  background-color: var(--form-error-background);
  color: var(--form-error-text-color);
}

.prefs-body {
  display: flex;
  flex: 1;
  min-height: 0;
}

.prefs-tabs {
  width: 170px;
  border-right: 1px solid var(--box-border-color);
  background-color: var(--box-alt-background-color);
  padding: 8px;
  display: flex;
  flex-direction: column;
  gap: 2px;
  overflow-y: auto;
}

.prefs-tab-btn {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 10px;
  border: none;
  border-radius: 6px;
  background: transparent;
  color: var(--text-color);
  cursor: pointer;
  text-align: left;
}

.prefs-tab-btn:hover {
  background-color: var(--box-hover-background-color);
}

.prefs-tab-btn.active {
  background-color: var(--box-selected-active-background-color);
  color: var(--box-selected-active-text-color);
}

.prefs-content {
  flex: 1;
  padding: 16px 20px;
  overflow-y: auto;
}

.tab-panel {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.tab-panel h3 {
  margin: 0 0 4px 0;
  font-size: 13px;
}

.section-spacer {
  margin-top: 12px !important;
}

.cta-box {
  padding: 12px;
  border: 1px solid var(--box-border-color);
  border-radius: 6px;
  background-color: var(--box-alt-background-color);
}

.cta-box p {
  margin: 0 0 10px 0;
  color: var(--text-secondary-color);
}

.accounts-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.account-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 8px 10px;
  border: 1px solid var(--box-border-color);
  border-radius: 6px;
}

.acc-left {
  display: flex;
  align-items: center;
  gap: 10px;
}

.acc-avatar {
  width: 30px;
  height: 30px;
  border-radius: 50%;
  background-color: #0366d6;
  color: #ffffff;
  font-weight: 600;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
}

.acc-avatar img {
  width: 100%;
  height: 100%;
}

.acc-name {
  font-weight: 600;
}

.acc-login,
.muted-note {
  font-size: 11px;
  color: var(--text-secondary-color);
}

.form-field {
  display: flex;
  flex-direction: column;
  gap: 5px;
  font-weight: 600;
}

.checkbox-row {
  display: flex;
  align-items: center;
  gap: 8px;
  cursor: pointer;
}

.path-picker {
  display: flex;
  gap: 6px;
}

.style-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 10px;
}

.style-card {
  position: relative;
  border: 1px solid var(--box-border-color);
  border-radius: 8px;
  background-color: var(--box-alt-background-color);
  color: var(--text-color);
  padding: 10px;
  display: flex;
  flex-direction: column;
  gap: 8px;
  cursor: pointer;
}

.brutal-corners-panel {
  border: 1px solid var(--box-border-color);
  border-radius: 8px;
  background-color: var(--box-alt-background-color);
  padding: 10px 12px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
}

.brutal-corners-panel.disabled {
  opacity: 0.55;
}

.brutal-corners-header {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.brutal-corners-header strong {
  font-size: 12px;
}

.brutal-check-group {
  display: flex;
  align-items: center;
  gap: 8px;
}

.brutal-check-btn {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  padding: 6px 11px;
  border-radius: 6px;
  border: 1px solid var(--box-border-color);
  background-color: var(--box-background-color);
  color: var(--text-color);
  font-weight: 600;
  font-size: 12px;
  cursor: pointer;
}

.brutal-check-btn:disabled {
  cursor: not-allowed;
}

.brutal-check-btn.checked {
  border-color: var(--focus-color);
  background-color: var(--box-selected-background-color);
}

.check-indicator {
  width: 15px;
  height: 15px;
  border-radius: 3px;
  border: 1.5px solid var(--text-secondary-color);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 11px;
  line-height: 1;
}

.brutal-check-btn.checked .check-indicator {
  background-color: var(--button-background);
  border-color: var(--button-background);
  color: var(--button-text-color);
}

.style-card input,
.palette-card input {
  position: absolute;
  opacity: 0;
  pointer-events: none;
}

.style-card.selected,
.palette-card.selected {
  border-color: var(--focus-color);
  box-shadow: 0 0 0 1px var(--focus-color);
}

.style-mini {
  height: 56px;
  padding: 5px;
  background-color: var(--canvas-background-color, var(--background-color));
  border: 1px solid var(--box-border-color);
  border-radius: 6px;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.style-mini-modern {
  border-radius: 10px;
}

.style-mini-neo-brutalism {
  border-radius: 3px;
  border: 2px solid var(--brutal-border-color, #111827);
  box-shadow: 2px 2px 0 var(--brutal-shadow-color, #111827);
}

.mini-bar {
  height: 9px;
  background-color: var(--toolbar-background-color);
  border-radius: 3px;
}

.style-mini-modern .mini-bar {
  border-radius: 999px;
}

.style-mini-neo-brutalism .mini-bar {
  border: 1.5px solid var(--brutal-border-color, #111827);
  border-radius: 2px;
}

.mini-cols {
  flex: 1;
  display: flex;
  gap: 4px;
}

.mini-side {
  width: 28%;
  background-color: var(--box-background-color);
  border-radius: 3px;
  border: 1px solid var(--box-border-color);
}

.style-mini-modern .mini-side {
  border-radius: 7px;
}

.style-mini-neo-brutalism .mini-side {
  border: 1.5px solid var(--brutal-border-color, #111827);
  border-radius: 2px;
}

.mini-main {
  flex: 1;
  background-color: var(--box-background-color);
  border-radius: 3px;
  border: 1px solid var(--box-border-color);
  padding: 4px;
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.style-mini-modern .mini-main {
  border-radius: 7px;
}

.style-mini-neo-brutalism .mini-main {
  border: 1.5px solid var(--brutal-border-color, #111827);
  border-radius: 2px;
}

.mini-pill {
  width: 44%;
  height: 7px;
  background-color: var(--button-background);
  border-radius: 3px;
}

.style-mini-modern .mini-pill {
  border-radius: 999px;
}

.mini-block {
  flex: 1;
  background-color: var(--box-alt-background-color);
  border-radius: 2px;
}

.style-meta {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.style-meta strong {
  font-size: 12px;
}

.style-meta span {
  font-size: 11px;
  color: var(--text-secondary-color);
  line-height: 1.3;
}

.theme-system-row {
  margin-bottom: 10px;
}

.theme-group {
  margin-top: 10px;
}

.theme-group-title {
  font-size: 11px;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  color: var(--text-secondary-color);
  margin-bottom: 6px;
}

.palette-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}

.palette-card {
  position: relative;
  border: 1px solid var(--box-border-color);
  border-radius: 6px;
  background-color: var(--box-alt-background-color);
  color: var(--text-color);
  padding: 8px 10px;
  display: flex;
  align-items: center;
  gap: 10px;
  cursor: pointer;
}

.palette-card.system-card {
  max-width: calc(50% - 4px);
}

.palette-dots {
  display: flex;
  align-items: center;
  gap: 3px;
  flex-shrink: 0;
}

.palette-dot {
  width: 12px;
  height: 12px;
  border-radius: 50%;
  border: 1px solid rgba(128, 128, 128, 0.35);
}

.palette-info {
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.palette-name {
  font-size: 12px;
  font-weight: 600;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.palette-tone {
  font-size: 10px;
  color: var(--text-secondary-color);
}

.gap-control-row {
  display: flex;
  align-items: flex-end;
  gap: var(--section-gap, 12px);
  flex-wrap: wrap;
}

.gap-select-field {
  min-width: 170px;
}

.gap-slider-wrap {
  flex: 1;
  min-width: 180px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding-bottom: 4px;
}

.gap-slider-wrap input[type='range'] {
  flex: 1;
  accent-color: var(--button-background);
}

.gap-value-badge {
  min-width: 38px;
  text-align: right;
  font-size: 12px;
  font-weight: 600;
  color: var(--text-color);
}

.shortcuts-lock-banner {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 10px;
  border: 1px solid var(--box-border-color);
  border-radius: 6px;
  background-color: var(--box-alt-background-color);
  color: var(--text-secondary-color);
  font-size: 12px;
}

.shortcut-group {
  display: flex;
  flex-direction: column;
  margin-top: 4px;
}

.shortcut-rows {
  border: 1px solid var(--box-border-color);
  border-radius: 6px;
  overflow: hidden;
}

.shortcut-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 6px 10px;
  border-bottom: 1px solid var(--box-border-color);
  background-color: var(--box-background-color);
}

.shortcut-row:last-child {
  border-bottom: none;
}

.shortcut-desc {
  font-size: 12px;
  color: var(--text-color);
}

.shortcut-keys {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  flex-shrink: 0;
  user-select: none;
}

.shortcut-plus {
  font-size: 10px;
  color: var(--text-secondary-color);
}

.shortcut-kbd {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 22px;
  padding: 2px 6px;
  border: 1px solid var(--box-border-contrast-color);
  border-radius: 4px;
  background-color: var(--box-alt-background-color);
  color: var(--text-color);
  font-family: var(--font-family-monospace);
  font-size: 11px;
  font-weight: 600;
  line-height: 1.2;
}

.modal-footer {
  padding: 10px 16px;
  border-top: 1px solid var(--box-border-color);
  background-color: var(--box-alt-background-color);
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
}
</style>
