export interface ShortcutItem {
  keys: readonly string[]
  description: string
}

export interface ShortcutGroup {
  title: string
  items: readonly ShortcutItem[]
}

export const SHORTCUT_GROUPS: readonly ShortcutGroup[] = [
  {
    title: 'General & Interface',
    items: [
      { keys: ['Ctrl', ','], description: 'Open Options / Settings' },
      { keys: ['Ctrl', 'Q'], description: 'Exit application' },
      { keys: ['Esc'], description: 'Close active dialog or toolbar dropdown' },
      { keys: ['Ctrl', '='], description: 'Zoom in interface' },
      { keys: ['Ctrl', '-'], description: 'Zoom out interface' },
      { keys: ['Ctrl', '0'], description: 'Reset interface zoom to 100%' },
    ],
  },
  {
    title: 'Repositories & Remote Sync',
    items: [
      { keys: ['Ctrl', 'N'], description: 'Create new repository' },
      { keys: ['Ctrl', 'O'], description: 'Add local repository' },
      { keys: ['Ctrl', 'Shift', 'O'], description: 'Clone repository' },
      { keys: ['Ctrl', 'T'], description: 'Open Repository list' },
      { keys: ['Ctrl', 'P'], description: 'Push to origin' },
      { keys: ['Ctrl', 'Shift', 'P'], description: 'Pull from origin' },
      { keys: ['Ctrl', 'Shift', 'T'], description: 'Fetch origin' },
      { keys: ['Ctrl', 'Backspace'], description: 'Remove selected repository' },
    ],
  },
  {
    title: 'Navigation & Views',
    items: [
      { keys: ['Ctrl', '1'], description: 'Switch to Changes tab' },
      { keys: ['Ctrl', '2'], description: 'Switch to History tab' },
      { keys: ['Ctrl', '8'], description: 'Contract sidebar width (-16 px)' },
      { keys: ['Ctrl', '9'], description: 'Expand sidebar width (+16 px)' },
      { keys: ['Ctrl', 'B'], description: 'Open Branches list' },
      { keys: ['Ctrl', 'Shift', 'B'], description: 'Compare to branch in History' },
      { keys: ['Ctrl', 'G'], description: 'Focus Commit Summary input' },
      { keys: ['Ctrl', 'H'], description: 'Toggle Stashed Changes view' },
      { keys: ['Ctrl', 'L'], description: 'Toggle Changes filter bar' },
    ],
  },
  {
    title: 'Commit, Stash & Discard',
    items: [
      { keys: ['Ctrl', 'Enter'], description: 'Commit staged / selected changes (in Summary or Description)' },
      { keys: ['Ctrl', 'Shift', 'S'], description: 'Stash all uncommitted changes' },
      { keys: ['Ctrl', 'Shift', 'Backspace'], description: 'Discard all uncommitted changes' },
    ],
  },
  {
    title: 'Branches & Merges',
    items: [
      { keys: ['Ctrl', 'Shift', 'N'], description: 'Create new branch' },
      { keys: ['Ctrl', 'Shift', 'R'], description: 'Rename current branch' },
      { keys: ['Ctrl', 'Shift', 'D'], description: 'Delete branch' },
      { keys: ['Ctrl', 'Shift', 'U'], description: 'Update from default branch' },
      { keys: ['Ctrl', 'Shift', 'M'], description: 'Merge into current branch' },
      { keys: ['Ctrl', 'Shift', 'H'], description: 'Squash and merge into current branch' },
      { keys: ['Ctrl', 'Shift', 'E'], description: 'Rebase current branch' },
    ],
  },
  {
    title: 'External Tools & GitHub',
    items: [
      { keys: ['Ctrl', 'R'], description: 'Create Pull Request online' },
      { keys: ['Ctrl', 'Shift', 'G'], description: 'View repository online' },
      { keys: ['Ctrl', '`'], description: 'Open repository in configured terminal' },
      { keys: ['Ctrl', 'Shift', 'F'], description: 'Show repository in File Manager' },
      { keys: ['Ctrl', 'Shift', 'A'], description: 'Open repository in external editor' },
    ],
  },
  {
    title: 'Text Editing',
    items: [
      { keys: ['Ctrl', 'Z'], description: 'Undo text input' },
      { keys: ['Ctrl', 'Y'], description: 'Redo text input' },
      { keys: ['Ctrl', 'C'], description: 'Copy selection' },
      { keys: ['Ctrl', 'V'], description: 'Paste from clipboard' },
      { keys: ['Ctrl', 'A'], description: 'Select all text' },
      { keys: ['Ctrl', 'F'], description: 'Find text' },
    ],
  },
]
