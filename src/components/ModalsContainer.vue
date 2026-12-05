<script setup lang="ts">
import { shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { extractRepoNameFromUrl } from '../utils/format'
import type {
  Account,
  ActiveModal,
  BranchInfo,
  GitHubRepoItem,
  RepositoryEntry,
} from '../types/desktop'

const props = defineProps<{
  modal: ActiveModal
  accounts: readonly Account[]
  accountRepos: Readonly<Record<string, { readonly loading: boolean; readonly error: string | null; readonly repos: readonly GitHubRepoItem[] }>>
  selectedRepository: RepositoryEntry | null
  branches: readonly BranchInfo[]
  currentBranch: string
  defaultBranch: string
}>()

const emit = defineEmits<{
  close: []
  authenticated: [account: Account]
  repoAdded: [repo: RepositoryEntry]
  refreshStatus: []
  discardConfirmed: []
  openGenericAuth: [remoteUrl: string, retryAction: (username: string, password: string) => Promise<void>]
  toast: [msg: string]
}>()

const busy = shallowRef(false)
const error = shallowRef<string | null>(null)

// Sign In state
const enterpriseUrl = shallowRef('')
const enterpriseApi = shallowRef('')
const enterpriseHtml = shallowRef('')
const enterpriseStep = shallowRef<'url' | 'token'>('url')
const token = shallowRef('')
const hostServerUrl = shallowRef('')
const hostUsername = shallowRef('')

// Clone state
const cloneTab = shallowRef<'dotcom' | 'enterprise' | 'hosts' | 'url'>('url')
const cloneUrl = shallowRef('')
const cloneDest = shallowRef('')
const cloneFilter = shallowRef('')

// Create repo state
const newRepoName = shallowRef('')
const newRepoDesc = shallowRef('')
const newRepoPath = shallowRef('')
const newRepoReadme = shallowRef(true)
const newRepoGitignore = shallowRef('None')
const newRepoLicense = shallowRef('None')

// Add local state
const localRepoPath = shallowRef('')

// Branch ops state
const branchNameInput = shallowRef('')
const selectedOpBranch = shallowRef('')
const tagNameInput = shallowRef('')

// Publish repo state
const publishName = shallowRef('')
const publishDesc = shallowRef('')
const publishPrivate = shallowRef(true)

// Repo settings state
const remoteUrlInput = shallowRef('')
const gitignoreInput = shallowRef('')

// Generic auth state
const genericUser = shallowRef('')
const genericPass = shallowRef('')

watch(
  () => props.modal,
  async m => {
    error.value = null
    busy.value = false
    if (m.type === 'sign-in') {
      enterpriseUrl.value = ''
      enterpriseStep.value = 'url'
      token.value = ''
      hostServerUrl.value = m.mode === 'gitlab' ? 'https://gitlab.com' : ''
      hostUsername.value = ''
    } else if (m.type === 'clone') {
      const base = await invoke<string>('get_default_repos_dir')
      cloneUrl.value = m.prefillUrl ?? ''
      cloneDest.value = m.prefillUrl ? `${base}/${extractRepoNameFromUrl(m.prefillUrl)}` : base
      cloneTab.value = props.accounts.some(a => !a.isEnterprise && (a.provider || 'github') === 'github')
        ? 'dotcom'
        : props.accounts.some(a => a.isEnterprise)
          ? 'enterprise'
          : props.accounts.some(a => a.provider && a.provider !== 'github' && a.provider !== 'github-enterprise')
            ? 'hosts'
            : 'url'
    } else if (m.type === 'create-repo') {
      newRepoName.value = ''
      newRepoDesc.value = ''
      newRepoPath.value = await invoke<string>('get_default_repos_dir')
    } else if (m.type === 'add-local') {
      localRepoPath.value = ''
    } else if (m.type === 'create-branch') {
      branchNameInput.value = ''
    } else if (m.type === 'rename-branch') {
      branchNameInput.value = m.branchName
    } else if (m.type === 'branch-operation') {
      const other = props.branches.find(b => !b.isCurrent)
      selectedOpBranch.value = other?.name ?? ''
    } else if (m.type === 'publish-repo') {
      publishName.value = props.selectedRepository?.name ?? 'my-repo'
      publishDesc.value = ''
      publishPrivate.value = true
    } else if (m.type === 'create-tag') {
      tagNameInput.value = ''
    } else if (m.type === 'repo-settings' && props.selectedRepository) {
      const info = await invoke<{ remoteUrl: string; gitignoreContent: string }>('get_repo_settings', {
        path: props.selectedRepository.path,
      })
      remoteUrlInput.value = info.remoteUrl
      gitignoreInput.value = info.gitignoreContent
    } else if (m.type === 'generic-auth') {
      genericUser.value = ''
      genericPass.value = ''
    }
  },
  { immediate: true }
)

async function pickFolder(setter: (val: string) => void) {
  const folder = await invoke<string | null>('pick_folder_dialog', { title: 'Choose Folder' })
  if (folder) setter(folder)
}

function openExternal(url: string) {
  invoke('open_external_url', { url }).catch(() => {})
}

async function runConfirmAction(onConfirm: () => Promise<void> | void) {
  busy.value = true
  try {
    await onConfirm()
  } finally {
    busy.value = false
    emit('close')
  }
}

async function submitEnterpriseAddress() {
  busy.value = true
  error.value = null
  try {
    const [api, html] = await invoke<[string, string, boolean]>('validate_enterprise_url', {
      url: enterpriseUrl.value,
    })
    enterpriseApi.value = api
    enterpriseHtml.value = html
    enterpriseStep.value = 'token'
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function submitAuth(mode: 'dotcom' | 'enterprise' | 'bitbucket' | 'gitlab' | 'azure-devops') {
  busy.value = true
  error.value = null
  try {
    let acc: Account
    if (mode === 'dotcom' || mode === 'enterprise') {
      const isEnterprise = mode === 'enterprise'
      const endpoint = isEnterprise ? enterpriseApi.value : 'https://api.github.com'
      const htmlUrl = isEnterprise ? enterpriseHtml.value : 'https://github.com'
      acc = await invoke<Account>('authenticate_with_token', {
        endpoint,
        htmlUrl,
        token: token.value,
        isEnterprise,
      })
    } else {
      acc = await invoke<Account>('authenticate_host_account', {
        provider: mode,
        serverUrl: hostServerUrl.value.trim() || null,
        username: hostUsername.value.trim(),
        token: token.value,
      })
    }
    emit('authenticated', acc)
    emit('toast', `Signed in as @${acc.login}`)
    emit('close')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function runCloneWithCreds(overrideUser?: string, overridePass?: string) {
  const matchingAcc = props.accounts.find(a => cloneUrl.value.includes(new URL(a.htmlUrl).host))
  let authUser = overrideUser ?? null
  let authPass = overridePass ?? null
  let authTok: string | null = null
  if (!overrideUser && matchingAcc) {
    if (matchingAcc.provider === 'bitbucket' && matchingAcc.token.includes(':')) {
      const idx = matchingAcc.token.indexOf(':')
      authUser = matchingAcc.token.slice(0, idx)
      authPass = matchingAcc.token.slice(idx + 1)
    } else if (matchingAcc.provider === 'gitlab') {
      authUser = 'oauth2'
      authPass = matchingAcc.token
    } else if (matchingAcc.provider === 'azure-devops') {
      authUser = matchingAcc.login || 'pat'
      authPass = matchingAcc.token
    } else {
      authTok = matchingAcc.token
    }
  }
  const repo = await invoke<RepositoryEntry>('clone_repository', {
    url: cloneUrl.value,
    destPath: cloneDest.value,
    token: authTok,
    username: authUser,
    password: authPass,
  })
  emit('repoAdded', repo)
  emit('toast', `Cloned ${repo.name}`)
  emit('close')
}

async function submitClone() {
  busy.value = true
  error.value = null
  try {
    await runCloneWithCreds()
  } catch (e) {
    const msg = String(e)
    if (/authentication|401|403|could not read username|terminal prompts/i.test(msg)) {
      emit('openGenericAuth', cloneUrl.value, async (u, p) => {
        await runCloneWithCreds(u, p)
      })
      return
    }
    error.value = msg
  } finally {
    busy.value = false
  }
}

async function submitCreateRepo() {
  busy.value = true
  error.value = null
  try {
    const repo = await invoke<RepositoryEntry>('create_repository', {
      parentPath: newRepoPath.value,
      name: newRepoName.value,
      description: newRepoDesc.value,
      initReadme: newRepoReadme.value,
      gitignoreTemplate: newRepoGitignore.value,
      licenseName: newRepoLicense.value,
      defaultBranch: props.defaultBranch,
    })
    emit('repoAdded', repo)
    emit('toast', `Created ${repo.name}`)
    emit('close')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function submitAddLocal() {
  busy.value = true
  error.value = null
  try {
    const repo = await invoke<RepositoryEntry>('add_local_repository', {
      path: localRepoPath.value,
    })
    emit('repoAdded', repo)
    emit('toast', `Added ${repo.name}`)
    emit('close')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function submitCreateBranch(fromSha?: string) {
  if (!props.selectedRepository) return
  busy.value = true
  error.value = null
  try {
    await invoke('create_branch', {
      path: props.selectedRepository.path,
      name: branchNameInput.value,
      startPoint: fromSha ?? null,
    })
    emit('refreshStatus')
    emit('toast', `Switched to new branch ${branchNameInput.value}`)
    emit('close')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function submitRenameBranch(oldName: string) {
  if (!props.selectedRepository) return
  busy.value = true
  error.value = null
  try {
    await invoke('rename_branch', {
      path: props.selectedRepository.path,
      oldName,
      newName: branchNameInput.value,
    })
    emit('refreshStatus')
    emit('close')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function submitDeleteBranch(branchName: string) {
  if (!props.selectedRepository) return
  busy.value = true
  error.value = null
  try {
    await invoke('delete_branch', {
      path: props.selectedRepository.path,
      name: branchName,
      force: true,
    })
    emit('refreshStatus')
    emit('toast', `Deleted branch ${branchName}`)
    emit('close')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function submitBranchOp(mode: 'merge' | 'squash' | 'rebase') {
  if (!props.selectedRepository || !selectedOpBranch.value) return
  busy.value = true
  error.value = null
  try {
    const cmd =
      mode === 'merge'
        ? 'merge_branch'
        : mode === 'squash'
          ? 'squash_and_merge_branch'
          : 'rebase_branch'
    const payload =
      mode === 'rebase'
        ? { path: props.selectedRepository.path, upstream: selectedOpBranch.value }
        : { path: props.selectedRepository.path, branch: selectedOpBranch.value }
    await invoke(cmd, payload)
    emit('refreshStatus')
    emit('toast', `Completed ${mode}`)
    emit('close')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function submitPublishRepo() {
  if (!props.selectedRepository || props.accounts.length === 0) return
  busy.value = true
  error.value = null
  try {
    const acc = props.accounts[0]
    const created = await invoke<GitHubRepoItem>('publish_github_repository', {
      endpoint: acc.endpoint,
      token: acc.token,
      name: publishName.value,
      description: publishDesc.value,
      private: publishPrivate.value,
    })
    await invoke('save_repo_settings', {
      path: props.selectedRepository.path,
      remoteUrl: created.cloneUrl,
      gitignoreContent: '',
    })
    await invoke('push_origin', {
      path: props.selectedRepository.path,
      branch: props.currentBranch,
      force: false,
      setUpstream: true,
      token: acc.token,
      username: null,
      password: null,
    })
    emit('refreshStatus')
    emit('toast', `Published to ${created.fullName}`)
    emit('close')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function submitCreateTag(sha: string) {
  if (!props.selectedRepository) return
  busy.value = true
  error.value = null
  try {
    await invoke('create_tag', {
      path: props.selectedRepository.path,
      name: tagNameInput.value,
      targetSha: sha,
    })
    emit('refreshStatus')
    emit('toast', `Created tag ${tagNameInput.value}`)
    emit('close')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function submitRepoSettings() {
  if (!props.selectedRepository) return
  busy.value = true
  error.value = null
  try {
    await invoke('save_repo_settings', {
      path: props.selectedRepository.path,
      remoteUrl: remoteUrlInput.value,
      gitignoreContent: gitignoreInput.value,
    })
    emit('refreshStatus')
    emit('toast', 'Repository settings saved')
    emit('close')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div v-if="modal.type !== 'none' && modal.type !== 'preferences'" class="modal-backdrop" @mousedown.self="emit('close')">
    <!-- Sign In Modal -->
    <div v-if="modal.type === 'sign-in'" class="modal-dialog">
      <div class="modal-header">
        <h2>
          {{
            modal.mode === 'dotcom'
              ? 'Sign in to GitHub.com'
              : modal.mode === 'enterprise'
                ? 'Sign in to GitHub Enterprise'
                : modal.mode === 'bitbucket'
                  ? 'Connect Bitbucket Cloud'
                  : modal.mode === 'gitlab'
                    ? 'Connect GitLab'
                    : 'Connect Azure DevOps'
          }}
        </h2>
        <button type="button" class="close-x" @click="emit('close')">×</button>
      </div>
      <div class="modal-body">
        <div v-if="error" class="modal-error">{{ error }}</div>
        <template v-if="modal.mode === 'dotcom'">
          <p class="modal-desc">
            Open GitHub.com in your browser to create or copy an access token with <code>repo</code>, <code>user</code>, and <code>workflow</code> permissions.
          </p>
          <button
            type="button"
            class="gh-btn gh-btn-primary"
            @click="openExternal('https://github.com/settings/tokens/new?scopes=repo,user,workflow&description=Valonsy')"
          >
            Continue with browser
          </button>
          <label class="form-field">
            <span>Access token</span>
            <input v-model="token" type="password" class="gh-input" placeholder="ghp_... or github_pat_..." />
          </label>
        </template>
        <template v-else-if="modal.mode === 'enterprise'">
          <template v-if="enterpriseStep === 'url'">
            <label class="form-field">
              <span>Enterprise address</span>
              <input v-model="enterpriseUrl" type="text" class="gh-input" placeholder="https://example.ghe.com" />
            </label>
          </template>
          <template v-else>
            <p class="modal-desc">Enterprise server: <strong>{{ enterpriseHtml }}</strong></p>
            <button
              type="button"
              class="gh-btn gh-btn-primary"
              @click="openExternal(`${enterpriseHtml}/settings/tokens/new?scopes=repo,user,workflow`)"
            >
              Continue with browser
            </button>
            <label class="form-field">
              <span>Enterprise access token</span>
              <input v-model="token" type="password" class="gh-input" placeholder="Paste token" />
            </label>
          </template>
        </template>
        <template v-else-if="modal.mode === 'bitbucket'">
          <label class="form-field">
            <span>Bitbucket username</span>
            <input v-model="hostUsername" type="text" class="gh-input" placeholder="your-bitbucket-username" />
          </label>
          <label class="form-field">
            <span>App Password / API Token</span>
            <input v-model="token" type="password" class="gh-input" placeholder="ATBB..." />
          </label>
        </template>
        <template v-else-if="modal.mode === 'gitlab'">
          <label class="form-field">
            <span>GitLab server URL</span>
            <input v-model="hostServerUrl" type="text" class="gh-input" placeholder="https://gitlab.com" />
          </label>
          <label class="form-field">
            <span>Personal Access Token (api / read_repository / write_repository)</span>
            <input v-model="token" type="password" class="gh-input" placeholder="glpat-..." />
          </label>
        </template>
        <template v-else>
          <label class="form-field">
            <span>Azure DevOps organization URL or name</span>
            <input v-model="hostServerUrl" type="text" class="gh-input" placeholder="https://dev.azure.com/myorg" />
          </label>
          <label class="form-field">
            <span>Username / Label (optional)</span>
            <input v-model="hostUsername" type="text" class="gh-input" placeholder="myorg" />
          </label>
          <label class="form-field">
            <span>Personal Access Token (Code Read &amp; Write)</span>
            <input v-model="token" type="password" class="gh-input" placeholder="Paste PAT" />
          </label>
        </template>
      </div>
      <div class="modal-footer">
        <button type="button" class="gh-btn" @click="emit('close')">Cancel</button>
        <button
          v-if="modal.mode === 'enterprise' && enterpriseStep === 'url'"
          type="button"
          class="gh-btn gh-btn-primary"
          :disabled="busy || !enterpriseUrl.trim()"
          @click="submitEnterpriseAddress"
        >
          Continue
        </button>
        <button
          v-else
          type="button"
          class="gh-btn gh-btn-primary"
          :disabled="busy || !token.trim()"
          @click="submitAuth(modal.mode)"
        >
          {{ busy ? 'Signing in…' : 'Sign in' }}
        </button>
      </div>
    </div>

    <!-- Clone Modal -->
    <div v-else-if="modal.type === 'clone'" class="modal-dialog modal-wide">
      <div class="modal-header">
        <h2>Clone a repository</h2>
        <button type="button" class="close-x" @click="emit('close')">×</button>
      </div>
      <div class="modal-tabs">
        <button type="button" :class="{ active: cloneTab === 'dotcom' }" @click="cloneTab = 'dotcom'">GitHub.com</button>
        <button type="button" :class="{ active: cloneTab === 'enterprise' }" @click="cloneTab = 'enterprise'">GitHub Enterprise</button>
        <button type="button" :class="{ active: cloneTab === 'hosts' }" @click="cloneTab = 'hosts'">Bitbucket / GitLab / Azure</button>
        <button type="button" :class="{ active: cloneTab === 'url' }" @click="cloneTab = 'url'">URL</button>
      </div>
      <div class="modal-body">
        <div v-if="error" class="modal-error">{{ error }}</div>
        <template v-if="cloneTab !== 'url'">
          <input v-model="cloneFilter" type="text" class="gh-input" placeholder="Filter your repositories" />
          <div class="clone-repo-list">
            <template
              v-for="acc in accounts.filter(a => cloneTab === 'enterprise' ? a.isEnterprise : cloneTab === 'hosts' ? (a.provider && a.provider !== 'github' && a.provider !== 'github-enterprise') : (!a.isEnterprise && (a.provider || 'github') === 'github'))"
              :key="acc.id"
            >
              <button
                v-for="r in (accountRepos[acc.id]?.repos ?? []).filter(x => x.fullName.toLowerCase().includes(cloneFilter.toLowerCase()))"
                :key="`${acc.id}-${r.id}-${r.fullName}`"
                type="button"
                class="clone-row"
                :class="{ selected: cloneUrl === r.cloneUrl }"
                @click="cloneUrl = r.cloneUrl; cloneDest = `${cloneDest.replace(/\/[^/]+$/, '')}/${r.name}`"
              >
                {{ r.fullName }} <span style="opacity:0.65;font-size:11px">({{ acc.provider || 'github' }})</span>
              </button>
            </template>
          </div>
        </template>
        <label class="form-field">
          <span>Repository URL or GitHub username/repository</span>
          <input v-model="cloneUrl" type="text" class="gh-input" placeholder="https://github.com/owner/repo.git" />
        </label>
        <label class="form-field">
          <span>Local path</span>
          <div class="path-picker">
            <input v-model="cloneDest" type="text" class="gh-input" />
            <button type="button" class="gh-btn" @click="pickFolder(p => cloneDest = `${p}/${extractRepoNameFromUrl(cloneUrl)}`)">Choose…</button>
          </div>
        </label>
      </div>
      <div class="modal-footer">
        <button type="button" class="gh-btn" @click="emit('close')">Cancel</button>
        <button type="button" class="gh-btn gh-btn-primary" :disabled="busy || !cloneUrl.trim()" @click="submitClone">
          {{ busy ? 'Cloning…' : 'Clone' }}
        </button>
      </div>
    </div>

    <!-- Create Repository Modal -->
    <div v-else-if="modal.type === 'create-repo'" class="modal-dialog">
      <div class="modal-header">
        <h2>Create a new repository</h2>
        <button type="button" class="close-x" @click="emit('close')">×</button>
      </div>
      <div class="modal-body">
        <div v-if="error" class="modal-error">{{ error }}</div>
        <label class="form-field">
          <span>Name</span>
          <input v-model="newRepoName" type="text" class="gh-input" placeholder="my-project" />
        </label>
        <label class="form-field">
          <span>Description</span>
          <input v-model="newRepoDesc" type="text" class="gh-input" />
        </label>
        <label class="form-field">
          <span>Local path</span>
          <div class="path-picker">
            <input v-model="newRepoPath" type="text" class="gh-input" />
            <button type="button" class="gh-btn" @click="pickFolder(p => newRepoPath = p)">Choose…</button>
          </div>
        </label>
        <label class="checkbox-row">
          <input v-model="newRepoReadme" type="checkbox" />
          <span>Initialize this repository with a README</span>
        </label>
        <label class="form-field">
          <span>Git ignore</span>
          <select v-model="newRepoGitignore" class="gh-select">
            <option>None</option>
            <option>Node</option>
            <option>Rust</option>
            <option>Python</option>
            <option>Go</option>
            <option>Java</option>
            <option>C++</option>
          </select>
        </label>
        <label class="form-field">
          <span>License</span>
          <select v-model="newRepoLicense" class="gh-select">
            <option>None</option>
            <option>MIT</option>
            <option>Apache-2.0</option>
            <option>GPL-3.0</option>
          </select>
        </label>
      </div>
      <div class="modal-footer">
        <button type="button" class="gh-btn" @click="emit('close')">Cancel</button>
        <button type="button" class="gh-btn gh-btn-primary" :disabled="busy || !newRepoName.trim()" @click="submitCreateRepo">
          Create repository
        </button>
      </div>
    </div>

    <!-- Add Local Repository Modal -->
    <div v-else-if="modal.type === 'add-local'" class="modal-dialog">
      <div class="modal-header">
        <h2>Add local repository</h2>
        <button type="button" class="close-x" @click="emit('close')">×</button>
      </div>
      <div class="modal-body">
        <div v-if="error" class="modal-error">{{ error }}</div>
        <label class="form-field">
          <span>Local path</span>
          <div class="path-picker">
            <input v-model="localRepoPath" type="text" class="gh-input" placeholder="/home/user/projects/my-repo" />
            <button type="button" class="gh-btn" @click="pickFolder(p => localRepoPath = p)">Choose…</button>
          </div>
        </label>
      </div>
      <div class="modal-footer">
        <button type="button" class="gh-btn" @click="emit('close')">Cancel</button>
        <button type="button" class="gh-btn gh-btn-primary" :disabled="busy || !localRepoPath.trim()" @click="submitAddLocal">
          Add repository
        </button>
      </div>
    </div>

    <!-- Create / Rename Branch Modal -->
    <div v-else-if="modal.type === 'create-branch' || modal.type === 'rename-branch'" class="modal-dialog">
      <div class="modal-header">
        <h2>{{ modal.type === 'create-branch' ? 'Create a branch' : 'Rename branch' }}</h2>
        <button type="button" class="close-x" @click="emit('close')">×</button>
      </div>
      <div class="modal-body">
        <div v-if="error" class="modal-error">{{ error }}</div>
        <label class="form-field">
          <span>Name</span>
          <input v-model="branchNameInput" type="text" class="gh-input" placeholder="feature/my-branch" />
        </label>
      </div>
      <div class="modal-footer">
        <button type="button" class="gh-btn" @click="emit('close')">Cancel</button>
        <button
          type="button"
          class="gh-btn gh-btn-primary"
          :disabled="busy || !branchNameInput.trim()"
          @click="modal.type === 'create-branch' ? submitCreateBranch(modal.fromSha) : submitRenameBranch(modal.branchName)"
        >
          {{ modal.type === 'create-branch' ? 'Create branch' : 'Rename' }}
        </button>
      </div>
    </div>

    <!-- Delete Branch Modal -->
    <div v-else-if="modal.type === 'delete-branch'" class="modal-dialog">
      <div class="modal-header">
        <h2>Delete branch</h2>
        <button type="button" class="close-x" @click="emit('close')">×</button>
      </div>
      <div class="modal-body">
        <div v-if="error" class="modal-error">{{ error }}</div>
        <p>Delete branch <strong>{{ modal.branchName }}</strong>? This action cannot be undone.</p>
      </div>
      <div class="modal-footer">
        <button type="button" class="gh-btn" @click="emit('close')">Cancel</button>
        <button type="button" class="gh-btn gh-btn-danger" :disabled="busy" @click="submitDeleteBranch(modal.branchName)">
          Delete
        </button>
      </div>
    </div>

    <!-- Merge / Squash / Rebase Modal -->
    <div v-else-if="modal.type === 'branch-operation'" class="modal-dialog">
      <div class="modal-header">
        <h2>
          {{
            modal.mode === 'merge'
              ? `Merge into ${currentBranch}`
              : modal.mode === 'squash'
                ? `Squash and merge into ${currentBranch}`
                : `Rebase ${currentBranch}`
          }}
        </h2>
        <button type="button" class="close-x" @click="emit('close')">×</button>
      </div>
      <div class="modal-body">
        <div v-if="error" class="modal-error">{{ error }}</div>
        <label class="form-field">
          <span>Select branch</span>
          <select v-model="selectedOpBranch" class="gh-select">
            <option v-for="b in branches.filter(x => !x.isCurrent)" :key="b.name" :value="b.name">
              {{ b.name }}
            </option>
          </select>
        </label>
      </div>
      <div class="modal-footer">
        <button type="button" class="gh-btn" @click="emit('close')">Cancel</button>
        <button
          type="button"
          class="gh-btn gh-btn-primary"
          :disabled="busy || !selectedOpBranch"
          @click="submitBranchOp(modal.mode)"
        >
          {{ modal.mode === 'rebase' ? 'Start rebase' : 'Merge' }}
        </button>
      </div>
    </div>

    <!-- Publish Repository Modal -->
    <div v-else-if="modal.type === 'publish-repo'" class="modal-dialog">
      <div class="modal-header">
        <h2>Publish repository</h2>
        <button type="button" class="close-x" @click="emit('close')">×</button>
      </div>
      <div class="modal-body">
        <div v-if="error" class="modal-error">{{ error }}</div>
        <div v-if="accounts.length === 0" class="modal-error">Sign in to a GitHub account in Options → Accounts first.</div>
        <label class="form-field">
          <span>Name</span>
          <input v-model="publishName" type="text" class="gh-input" />
        </label>
        <label class="form-field">
          <span>Description</span>
          <input v-model="publishDesc" type="text" class="gh-input" />
        </label>
        <label class="checkbox-row">
          <input v-model="publishPrivate" type="checkbox" />
          <span>Keep this code private</span>
        </label>
      </div>
      <div class="modal-footer">
        <button type="button" class="gh-btn" @click="emit('close')">Cancel</button>
        <button
          type="button"
          class="gh-btn gh-btn-primary"
          :disabled="busy || accounts.length === 0 || !publishName.trim()"
          @click="submitPublishRepo"
        >
          Publish repository
        </button>
      </div>
    </div>

    <!-- Create Tag Modal -->
    <div v-else-if="modal.type === 'create-tag'" class="modal-dialog">
      <div class="modal-header">
        <h2>Create a tag</h2>
        <button type="button" class="close-x" @click="emit('close')">×</button>
      </div>
      <div class="modal-body">
        <div v-if="error" class="modal-error">{{ error }}</div>
        <label class="form-field">
          <span>Tag name</span>
          <input v-model="tagNameInput" type="text" class="gh-input" placeholder="v1.0.0" />
        </label>
      </div>
      <div class="modal-footer">
        <button type="button" class="gh-btn" @click="emit('close')">Cancel</button>
        <button type="button" class="gh-btn gh-btn-primary" :disabled="busy || !tagNameInput.trim()" @click="submitCreateTag(modal.sha)">
          Create tag
        </button>
      </div>
    </div>

    <!-- Repository Settings Modal -->
    <div v-else-if="modal.type === 'repo-settings'" class="modal-dialog">
      <div class="modal-header">
        <h2>Repository settings</h2>
        <button type="button" class="close-x" @click="emit('close')">×</button>
      </div>
      <div class="modal-body">
        <div v-if="error" class="modal-error">{{ error }}</div>
        <label class="form-field">
          <span>Primary remote repository (origin)</span>
          <input v-model="remoteUrlInput" type="text" class="gh-input" placeholder="https://github.com/owner/repo.git" />
        </label>
        <label class="form-field">
          <span>Ignored files (.gitignore)</span>
          <textarea v-model="gitignoreInput" rows="7" class="gh-textarea" />
        </label>
      </div>
      <div class="modal-footer">
        <button type="button" class="gh-btn" @click="emit('close')">Cancel</button>
        <button type="button" class="gh-btn gh-btn-primary" :disabled="busy" @click="submitRepoSettings">Save</button>
      </div>
    </div>

    <!-- Confirm Discard Modal -->
    <div v-else-if="modal.type === 'confirm-discard'" class="modal-dialog">
      <div class="modal-header">
        <h2>Confirm discard changes</h2>
        <button type="button" class="close-x" @click="emit('close')">×</button>
      </div>
      <div class="modal-body">
        <p>
          Are you sure you want to discard {{ modal.all ? 'all uncommitted changes' : `${modal.files.length} selected file(s)` }}?
        </p>
      </div>
      <div class="modal-footer">
        <button type="button" class="gh-btn" @click="emit('close')">Cancel</button>
        <button type="button" class="gh-btn gh-btn-danger" @click="emit('discardConfirmed'); emit('close')">
          Discard changes
        </button>
      </div>
    </div>

    <!-- Confirm Action Modal -->
    <div v-else-if="modal.type === 'confirm-action'" class="modal-dialog">
      <div class="modal-header">
        <h2>{{ modal.title }}</h2>
        <button type="button" class="close-x" @click="emit('close')">×</button>
      </div>
      <div class="modal-body">
        <p>{{ modal.message }}</p>
      </div>
      <div class="modal-footer">
        <button type="button" class="gh-btn" @click="emit('close')">Cancel</button>
        <button
          type="button"
          class="gh-btn"
          :class="modal.danger ? 'gh-btn-danger' : 'gh-btn-primary'"
          :disabled="busy"
          @click="runConfirmAction(modal.onConfirm)"
        >
          {{ modal.confirmLabel }}
        </button>
      </div>
    </div>

    <!-- Generic Git Auth Modal -->
    <div v-else-if="modal.type === 'generic-auth'" class="modal-dialog">
      <div class="modal-header">
        <h2>Authentication failed</h2>
        <button type="button" class="close-x" @click="emit('close')">×</button>
      </div>
      <div class="modal-body">
        <div v-if="error" class="modal-error">{{ error }}</div>
        <p>Unable to authenticate with <strong>{{ modal.remoteUrl }}</strong>. Enter your username and password or Personal Access Token.</p>
        <label class="form-field">
          <span>Username</span>
          <input v-model="genericUser" type="text" class="gh-input" />
        </label>
        <label class="form-field">
          <span>Password / PAT</span>
          <input
            v-model="genericPass"
            type="password"
            class="gh-input"
            @keydown.enter="modal.retryAction(genericUser, genericPass).catch(err => { error = String(err) })"
          />
        </label>
      </div>
      <div class="modal-footer">
        <button type="button" class="gh-btn" @click="emit('close')">Cancel</button>
        <button
          type="button"
          class="gh-btn gh-btn-primary"
          :disabled="!genericUser.trim() || !genericPass"
          @click="modal.retryAction(genericUser, genericPass).catch(err => { error = String(err) })"
        >
          Retry
        </button>
      </div>
    </div>

    <!-- About Modal -->
    <div v-else-if="modal.type === 'about'" class="modal-dialog">
      <div class="modal-header">
        <h2>About Valonsy</h2>
        <button type="button" class="close-x" @click="emit('close')">×</button>
      </div>
      <div class="modal-body">
        <h3>Valonsy for Linux</h3>
        <p>Version 1.0.0 (Tauri v2 + Vue 3)</p>
        <p class="modal-desc">
          Native Linux desktop Git client with GitHub.com and GitHub Enterprise authentication, unified &amp; split diff viewer, branch/stash/history workflows, and Linux packaging for Arch, Debian, Fedora, and AppImage.
        </p>
      </div>
      <div class="modal-footer">
        <button type="button" class="gh-btn gh-btn-primary" @click="emit('close')">Close</button>
      </div>
    </div>

    <!-- Keyboard Shortcuts Modal -->
    <div v-else-if="modal.type === 'shortcuts'" class="modal-dialog">
      <div class="modal-header">
        <h2>Keyboard shortcuts</h2>
        <button type="button" class="close-x" @click="emit('close')">×</button>
      </div>
      <div class="modal-body shortcuts-list">
        <div><strong>Ctrl+N</strong> — New repository</div>
        <div><strong>Ctrl+O</strong> — Add local repository</div>
        <div><strong>Ctrl+Shift+O</strong> — Clone repository</div>
        <div><strong>Ctrl+,</strong> — Options</div>
        <div><strong>Ctrl+1 / Ctrl+2</strong> — Changes / History</div>
        <div><strong>Ctrl+T / Ctrl+B</strong> — Repository list / Branches list</div>
        <div><strong>Ctrl+P / Ctrl+Shift+P / Ctrl+Shift+T</strong> — Push / Pull / Fetch</div>
        <div><strong>Ctrl+Shift+N / Ctrl+Shift+M / Ctrl+Shift+E</strong> — New branch / Merge / Rebase</div>
        <div><strong>Ctrl+H</strong> — Toggle stashed changes</div>
      </div>
      <div class="modal-footer">
        <button type="button" class="gh-btn gh-btn-primary" @click="emit('close')">Close</button>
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

.modal-dialog {
  width: 460px;
  max-width: 94vw;
  background-color: var(--box-background-color);
  border: 1px solid var(--box-border-color);
  border-radius: 8px;
  box-shadow: var(--base-box-shadow);
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.modal-wide {
  width: 560px;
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
}

.close-x:hover {
  color: var(--text-color);
}

.modal-tabs {
  display: flex;
  border-bottom: 1px solid var(--box-border-color);
}

.modal-tabs button {
  flex: 1;
  padding: 8px;
  background: transparent;
  border: none;
  border-bottom: 2px solid transparent;
  color: var(--text-secondary-color);
  font-weight: 600;
  cursor: pointer;
}

.modal-tabs button.active {
  color: var(--text-color);
  border-bottom-color: var(--tab-bar-active-color);
}

.modal-body {
  padding: 16px;
  display: flex;
  flex-direction: column;
  gap: 12px;
  max-height: 70vh;
  overflow-y: auto;
}

.modal-desc {
  margin: 0;
  color: var(--text-secondary-color);
  line-height: 1.45;
}

.modal-error {
  padding: 8px 10px;
  border-radius: 6px;
  background-color: var(--form-error-background);
  border: 1px solid var(--form-error-border-color);
  color: var(--form-error-text-color);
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
}

.path-picker {
  display: flex;
  gap: 6px;
}

.clone-repo-list {
  max-height: 170px;
  overflow-y: auto;
  border: 1px solid var(--box-border-color);
  border-radius: 6px;
}

.clone-row {
  width: 100%;
  text-align: left;
  padding: 6px 10px;
  background: transparent;
  border: none;
  border-bottom: 1px solid var(--box-border-color);
  color: var(--text-color);
  cursor: pointer;
}

.clone-row:hover {
  background-color: var(--box-hover-background-color);
}

.clone-row.selected {
  background-color: var(--box-selected-active-background-color);
  color: var(--box-selected-active-text-color);
}

.shortcuts-list {
  gap: 8px;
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
