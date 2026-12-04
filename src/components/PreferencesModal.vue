<script setup lang="ts">
import { computed, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import OcticonIcon from './OcticonIcon.vue'
import { getInitials } from '../utils/format'
import type {
  Account,
  GlobalGitConfig,
  PreferencesState,
  PreferencesTabKey,
  ToolOption,
} from '../types/desktop'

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
  logoutAccount: [accountId: string]
}>()

const activeTab = shallowRef<PreferencesTabKey>(props.initialTab)
const draft = ref<PreferencesState>({ ...props.preferences })
const gitName = shallowRef(props.globalGitConfig.userName)
const gitEmail = shallowRef(props.globalGitConfig.userEmail)
const gitDefaultBranch = shallowRef(props.globalGitConfig.defaultBranch || 'main')
const saving = shallowRef(false)
const errorMsg = shallowRef<string | null>(null)

const baseScalePresets = [75, 80, 90, 100, 110, 125, 150, 175, 200]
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

const tabs: Array<{ key: PreferencesTabKey; label: string; icon: string }> = [
  { key: 'accounts', label: 'Accounts', icon: 'person' },
  { key: 'integrations', label: 'Integrations', icon: 'code' },
  { key: 'copilot', label: 'Copilot', icon: 'mortar-board' },
  { key: 'git', label: 'Git', icon: 'git-commit' },
  { key: 'appearance', label: 'Appearance', icon: 'gear' },
  { key: 'notifications', label: 'Notifications', icon: 'bell' },
  { key: 'prompts', label: 'Prompts', icon: 'alert' },
  { key: 'advanced', label: 'Advanced', icon: 'terminal' },
  { key: 'accessibility', label: 'Accessibility', icon: 'check' },
]

const dotComAccounts = computed(() => props.accounts.filter(a => !a.isEnterprise))
const enterpriseAccounts = computed(() => props.accounts.filter(a => a.isEnterprise))

async function pickCustomPath(target: 'editor' | 'shell') {
  const chosen = await invoke<string | null>('pick_folder_dialog', {
    title: target === 'editor' ? 'Select Custom Editor' : 'Select Custom Shell',
  })
  if (chosen) {
    if (target === 'editor') draft.value.customEditorPath = chosen
    else draft.value.customShellPath = chosen
  }
}

async function saveAndClose() {
  saving.value = true
  errorMsg.value = null
  try {
    emit('savePreferences', { ...draft.value })
    emit('saveGitConfig', gitName.value, gitEmail.value, gitDefaultBranch.value)
    emit('close')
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
            <h3>Theme</h3>
            <div class="theme-grid">
              <label class="theme-card" :class="{ selected: draft.theme === 'light' }">
                <input v-model="draft.theme" type="radio" value="light" />
                <div class="swatch swatch-light">
                  <div class="swatch-bar" />
                  <div class="swatch-body" />
                </div>
                <span>Light</span>
              </label>
              <label class="theme-card" :class="{ selected: draft.theme === 'dark' }">
                <input v-model="draft.theme" type="radio" value="dark" />
                <div class="swatch swatch-dark">
                  <div class="swatch-bar" />
                  <div class="swatch-body" />
                </div>
                <span>Dark</span>
              </label>
              <label class="theme-card" :class="{ selected: draft.theme === 'system' }">
                <input v-model="draft.theme" type="radio" value="system" />
                <div class="swatch swatch-system">
                  <div class="swatch-bar" />
                  <div class="swatch-body" />
                </div>
                <span>System</span>
              </label>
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
        </section>
      </div>

      <div class="modal-footer">
        <button type="button" class="gh-btn" @click="emit('close')">Cancel</button>
        <button type="button" class="gh-btn gh-btn-primary" :disabled="saving" @click="saveAndClose">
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
  width: 680px;
  max-width: 94vw;
  height: 520px;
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

.theme-grid {
  display: flex;
  gap: 12px;
}

.theme-card {
  flex: 1;
  border: 1px solid var(--box-border-color);
  border-radius: 6px;
  background-color: var(--box-alt-background-color);
  color: var(--text-color);
  padding: 10px;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  cursor: pointer;
}

.theme-card.selected {
  border-color: var(--focus-color);
  box-shadow: 0 0 0 1px var(--focus-color);
}

.swatch {
  width: 100%;
  height: 44px;
  border-radius: 4px;
  overflow: hidden;
  border: 1px solid var(--box-border-color);
  display: flex;
  flex-direction: column;
}

.swatch-bar {
  height: 12px;
  background-color: #24292e;
}

.swatch-body {
  flex: 1;
}

.swatch-light .swatch-body {
  background-color: #ffffff;
}

.swatch-dark .swatch-body {
  background-color: #1f2428;
}

.swatch-system .swatch-body {
  background: linear-gradient(90deg, #ffffff 50%, #1f2428 50%);
}

.modal-footer {
  padding: 10px 16px;
  border-top: 1px solid var(--box-border-color);
  background-color: var(--box-alt-background-color);
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
</style>
