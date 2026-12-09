<script setup lang="ts">
import { shallowRef, computed } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import OcticonIcon from './OcticonIcon.vue'
import appLogoUrl from '../assets/app-logo.png'
import type { Account, GlobalGitConfig } from '../types/desktop'

type WelcomeStep = 'start' | 'dotcom' | 'enterprise' | 'configure-git'

const props = defineProps<{
  accounts: readonly Account[]
  globalGitConfig: GlobalGitConfig
}>()

const emit = defineEmits<{
  authenticated: [account: Account]
  saveGitConfig: [name: string, email: string]
  finish: []
}>()

const step = shallowRef<WelcomeStep>('start')
const exiting = shallowRef(false)
const enterpriseAddress = shallowRef('')
const enterpriseEndpoint = shallowRef('')
const enterpriseHtmlUrl = shallowRef('')
const enterpriseStep = shallowRef<'address' | 'auth'>('address')
const tokenInput = shallowRef('')
const loading = shallowRef(false)
const error = shallowRef<string | null>(null)
const browserOpened = shallowRef(false)

const gitName = shallowRef(props.globalGitConfig.userName)
const gitEmail = shallowRef(props.globalGitConfig.userEmail)

const primaryAccount = computed(() => props.accounts[0] ?? null)

function openExternal(url: string) {
  invoke('open_external_url', { url }).catch(() => {})
}

function goDotCom() {
  error.value = null
  tokenInput.value = ''
  browserOpened.value = false
  step.value = 'dotcom'
}

function goEnterprise() {
  error.value = null
  enterpriseAddress.value = ''
  tokenInput.value = ''
  enterpriseStep.value = 'address'
  browserOpened.value = false
  step.value = 'enterprise'
}

function goConfigureGit() {
  error.value = null
  if (!gitName.value && primaryAccount.value) {
    gitName.value = primaryAccount.value.name || primaryAccount.value.login
  }
  if (!gitEmail.value && primaryAccount.value) {
    gitEmail.value = primaryAccount.value.email
  }
  step.value = 'configure-git'
}

function openDotComBrowser() {
  browserOpened.value = true
  openExternal(
    'https://github.com/settings/tokens/new?scopes=repo,user,workflow&description=Valonsy'
  )
}

function openEnterpriseBrowser() {
  browserOpened.value = true
  const base = enterpriseHtmlUrl.value.replace(/\/+$/, '')
  openExternal(
    `${base}/settings/tokens/new?scopes=repo,user,workflow&description=Valonsy`
  )
}

async function submitEnterpriseAddress() {
  error.value = null
  loading.value = true
  try {
    const [apiUrl, htmlUrl, isDotCom] = await invoke<[string, string, boolean]>(
      'validate_enterprise_url',
      { url: enterpriseAddress.value }
    )
    if (isDotCom) {
      step.value = 'dotcom'
      return
    }
    enterpriseEndpoint.value = apiUrl
    enterpriseHtmlUrl.value = htmlUrl
    enterpriseStep.value = 'auth'
  } catch (e) {
    error.value = String(e)
  } finally {
    loading.value = false
  }
}

async function submitToken(isEnterprise: boolean) {
  error.value = null
  loading.value = true
  try {
    const endpoint = isEnterprise ? enterpriseEndpoint.value : 'https://api.github.com'
    const htmlUrl = isEnterprise ? enterpriseHtmlUrl.value : 'https://github.com'
    const account = await invoke<Account>('authenticate_with_token', {
      endpoint,
      htmlUrl,
      token: tokenInput.value,
      isEnterprise,
    })
    emit('authenticated', account)
    if (!gitName.value) gitName.value = account.name || account.login
    if (!gitEmail.value) gitEmail.value = account.email
    step.value = 'configure-git'
  } catch (e) {
    error.value = String(e)
  } finally {
    loading.value = false
  }
}

function handleFinishGit() {
  emit('saveGitConfig', gitName.value, gitEmail.value)
  exiting.value = true
  window.setTimeout(() => {
    emit('finish')
  }, 250)
}
</script>

<template>
  <div id="welcome" :class="['welcome-view', { exiting }]">
    <div class="welcome-left">
      <div class="welcome-content">
        <section v-if="step === 'start'" class="welcome-section">
          <div class="welcome-brand-badge">
            <img :src="appLogoUrl" alt="Valonsy logo" class="welcome-brand-logo" />
          </div>
          <h1 class="welcome-title">
            Welcome to <span>Valonsy</span>
          </h1>
          <p class="welcome-text">
            Valonsy is a seamless way to contribute to projects on GitHub and GitHub Enterprise. Sign in below to get started with your existing projects.
          </p>

          <div class="welcome-main-buttons">
            <button type="button" class="gh-btn gh-btn-primary welcome-btn" @click="goDotCom">
              <span>Sign in to GitHub.com</span>
              <OcticonIcon name="link-external" />
            </button>
            <button type="button" class="gh-btn welcome-btn" @click="goEnterprise">
              Sign in to GitHub Enterprise
            </button>
          </div>

          <div class="skip-action-container">
            <p class="welcome-text">
              New to GitHub?
              <button
                type="button"
                class="link-btn create-account-link"
                @click="openExternal('https://github.com/join')"
              >
                Create your free account.
              </button>
            </p>
            <button type="button" class="link-btn skip-button" @click="goConfigureGit">
              Skip this step
            </button>
          </div>

          <div class="start-footer">
            <p>
              By creating an account, you agree to the
              <button type="button" class="link-btn" @click="openExternal('https://github.com/site/terms')">
                Terms of Service
              </button>.
              For more information about GitHub's privacy practices, see the
              <button type="button" class="link-btn" @click="openExternal('https://github.com/site/privacy')">
                GitHub Privacy Statement
              </button>.
            </p>
          </div>
        </section>

        <section v-else-if="step === 'dotcom'" class="welcome-section">
          <h1 class="welcome-title">Sign in to GitHub.com</h1>
          <p class="welcome-text">
            Your browser can generate a personal access token with <code>repo</code>, <code>user</code>, and <code>workflow</code> scopes, then paste it below to connect your account on Linux.
          </p>

          <div v-if="error" class="welcome-error">{{ error }}</div>

          <div class="welcome-auth-box">
            <button type="button" class="gh-btn gh-btn-primary" @click="openDotComBrowser">
              <OcticonIcon name="link-external" />
              <span>{{ browserOpened ? 'Re-open GitHub in browser' : 'Continue with browser' }}</span>
            </button>

            <label class="field-label">
              <span>Access token</span>
              <input
                v-model="tokenInput"
                type="password"
                class="gh-input"
                placeholder="ghp_... or github_pat_..."
                @keydown.enter="submitToken(false)"
              />
            </label>

            <div class="welcome-actions">
              <button
                type="button"
                class="gh-btn gh-btn-primary"
                :disabled="loading || !tokenInput.trim()"
                @click="submitToken(false)"
              >
                {{ loading ? 'Signing in…' : 'Sign in' }}
              </button>
              <button type="button" class="gh-btn" @click="step = 'start'">Cancel</button>
            </div>
          </div>
        </section>

        <section v-else-if="step === 'enterprise'" class="welcome-section">
          <h1 class="welcome-title">Sign in to your GitHub Enterprise</h1>

          <div v-if="error" class="welcome-error">{{ error }}</div>

          <form
            v-if="enterpriseStep === 'address'"
            class="welcome-auth-box"
            @submit.prevent="submitEnterpriseAddress"
          >
            <label class="field-label">
              <span>Enterprise address</span>
              <input
                v-model="enterpriseAddress"
                type="text"
                class="gh-input"
                placeholder="https://example.ghe.com"
                autofocus
              />
            </label>
            <div class="welcome-actions">
              <button
                type="submit"
                class="gh-btn gh-btn-primary"
                :disabled="loading || !enterpriseAddress.trim()"
              >
                {{ loading ? 'Validating…' : 'Continue' }}
              </button>
              <button type="button" class="gh-btn" @click="step = 'start'">Cancel</button>
            </div>
          </form>

          <div v-else class="welcome-auth-box">
            <p class="welcome-text">
              Server: <strong>{{ enterpriseHtmlUrl }}</strong>
            </p>
            <button type="button" class="gh-btn gh-btn-primary" @click="openEnterpriseBrowser">
              <OcticonIcon name="link-external" />
              <span>Sign in using your browser</span>
            </button>
            <label class="field-label">
              <span>Enterprise access token</span>
              <input
                v-model="tokenInput"
                type="password"
                class="gh-input"
                placeholder="Paste your Enterprise token"
                @keydown.enter="submitToken(true)"
              />
            </label>
            <div class="welcome-actions">
              <button
                type="button"
                class="gh-btn gh-btn-primary"
                :disabled="loading || !tokenInput.trim()"
                @click="submitToken(true)"
              >
                {{ loading ? 'Signing in…' : 'Sign in' }}
              </button>
              <button type="button" class="gh-btn" @click="enterpriseStep = 'address'">Back</button>
              <button type="button" class="gh-btn" @click="step = 'start'">Cancel</button>
            </div>
          </div>
        </section>

        <section v-else-if="step === 'configure-git'" class="welcome-section">
          <h1 class="welcome-title">Configure Git</h1>
          <p class="welcome-text">
            This is used to identify the commits you create. Anyone will be able to see this information if you publish commits.
          </p>

          <form class="welcome-auth-box" @submit.prevent="handleFinishGit">
            <label class="field-label">
              <span>Name</span>
              <input v-model="gitName" type="text" class="gh-input" placeholder="Your Name" />
            </label>
            <label class="field-label">
              <span>Email</span>
              <input v-model="gitEmail" type="email" class="gh-input" placeholder="you@example.com" />
            </label>

            <div class="commit-preview-card">
              <div class="commit-preview-title">Example commit</div>
              <div class="commit-preview-row">
                <div class="commit-preview-avatar">{{ (gitName || 'GH').slice(0, 2).toUpperCase() }}</div>
                <div>
                  <div class="commit-preview-msg">Initial commit</div>
                  <div class="commit-preview-meta">
                    <strong>{{ gitName || 'Your Name' }}</strong>
                    &lt;{{ gitEmail || 'you@example.com' }}&gt; committed just now
                  </div>
                </div>
              </div>
            </div>

            <div class="welcome-actions">
              <button type="submit" class="gh-btn gh-btn-primary">Finish</button>
              <button type="button" class="gh-btn" @click="step = 'start'">Cancel</button>
            </div>
          </form>
        </section>
      </div>
    </div>

    <div class="welcome-right">
      <!-- Original geometric vector workspace illustration -->
      <svg
        class="welcome-graphic"
        viewBox="0 0 420 640"
        preserveAspectRatio="xMidYMid meet"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
        aria-hidden="true"
      >
        <circle cx="320" cy="140" r="88" fill="#0366d6" fill-opacity="0.12" />
        <circle cx="110" cy="500" r="110" fill="#28a745" fill-opacity="0.10" />
        <rect x="64" y="190" width="292" height="240" rx="12" fill="var(--box-background-color)" stroke="var(--box-border-color)" stroke-width="1.5" />
        <rect x="84" y="216" width="120" height="12" rx="6" fill="#0366d6" fill-opacity="0.8" />
        <rect x="84" y="246" width="252" height="28" rx="6" fill="var(--diff-add-background-color)" stroke="var(--diff-add-border-color)" />
        <rect x="84" y="284" width="252" height="28" rx="6" fill="var(--diff-delete-background-color)" stroke="var(--diff-delete-border-color)" />
        <rect x="84" y="322" width="212" height="28" rx="6" fill="var(--box-alt-background-color)" />
        <path d="M130 390 C130 365 270 390 270 365" stroke="#0366d6" stroke-width="4" stroke-linecap="round" />
        <circle cx="130" cy="390" r="8" fill="#0366d6" />
        <circle cx="270" cy="365" r="8" fill="#28a745" />
      </svg>
    </div>
  </div>
</template>

<style scoped>
.welcome-view {
  display: flex;
  flex: 1;
  min-height: 0;
  width: 100%;
  background-color: var(--background-color);
  transition: opacity 250ms ease;
}

.welcome-view.exiting {
  opacity: 0;
}

.welcome-left {
  width: 60%;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 40px;
  overflow-y: auto;
}

.welcome-content {
  width: 100%;
  max-width: 520px;
}

.welcome-brand-badge {
  margin-bottom: 14px;
}

.welcome-brand-logo {
  width: 56px;
  height: 56px;
  border-radius: 12px;
}

.welcome-title {
  font-size: 38px;
  font-weight: 300;
  line-height: 1.22;
  margin: 0 0 12px 0;
}

.welcome-title span {
  display: inline-block;
  font-weight: 400;
}

.welcome-text {
  font-size: 14px;
  line-height: 1.5;
  color: var(--text-secondary-color);
  margin: 10px 0;
}

.welcome-main-buttons {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
  margin-top: 28px;
}

.welcome-btn {
  min-height: 36px;
  padding: 8px 18px;
  font-size: 13px;
}

.skip-action-container {
  margin-top: 22px;
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 8px;
}

.create-account-link {
  font-weight: 600;
}

.skip-button {
  font-size: 13px;
}

.start-footer {
  margin-top: 32px;
  padding-top: 16px;
  border-top: 1px solid var(--box-border-color);
  font-size: 11px;
  color: var(--text-secondary-color);
  line-height: 1.5;
}

.welcome-auth-box {
  display: flex;
  flex-direction: column;
  gap: 14px;
  margin-top: 18px;
}

.field-label {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-weight: 600;
}

.welcome-actions {
  display: flex;
  gap: 10px;
  margin-top: 4px;
}

.welcome-error {
  padding: 8px 12px;
  border-radius: 6px;
  background-color: var(--form-error-background);
  border: 1px solid var(--form-error-border-color);
  color: var(--form-error-text-color);
  margin-top: 10px;
}

.commit-preview-card {
  border: 1px solid var(--box-border-color);
  border-radius: 6px;
  padding: 10px 12px;
  background-color: var(--box-alt-background-color);
}

.commit-preview-title {
  font-size: 11px;
  color: var(--text-secondary-color);
  margin-bottom: 6px;
}

.commit-preview-row {
  display: flex;
  align-items: center;
  gap: 10px;
}

.commit-preview-avatar {
  width: 28px;
  height: 28px;
  border-radius: 50%;
  background-color: #0366d6;
  color: #ffffff;
  font-weight: 600;
  font-size: 11px;
  display: flex;
  align-items: center;
  justify-content: center;
}

.commit-preview-msg {
  font-weight: 600;
}

.commit-preview-meta {
  font-size: 11px;
  color: var(--text-secondary-color);
}

.welcome-right {
  width: 40%;
  border-left: 1px solid var(--box-border-color);
  display: flex;
  align-items: center;
  justify-content: center;
  background: linear-gradient(135deg, rgba(3, 102, 214, 0.12), rgba(111, 66, 193, 0.18));
  overflow: hidden;
}

.welcome-graphic {
  width: 100%;
  height: 100%;
  max-height: 100%;
}
</style>
