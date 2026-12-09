<script setup lang="ts">
import { computed, shallowRef, onMounted, onUnmounted } from 'vue'
import type { BranchInfo } from '../types/desktop'

export interface MenuActionItem {
  id: string
  label?: string
  shortcut?: string
  separator?: boolean
  disabled?: boolean
}

const props = defineProps<{
  hasRepo: boolean
  hasChanges: boolean
  hasRemote: boolean
  isGithubRepo: boolean
  defaultBranch: string
  showStashed: boolean
  branches: readonly BranchInfo[]
}>()

const emit = defineEmits<{
  action: [actionId: string]
}>()

const openMenu = shallowRef<string | null>(null)

function toggleMenu(key: string) {
  openMenu.value = openMenu.value === key ? null : key
}

function trigger(item: MenuActionItem) {
  if (item.disabled || item.separator) return
  openMenu.value = null
  emit('action', item.id)
}

function onDocClick(e: MouseEvent) {
  const target = e.target as HTMLElement | null
  if (!target?.closest('.menu-bar')) {
    openMenu.value = null
  }
}

onMounted(() => document.addEventListener('mousedown', onDocClick))
onUnmounted(() => document.removeEventListener('mousedown', onDocClick))

const menuItems = computed<Array<{ key: string; label: string; items: MenuActionItem[] }>>(() => [
    {
      key: 'file',
      label: 'File',
      items: [
        { id: 'new-repository', label: 'New repository…', shortcut: 'Ctrl+N' },
        { id: 's1', separator: true },
        { id: 'add-local-repository', label: 'Add local repository…', shortcut: 'Ctrl+O' },
        { id: 'clone-repository', label: 'Clone repository…', shortcut: 'Ctrl+Shift+O' },
        { id: 'open-bookmarks', label: 'Bookmark folders…' },
        { id: 's2', separator: true },
        { id: 'options', label: 'Options…', shortcut: 'Ctrl+,' },
        { id: 's3', separator: true },
        { id: 'exit', label: 'Exit', shortcut: 'Ctrl+Q' },
      ],
    },
    {
      key: 'edit',
      label: 'Edit',
      items: [
        { id: 'undo', label: 'Undo', shortcut: 'Ctrl+Z' },
        { id: 'redo', label: 'Redo', shortcut: 'Ctrl+Y' },
        { id: 's1', separator: true },
        { id: 'copy', label: 'Copy', shortcut: 'Ctrl+C' },
        { id: 'paste', label: 'Paste', shortcut: 'Ctrl+V' },
        { id: 'select-all', label: 'Select all', shortcut: 'Ctrl+A' },
        { id: 's2', separator: true },
        { id: 'find', label: 'Find', shortcut: 'Ctrl+F' },
      ],
    },
    {
      key: 'view',
      label: 'View',
      items: [
        { id: 'show-changes', label: 'Changes', shortcut: 'Ctrl+1', disabled: !props.hasRepo },
        { id: 'show-history', label: 'History', shortcut: 'Ctrl+2', disabled: !props.hasRepo },
        { id: 'show-repo-list', label: 'Repository list', shortcut: 'Ctrl+T' },
        { id: 'show-branches', label: 'Branches list', shortcut: 'Ctrl+B', disabled: !props.hasRepo },
        { id: 's1', separator: true },
        { id: 'go-to-summary', label: 'Go to Summary', shortcut: 'Ctrl+G', disabled: !props.hasRepo },
        {
          id: 'toggle-stashed',
          label: props.showStashed ? 'Hide stashed changes' : 'Show stashed changes',
          shortcut: 'Ctrl+H',
          disabled: !props.hasRepo,
        },
        { id: 'toggle-changes-filter', label: 'Toggle Changes Filter', shortcut: 'Ctrl+L', disabled: !props.hasRepo },
        { id: 's2', separator: true },
        { id: 'zoom-reset', label: 'Reset zoom', shortcut: 'Ctrl+0' },
        { id: 'zoom-in', label: 'Zoom in', shortcut: 'Ctrl+=' },
        { id: 'zoom-out', label: 'Zoom out', shortcut: 'Ctrl+-' },
        { id: 'interface-size', label: 'Interface size…' },
      ],
    },
    {
      key: 'repository',
      label: 'Repository',
      items: [
        { id: 'push', label: 'Push', shortcut: 'Ctrl+P', disabled: !props.hasRepo },
        { id: 'pull', label: 'Pull', shortcut: 'Ctrl+Shift+P', disabled: !props.hasRepo },
        { id: 'fetch', label: 'Fetch', shortcut: 'Ctrl+Shift+T', disabled: !props.hasRepo },
        { id: 'remove-repository', label: 'Remove…', shortcut: 'Ctrl+Backspace', disabled: !props.hasRepo },
        { id: 's1', separator: true },
        { id: 'view-on-github', label: 'View Repository Online', shortcut: 'Ctrl+Shift+G', disabled: !props.hasRepo || !props.hasRemote },
        { id: 'open-in-shell', label: 'Open in Terminal', shortcut: 'Ctrl+`', disabled: !props.hasRepo },
        { id: 'open-file-manager', label: 'Show in your File Manager', shortcut: 'Ctrl+Shift+F', disabled: !props.hasRepo },
        { id: 'open-external-editor', label: 'Open in External Editor', shortcut: 'Ctrl+Shift+A', disabled: !props.hasRepo },
        { id: 's2', separator: true },
        { id: 'git-lfs', label: 'Git LFS…', disabled: !props.hasRepo },
        { id: 'submodules', label: 'Submodules…', disabled: !props.hasRepo },
        { id: 'subtree', label: 'Subtree…', disabled: !props.hasRepo },
        { id: 'patch', label: 'Create / Apply Patch…', disabled: !props.hasRepo },
        { id: 'archive', label: 'Archive repository…', disabled: !props.hasRepo },
        { id: 's3', separator: true },
        { id: 'remotes', label: 'Manage Remotes…', disabled: !props.hasRepo },
        { id: 'custom-actions', label: 'Custom Actions…', disabled: !props.hasRepo },
        { id: 'mercurial', label: 'Mercurial (Shelve / Graft)…', disabled: !props.hasRepo },
        { id: 's4', separator: true },
        { id: 'repo-settings', label: 'Repository settings…', disabled: !props.hasRepo },
      ],
    },
    {
      key: 'branch',
      label: 'Branch',
      items: [
        { id: 'show-branches', label: 'Branches list / Switch branch…', shortcut: 'Ctrl+B', disabled: !props.hasRepo },
        ...(props.hasRepo && props.branches.length > 0
          ? [
              { id: 's-branches', separator: true },
              ...props.branches.slice(0, 20).map(b => ({
                id: `checkout-branch:${b.name}`,
                label: `${b.isCurrent ? '✓ ' : '   '}${b.name}${b.isRemote ? ' (remote)' : ''}`,
              })),
            ]
          : []),
        { id: 's0', separator: true },
        { id: 'new-branch', label: 'New branch…', shortcut: 'Ctrl+Shift+N', disabled: !props.hasRepo },
        { id: 'rename-branch', label: 'Rename…', shortcut: 'Ctrl+Shift+R', disabled: !props.hasRepo },
        { id: 'delete-branch', label: 'Delete…', shortcut: 'Ctrl+Shift+D', disabled: !props.hasRepo },
        { id: 's1', separator: true },
        { id: 'git-flow', label: 'Git Flow…', disabled: !props.hasRepo },
        { id: 'interactive-rebase', label: 'Interactive Rebase…', disabled: !props.hasRepo },
        { id: 'reset-commit', label: 'Reset branch to commit…', disabled: !props.hasRepo },
        { id: 's2', separator: true },
        { id: 'discard-all', label: 'Discard all changes…', shortcut: 'Ctrl+Shift+Backspace', disabled: !props.hasRepo || !props.hasChanges },
        { id: 'stash-all', label: 'Stash all changes', shortcut: 'Ctrl+Shift+S', disabled: !props.hasRepo || !props.hasChanges },
        { id: 's3', separator: true },
        { id: 'update-from-default', label: `Update from ${props.defaultBranch || 'main'}`, shortcut: 'Ctrl+Shift+U', disabled: !props.hasRepo },
        { id: 'compare-branch', label: 'Compare to branch', shortcut: 'Ctrl+Shift+B', disabled: !props.hasRepo },
        { id: 'merge-branch', label: 'Merge into current branch…', shortcut: 'Ctrl+Shift+M', disabled: !props.hasRepo },
        { id: 'squash-merge-branch', label: 'Squash and merge into current branch…', shortcut: 'Ctrl+Shift+H', disabled: !props.hasRepo },
        { id: 'rebase-branch', label: 'Rebase current branch…', shortcut: 'Ctrl+Shift+E', disabled: !props.hasRepo },
        { id: 's4', separator: true },
        { id: 'create-pr', label: 'Create pull request', shortcut: 'Ctrl+R', disabled: !props.hasRepo || !props.isGithubRepo },
      ],
    },
    {
      key: 'tools',
      label: 'Tools',
      items: [
        { id: 'ssh-keys', label: 'SSH Keys & Agent…' },
        { id: 'process-manager', label: 'Process Manager…' },
        { id: 'custom-actions', label: 'Custom Actions…', disabled: !props.hasRepo },
        { id: 's1', separator: true },
        { id: 'remotes', label: 'Multi-Remote Manager…', disabled: !props.hasRepo },
        { id: 'open-bookmarks', label: 'Bookmark Folders…' },
        { id: 'mercurial', label: 'Mercurial (Hg Shelve / Graft)…', disabled: !props.hasRepo },
        { id: 's2', separator: true },
        { id: 'network-settings', label: 'Network & Proxy Settings…' },
        { id: 'open-accounts', label: 'Hosting Accounts (Bitbucket / GitLab / Azure)…' },
      ],
    },
    {
      key: 'help',
      label: 'Help',
      items: [
        { id: 'guide-push', label: 'How to Push a Project to GitHub…' },
        { id: 'shortcuts', label: 'Keyboard shortcuts' },
        { id: 's1', separator: true },
        { id: 'about', label: 'About Valonsy' },
      ],
    },
  ]
)
</script>

<template>
  <nav class="menu-bar" aria-label="Application menu">
    <div v-for="menu in menuItems" :key="menu.key" class="menu-group">
      <button
        type="button"
        class="menu-trigger"
        :class="{ active: openMenu === menu.key }"
        @click="toggleMenu(menu.key)"
        @mouseenter="openMenu && (openMenu = menu.key)"
      >
        {{ menu.label }}
      </button>
      <div v-if="openMenu === menu.key" class="menu-dropdown" role="menu">
        <template v-for="item in menu.items" :key="item.id">
          <div v-if="item.separator" class="menu-separator" />
          <button
            v-else
            type="button"
            class="menu-item"
            :disabled="item.disabled"
            role="menuitem"
            @click="trigger(item)"
          >
            <span class="menu-item-label">{{ item.label }}</span>
            <span v-if="item.shortcut" class="menu-item-shortcut">{{ item.shortcut }}</span>
          </button>
        </template>
      </div>
    </div>
  </nav>
</template>

<style scoped>
.menu-bar {
  display: flex;
  align-items: center;
  height: var(--app-menu-height);
  background-color: var(--toolbar-background-color);
  border-bottom: 1px solid var(--toolbar-border-color);
  padding: 0 var(--section-gap, 12px);
  gap: var(--section-gap-sm, 6px);
  flex-shrink: 0;
  position: relative;
  z-index: 40;
}

.menu-group {
  position: relative;
}

.menu-trigger {
  background: transparent;
  border: none;
  color: var(--toolbar-text-color);
  padding: 4px 9px;
  border-radius: 4px;
  font-size: var(--font-size);
  cursor: pointer;
}

.menu-trigger:hover,
.menu-trigger.active {
  background-color: var(--toolbar-button-hover-background-color);
}

.menu-dropdown {
  position: absolute;
  top: 100%;
  left: 0;
  min-width: 260px;
  max-height: 75vh;
  overflow-y: auto;
  background-color: var(--app-menu-pane-background-color);
  color: var(--app-menu-pane-color);
  border: 1px solid var(--box-border-color);
  border-radius: 6px;
  box-shadow: var(--base-box-shadow);
  padding: var(--section-gap-sm, 6px) 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
  z-index: 50;
}

.menu-separator {
  height: 1px;
  background-color: var(--box-border-color);
  margin: var(--section-gap-sm, 6px) 0;
}

.menu-item {
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--section-gap, 12px);
  background: transparent;
  border: none;
  padding: var(--section-gap-sm, 6px) var(--section-gap, 12px);
  text-align: left;
  cursor: pointer;
  color: inherit;
}

.menu-item:hover:not(:disabled) {
  background-color: var(--box-selected-active-background-color);
  color: var(--box-selected-active-text-color);
}

.menu-item:disabled {
  opacity: 0.45;
  cursor: default;
}

.menu-item-shortcut {
  font-size: var(--font-size-sm);
  opacity: 0.72;
}
</style>
