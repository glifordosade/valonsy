<script setup lang="ts">
import { shallowRef, computed } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import OcticonIcon from './OcticonIcon.vue'
import appLogoUrl from '../assets/app-logo.png'
import type { Account, GlobalGitConfig, HostProvider } from '../types/desktop'

type WelcomeStep =
  | 'start'
  | 'dotcom'
  | 'enterprise'
  | 'gitlab'
  | 'bitbucket'
  | 'azure-devops'
  | 'configure-git'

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
const hostServerUrl = shallowRef('')
const hostUsername = shallowRef('')
const tokenInput = shallowRef('')
const loading = shallowRef(false)
const error = shallowRef<string | null>(null)
const browserOpened = shallowRef(false)

const gitName = shallowRef(props.globalGitConfig.userName)
const gitEmail = shallowRef(props.globalGitConfig.userEmail)

const primaryAccount = computed(() => props.accounts[0] ?? null)

const LOGO_MOTIF_PATH = [
  'M 256.0 47.0 L 311.9 79.2',
  'M 311.9 79.2 L 311.9 143.8',
  'M 311.9 143.8 L 256.0 176.0',
  'M 256.0 176.0 L 200.1 143.8',
  'M 200.1 143.8 L 200.1 79.2',
  'M 200.1 79.2 L 256.0 47.0',
  'M 256.0 176.0 L 256.0 240.5',
  'M 200.1 272.8 L 144.3 240.5',
  'M 144.3 240.5 L 144.3 176.0',
  'M 144.3 176.0 L 200.1 143.8',
  'M 311.9 143.8 L 367.7 176.0',
  'M 367.7 176.0 L 367.7 240.5',
  'M 367.7 240.5 L 311.9 272.8',
  'M 200.1 208.2 L 256.0 240.5',
  'M 256.0 240.5 L 256.0 305.0',
  'M 256.0 305.0 L 200.1 337.2',
  'M 200.1 337.2 L 144.3 305.0',
  'M 144.3 305.0 L 144.3 240.5',
  'M 144.3 240.5 L 200.1 208.2',
  'M 311.9 208.2 L 367.7 240.5',
  'M 367.7 240.5 L 367.7 305.0',
  'M 367.7 305.0 L 311.9 337.2',
  'M 311.9 337.2 L 256.0 305.0',
  'M 256.0 240.5 L 311.9 208.2',
  'M 200.1 272.8 L 200.1 337.2',
  'M 200.1 337.2 L 144.3 369.5',
  'M 144.3 369.5 L 88.4 337.2',
  'M 88.4 337.2 L 88.4 272.8',
  'M 88.4 272.8 L 144.3 240.5',
  'M 367.7 240.5 L 423.6 272.8',
  'M 423.6 272.8 L 423.6 337.2',
  'M 423.6 337.2 L 367.7 369.5',
  'M 367.7 369.5 L 311.9 337.2',
  'M 311.9 337.2 L 311.9 272.8',
  'M 200.1 337.2 L 256.0 369.5',
  'M 256.0 369.5 L 256.0 434.0',
  'M 256.0 434.0 L 200.1 466.2',
  'M 200.1 466.2 L 144.3 434.0',
  'M 144.3 434.0 L 144.3 369.5',
  'M 367.7 369.5 L 367.7 434.0',
  'M 367.7 434.0 L 311.9 466.2',
  'M 311.9 466.2 L 256.0 434.0',
  'M 256.0 369.5 L 311.9 337.2',
].join(' ')

const hostAuthProviders: Array<{
  step: 'enterprise' | 'gitlab' | 'bitbucket' | 'azure-devops'
  label: string
  subtitle: string
}> = [
  { step: 'enterprise', label: 'GitHub Enterprise', subtitle: 'Self-hosted GitHub' },
  { step: 'gitlab', label: 'GitLab', subtitle: 'GitLab.com or self-hosted' },
  { step: 'bitbucket', label: 'Bitbucket Cloud', subtitle: 'Bitbucket App Password' },
  { step: 'azure-devops', label: 'Azure DevOps', subtitle: 'Azure Repos PAT' },
]

function openExternal(url: string) {
  invoke('open_external_url', { url }).catch(() => {})
}

function goDotCom() {
  error.value = null
  tokenInput.value = ''
  browserOpened.value = false
  step.value = 'dotcom'
}

function goProvider(target: 'enterprise' | 'gitlab' | 'bitbucket' | 'azure-devops') {
  error.value = null
  tokenInput.value = ''
  hostUsername.value = ''
  browserOpened.value = false
  if (target === 'enterprise') {
    enterpriseAddress.value = ''
    enterpriseStep.value = 'address'
  } else if (target === 'gitlab') {
    hostServerUrl.value = 'https://gitlab.com'
  } else {
    hostServerUrl.value = ''
  }
  step.value = target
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

function openHostTokenBrowser(provider: 'gitlab' | 'bitbucket') {
  browserOpened.value = true
  if (provider === 'gitlab') {
    const raw = (hostServerUrl.value.trim() || 'https://gitlab.com').replace(/\/+$/, '')
    const base = /^https?:\/\//i.test(raw) ? raw : `https://${raw}`
    openExternal(`${base}/-/user_settings/personal_access_tokens`)
  } else {
    openExternal('https://bitbucket.org/account/settings/app-passwords/')
  }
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

async function submitHostAuth(provider: Extract<HostProvider, 'gitlab' | 'bitbucket' | 'azure-devops'>) {
  error.value = null
  loading.value = true
  try {
    const account = await invoke<Account>('authenticate_host_account', {
      provider,
      serverUrl: hostServerUrl.value.trim() || null,
      username: hostUsername.value.trim(),
      token: tokenInput.value,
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
    <!-- Non-repeating giant half-cropped background motif matching app logo -->
    <div class="welcome-motif-layer" aria-hidden="true">
      <svg
        class="welcome-motif-svg"
        viewBox="0 0 512 512"
        xmlns="http://www.w3.org/2000/svg"
      >
        <path
          :d="LOGO_MOTIF_PATH"
          fill="none"
          stroke="currentColor"
          stroke-width="26"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
      </svg>
    </div>

    <div class="welcome-scroll">
      <div class="welcome-content">
        <section v-if="step === 'start'" class="welcome-section">
          <div class="welcome-brand-badge">
            <img :src="appLogoUrl" alt="Valonsy logo" class="welcome-brand-logo" />
          </div>
          <h1 class="welcome-title">
            Welcome to <span>Valonsy</span>
          </h1>
          <p class="welcome-text">
            Sign in with any supported Git hosting provider below to access your remote repositories, or continue directly with local repositories.
          </p>

          <div v-if="accounts.length > 0" class="welcome-connected-note">
            <span>{{ accounts.length }} account{{ accounts.length === 1 ? '' : 's' }} connected</span>
            <button type="button" class="gh-btn gh-btn-primary" @click="goConfigureGit">
              Continue to Git setup
            </button>
          </div>

          <div class="welcome-auth-list">
            <button type="button" class="gh-btn gh-btn-primary welcome-primary-auth" @click="goDotCom">
              <span>Sign in to GitHub.com</span>
              <OcticonIcon name="link-external" />
            </button>

            <div class="welcome-provider-grid">
              <button
                v-for="item in hostAuthProviders"
                :key="item.step"
                type="button"
                class="welcome-provider-card"
                @click="goProvider(item.step)"
              >
                <span class="provider-card-title">{{ item.label }}</span>
                <span class="provider-card-sub">{{ item.subtitle }}</span>
              </button>
            </div>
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
            Your browser can generate a personal access token with <code>repo</code>, <code>user</code>, and <code>workflow</code> scopes, then paste it below to connect your account.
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
              <button type="button" class="gh-btn" @click="step = 'start'">Back</button>
            </div>
          </div>
        </section>

        <section v-else-if="step === 'enterprise'" class="welcome-section">
          <h1 class="welcome-title">Sign in to GitHub Enterprise</h1>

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
              <button type="button" class="gh-btn" @click="step = 'start'">Back</button>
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

        <section v-else-if="step === 'gitlab'" class="welcome-section">
          <h1 class="welcome-title">Sign in to GitLab</h1>
          <p class="welcome-text">
            Connect GitLab.com or your self-hosted GitLab server using a Personal Access Token with <code>api</code>, <code>read_repository</code>, and <code>write_repository</code> scopes.
          </p>

          <div v-if="error" class="welcome-error">{{ error }}</div>

          <div class="welcome-auth-box">
            <button type="button" class="gh-btn gh-btn-primary" @click="openHostTokenBrowser('gitlab')">
              <OcticonIcon name="link-external" />
              <span>{{ browserOpened ? 'Re-open GitLab token settings' : 'Create token in browser' }}</span>
            </button>
            <label class="field-label">
              <span>GitLab server URL</span>
              <input
                v-model="hostServerUrl"
                type="text"
                class="gh-input"
                placeholder="https://gitlab.com"
              />
            </label>
            <label class="field-label">
              <span>Personal Access Token</span>
              <input
                v-model="tokenInput"
                type="password"
                class="gh-input"
                placeholder="glpat-..."
                @keydown.enter="submitHostAuth('gitlab')"
              />
            </label>
            <div class="welcome-actions">
              <button
                type="button"
                class="gh-btn gh-btn-primary"
                :disabled="loading || !tokenInput.trim()"
                @click="submitHostAuth('gitlab')"
              >
                {{ loading ? 'Signing in…' : 'Sign in' }}
              </button>
              <button type="button" class="gh-btn" @click="step = 'start'">Back</button>
            </div>
          </div>
        </section>

        <section v-else-if="step === 'bitbucket'" class="welcome-section">
          <h1 class="welcome-title">Sign in to Bitbucket</h1>
          <p class="welcome-text">
            Enter your Bitbucket Cloud username and an App Password / API Token to access repositories and pull requests.
          </p>

          <div v-if="error" class="welcome-error">{{ error }}</div>

          <div class="welcome-auth-box">
            <button type="button" class="gh-btn gh-btn-primary" @click="openHostTokenBrowser('bitbucket')">
              <OcticonIcon name="link-external" />
              <span>{{ browserOpened ? 'Re-open Bitbucket App Passwords' : 'Create App Password in browser' }}</span>
            </button>
            <label class="field-label">
              <span>Bitbucket username</span>
              <input
                v-model="hostUsername"
                type="text"
                class="gh-input"
                placeholder="your-bitbucket-username"
              />
            </label>
            <label class="field-label">
              <span>App Password / API Token</span>
              <input
                v-model="tokenInput"
                type="password"
                class="gh-input"
                placeholder="ATBB..."
                @keydown.enter="submitHostAuth('bitbucket')"
              />
            </label>
            <div class="welcome-actions">
              <button
                type="button"
                class="gh-btn gh-btn-primary"
                :disabled="loading || !tokenInput.trim()"
                @click="submitHostAuth('bitbucket')"
              >
                {{ loading ? 'Signing in…' : 'Sign in' }}
              </button>
              <button type="button" class="gh-btn" @click="step = 'start'">Back</button>
            </div>
          </div>
        </section>

        <section v-else-if="step === 'azure-devops'" class="welcome-section">
          <h1 class="welcome-title">Sign in to Azure DevOps</h1>
          <p class="welcome-text">
            Enter your Azure DevOps organization URL and a Personal Access Token with Code (Read &amp; Write) permissions.
          </p>

          <div v-if="error" class="welcome-error">{{ error }}</div>

          <div class="welcome-auth-box">
            <label class="field-label">
              <span>Azure DevOps organization URL or name</span>
              <input
                v-model="hostServerUrl"
                type="text"
                class="gh-input"
                placeholder="https://dev.azure.com/myorg"
              />
            </label>
            <label class="field-label">
              <span>Username / Label (optional)</span>
              <input
                v-model="hostUsername"
                type="text"
                class="gh-input"
                placeholder="myorg"
              />
            </label>
            <label class="field-label">
              <span>Personal Access Token (Code Read &amp; Write)</span>
              <input
                v-model="tokenInput"
                type="password"
                class="gh-input"
                placeholder="Paste PAT"
                @keydown.enter="submitHostAuth('azure-devops')"
              />
            </label>
            <div class="welcome-actions">
              <button
                type="button"
                class="gh-btn gh-btn-primary"
                :disabled="loading || !tokenInput.trim()"
                @click="submitHostAuth('azure-devops')"
              >
                {{ loading ? 'Signing in…' : 'Sign in' }}
              </button>
              <button type="button" class="gh-btn" @click="step = 'start'">Back</button>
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
              <button type="button" class="gh-btn" @click="step = 'start'">Back</button>
            </div>
          </form>
        </section>
      </div>
    </div>
  </div>
</template>

<style scoped>
.welcome-view {
  position: relative;
  display: flex;
  flex: 1;
  min-height: 0;
  width: 100%;
  background: radial-gradient(
      circle at 18% 20%,
      rgba(99, 102, 241, 0.08),
      transparent 52%
    ),
    var(--background-color);
  overflow: hidden;
  transition: opacity 250ms ease;
}

.welcome-view.exiting {
  opacity: 0;
}

.welcome-motif-layer {
  position: absolute;
  inset: 0;
  overflow: hidden;
  pointer-events: none;
  z-index: 0;
}

.welcome-motif-svg {
  position: absolute;
  top: 50%;
  right: 0;
  height: 112vh;
  width: 112vh;
  min-width: 680px;
  min-height: 680px;
  transform: translate(50%, -50%);
  color: var(--focus-color);
  opacity: 0.09;
}

:global(body.theme-dark) .welcome-motif-svg {
  opacity: 0.11;
}

.welcome-scroll {
  position: relative;
  z-index: 1;
  flex: 1;
  min-height: 0;
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: flex-start;
  padding: 36px clamp(28px, 7vw, 84px);
  overflow-y: auto;
}

.welcome-content {
  width: 100%;
  max-width: 560px;
  margin: auto 0;
}

.welcome-brand-badge {
  margin-bottom: 14px;
}

.welcome-brand-logo {
  width: 56px;
  height: 56px;
  border-radius: 14px;
  box-shadow: 0 6px 18px rgba(0, 0, 0, 0.14);
}

.welcome-title {
  font-size: 36px;
  font-weight: 300;
  line-height: 1.22;
  margin: 0 0 10px 0;
}

.welcome-title span {
  display: inline-block;
  font-weight: 500;
}

.welcome-text {
  font-size: 13px;
  line-height: 1.5;
  color: var(--text-secondary-color);
  margin: 8px 0;
}

.welcome-connected-note {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 12px;
  margin-top: 14px;
  border-radius: var(--button-border-radius);
  border: 1px solid var(--box-border-color);
  background-color: var(--box-background-color);
  font-size: 12px;
  font-weight: 600;
}

.welcome-auth-list {
  display: flex;
  flex-direction: column;
  gap: 12px;
  margin-top: 22px;
}

.welcome-primary-auth {
  width: 100%;
  min-height: 40px;
  padding: 8px 18px;
  font-size: 13px;
}

.welcome-provider-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}

.welcome-provider-card {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 3px;
  padding: 10px 12px;
  border-radius: var(--button-border-radius);
  border: 1px solid var(--box-border-color);
  background-color: var(--box-background-color);
  color: var(--text-color);
  text-align: left;
  cursor: pointer;
  transition: border-color 120ms ease, background-color 120ms ease, transform 80ms ease;
}

.welcome-provider-card:hover {
  border-color: var(--focus-color);
  background-color: var(--box-hover-background-color);
}

.welcome-provider-card:active {
  transform: translateY(1px);
}

.provider-card-title {
  font-size: 13px;
  font-weight: 600;
}

.provider-card-sub {
  font-size: 11px;
  color: var(--text-secondary-color);
}

.skip-action-container {
  margin-top: 18px;
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 6px;
}

.create-account-link {
  font-weight: 600;
}

.skip-button {
  font-size: 13px;
}

.start-footer {
  margin-top: 24px;
  padding-top: 14px;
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
  padding: 18px;
  border-radius: var(--brutal-radius, 12px);
  border: 1px solid var(--box-border-color);
  background-color: var(--box-background-color);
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
</style>
