export function formatRelativeTime(unixSeconds: number, preferAbsolute = false): string {
  if (!unixSeconds) return 'just now'
  const date = new Date(unixSeconds * 1000)
  if (preferAbsolute) {
    return date.toLocaleString(undefined, {
      year: 'numeric',
      month: 'short',
      day: 'numeric',
      hour: '2-digit',
      minute: '2-digit',
    })
  }
  const diffSec = Math.max(0, Math.floor((Date.now() - date.getTime()) / 1000))
  if (diffSec < 60) return 'just now'
  const mins = Math.floor(diffSec / 60)
  if (mins < 60) return `${mins} minute${mins === 1 ? '' : 's'} ago`
  const hours = Math.floor(mins / 60)
  if (hours < 24) return `${hours} hour${hours === 1 ? '' : 's'} ago`
  const days = Math.floor(hours / 24)
  if (days < 30) return `${days} day${days === 1 ? '' : 's'} ago`
  const months = Math.floor(days / 30)
  if (months < 12) return `${months} month${months === 1 ? '' : 's'} ago`
  const years = Math.floor(months / 12)
  return `${years} year${years === 1 ? '' : 's'} ago`
}

export function getAvatarColor(seed: string): string {
  const palette = [
    '#0366d6',
    '#28a745',
    '#6f42c1',
    '#d73a49',
    '#e36209',
    '#005cc5',
    '#22863a',
    '#5a32a3',
  ]
  let hash = 0
  for (let i = 0; i < seed.length; i++) {
    hash = (hash * 31 + seed.charCodeAt(i)) | 0
  }
  return palette[Math.abs(hash) % palette.length]
}

export function getInitials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean)
  if (parts.length === 0) return 'GH'
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase()
  return (parts[0][0] + parts[parts.length - 1][0]).toUpperCase()
}

export function extractRepoNameFromUrl(url: string): string {
  const cleaned = url.trim().replace(/\/+$/, '').replace(/\.git$/, '')
  const parts = cleaned.split(/[/:]/).filter(Boolean)
  return parts[parts.length - 1] || 'repository'
}

export function parseGitHubOwnerRepo(remoteUrl: string | null): { owner: string; repo: string; hostUrl: string } | null {
  if (!remoteUrl) return null
  const trimmed = remoteUrl.trim().replace(/\.git$/, '')
  const httpsMatch = trimmed.match(/^https?:\/\/([^/]+)\/([^/]+)\/([^/]+)$/)
  if (httpsMatch) {
    return {
      hostUrl: `https://${httpsMatch[1]}`,
      owner: httpsMatch[2],
      repo: httpsMatch[3],
    }
  }
  const sshMatch = trimmed.match(/^git@([^:]+):([^/]+)\/([^/]+)$/)
  if (sshMatch) {
    return {
      hostUrl: `https://${sshMatch[1]}`,
      owner: sshMatch[2],
      repo: sshMatch[3],
    }
  }
  return null
}

export function expandTabs(text: string, tabSize: number): string {
  return text.replace(/\t/g, ' '.repeat(tabSize))
}
