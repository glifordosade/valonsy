<script setup lang="ts">
import { computed, shallowRef, watch } from 'vue'
import OcticonIcon from './OcticonIcon.vue'
import type { Account, GitHubRepoItem } from '../types/desktop'

const props = defineProps<{
  accounts: readonly Account[]
  accountRepos: Readonly<Record<string, { readonly loading: boolean; readonly error: string | null; readonly repos: readonly GitHubRepoItem[] }>>
}>()

const emit = defineEmits<{
  refreshAccountRepos: [account: Account]
  cloneUrl: [url?: string]
  createRepo: []
  addLocal: []
  createTutorial: []
  openGuide: []
}>()

const selectedAccountId = shallowRef<string | null>(props.accounts[0]?.id ?? null)
const filterText = shallowRef('')
const selectedCloneUrl = shallowRef<string | null>(null)

const activeAccount = computed(
  () => props.accounts.find(a => a.id === selectedAccountId.value) ?? props.accounts[0] ?? null
)

const activeAccountState = computed(() =>
  activeAccount.value ? props.accountRepos[activeAccount.value.id] : undefined
)

const filteredRepos = computed(() => {
  const list = activeAccountState.value?.repos ?? []
  const q = filterText.value.trim().toLowerCase()
  if (!q) return list
  return list.filter(r => r.fullName.toLowerCase().includes(q))
})

watch(
  activeAccount,
  acct => {
    if (acct && !props.accountRepos[acct.id]) {
      emit('refreshAccountRepos', acct)
    }
  },
  { immediate: true }
)
</script>

<template>
  <div id="no-repositories" class="no-repos-view">
    <section class="no-repos-container">
      <header class="no-repos-header">
        <h1>Let's get started!</h1>
        <p>Add a repository to Valonsy to start collaborating</p>
      </header>

      <div class="no-repos-content">
        <div v-if="activeAccount" class="content-pane repo-list-pane">
          <div v-if="accounts.length > 1" class="account-picker-row">
            <select v-model="selectedAccountId" class="gh-select">
              <option v-for="acc in accounts" :key="acc.id" :value="acc.id">
                {{ acc.login }} ({{ acc.isEnterprise ? acc.htmlUrl : 'GitHub.com' }})
              </option>
            </select>
          </div>

          <div class="filter-row">
            <div class="filter-box">
              <OcticonIcon name="search" :size="14" />
              <input
                v-model="filterText"
                type="text"
                class="filter-input"
                placeholder="Filter your repositories"
              />
            </div>
            <button
              type="button"
              class="gh-btn"
              title="Refresh repositories"
              @click="emit('refreshAccountRepos', activeAccount)"
            >
              <OcticonIcon name="sync" :size="14" :spin="activeAccountState?.loading" />
            </button>
          </div>

          <div class="cloneable-list">
            <div v-if="activeAccountState?.loading" class="list-empty">
              Loading repositories…
            </div>
            <div v-else-if="activeAccountState?.error" class="list-empty">
              {{ activeAccountState.error }}
            </div>
            <div v-else-if="filteredRepos.length === 0" class="list-empty">
              No matching repositories found.
            </div>
            <button
              v-for="r in filteredRepos"
              :key="r.id"
              type="button"
              class="cloneable-item"
              :class="{ selected: selectedCloneUrl === r.cloneUrl }"
              @click="selectedCloneUrl = r.cloneUrl"
              @dblclick="emit('cloneUrl', r.cloneUrl)"
            >
              <OcticonIcon :name="r.private ? 'lock' : 'repo'" :size="14" />
              <span class="cloneable-name">{{ r.fullName }}</span>
            </button>
          </div>

          <button
            v-if="selectedCloneUrl"
            type="button"
            class="gh-btn gh-btn-primary clone-selected-btn"
            @click="emit('cloneUrl', selectedCloneUrl)"
          >
            Clone selected repository
          </button>
        </div>

        <div class="content-pane actions-pane">
          <div class="button-group">
            <button
              v-if="activeAccount"
              type="button"
              class="gh-btn gh-btn-primary action-card-btn"
              @click="emit('createTutorial')"
            >
              <OcticonIcon name="mortar-board" :size="16" />
              <span>Create a tutorial repository…</span>
            </button>

            <button
              type="button"
              class="gh-btn action-card-btn"
              :class="{ 'gh-btn-primary': !activeAccount }"
              @click="emit('cloneUrl')"
            >
              <OcticonIcon name="repo-clone" :size="16" />
              <span>Clone a repository from the Internet…</span>
            </button>

            <button type="button" class="gh-btn action-card-btn" @click="emit('createRepo')">
              <OcticonIcon name="plus" :size="16" />
              <span>Create a New Repository on your local drive…</span>
            </button>

            <button type="button" class="gh-btn action-card-btn" @click="emit('addLocal')">
              <OcticonIcon name="file-directory" :size="16" />
              <span>Add an Existing Repository from your local drive…</span>
            </button>
          </div>

          <div class="drag-drop-info">
            <OcticonIcon name="light-bulb" :size="16" />
            <div>
              <strong>ProTip!</strong> Add any project folder via File → Add local repository (Ctrl+O), or view our
              <button type="button" class="link-btn" @click="emit('openGuide')">step-by-step guide to push a project to an existing GitHub repo</button>.
            </div>
          </div>
        </div>
      </div>
    </section>
  </div>
</template>

<style scoped>
.no-repos-view {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 32px;
  overflow-y: auto;
  background-color: var(--background-color);
}

.no-repos-container {
  width: 100%;
  max-width: 820px;
}

.no-repos-header {
  margin-bottom: 24px;
}

.no-repos-header h1 {
  font-size: 32px;
  font-weight: 300;
  margin: 0 0 6px 0;
}

.no-repos-header p {
  margin: 0;
  font-size: 14px;
  color: var(--text-secondary-color);
}

.no-repos-content {
  display: flex;
  gap: 28px;
  align-items: flex-start;
}

.content-pane {
  flex: 1;
  min-width: 0;
}

.repo-list-pane {
  border: 1px solid var(--box-border-color);
  border-radius: 6px;
  background-color: var(--box-background-color);
  padding: 12px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.filter-row {
  display: flex;
  gap: 6px;
}

.filter-box {
  flex: 1;
  display: flex;
  align-items: center;
  gap: 6px;
  border: 1px solid var(--input-border-color);
  border-radius: 6px;
  padding: 0 8px;
  background-color: var(--input-background-color);
  color: var(--text-secondary-color);
}

.filter-input {
  width: 100%;
  border: none;
  outline: none;
  background: transparent;
  color: var(--text-color);
  padding: 5px 0;
}

.cloneable-list {
  max-height: 240px;
  overflow-y: auto;
  border: 1px solid var(--box-border-color);
  border-radius: 6px;
}

.cloneable-item {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 10px;
  background: transparent;
  border: none;
  border-bottom: 1px solid var(--box-border-color);
  color: var(--text-color);
  text-align: left;
  cursor: pointer;
}

.cloneable-item:last-child {
  border-bottom: none;
}

.cloneable-item:hover {
  background-color: var(--box-hover-background-color);
}

.cloneable-item.selected {
  background-color: var(--box-selected-active-background-color);
  color: var(--box-selected-active-text-color);
}

.cloneable-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.list-empty {
  padding: 18px;
  text-align: center;
  color: var(--text-secondary-color);
}

.button-group {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.action-card-btn {
  width: 100%;
  justify-content: flex-start;
  min-height: 36px;
  padding: 8px 14px;
  font-size: 13px;
}

.drag-drop-info {
  margin-top: 16px;
  padding: 10px 12px;
  border: 1px solid var(--box-border-color);
  border-radius: 6px;
  background-color: var(--box-alt-background-color);
  display: flex;
  gap: 8px;
  align-items: flex-start;
  color: var(--text-secondary-color);
  line-height: 1.45;
}

.link-btn {
  background: none;
  border: none;
  padding: 0;
  color: var(--focus-color);
  font: inherit;
  font-weight: 600;
  cursor: pointer;
  text-decoration: underline;
}
</style>
