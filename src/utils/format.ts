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

import type { Account, HostProvider } from '../types/desktop'

export function parseHostRemoteUrl(
  remoteUrl: string | null
): { host: string; hostUrl: string; segments: string[]; providerHint: HostProvider } | null {
  if (!remoteUrl) return null
  const trimmed = remoteUrl.trim().replace(/\/+$/, '').replace(/\.git$/, '')
  let scheme = 'https'
  let host = ''
  let pathPart = ''

  const urlMatch = trimmed.match(/^(https?|ssh):\/\/([^/]+)\/(.+)$/i)
  if (urlMatch) {
    scheme = urlMatch[1].toLowerCase() === 'http' ? 'http' : 'https'
    const rawHost = urlMatch[2]
    host = rawHost.split('@').pop()!.toLowerCase()
    pathPart = urlMatch[3]
  } else {
    const scpMatch = trimmed.match(/^(?:[^@]+@)?([^:/]+):(.+)$/)
    if (!scpMatch) return null
    host = scpMatch[1].toLowerCase()
    pathPart = scpMatch[2]
  }

  const segments = pathPart.split('/').filter(Boolean)
  if (!host || segments.length === 0) return null

  const providerHint: HostProvider = host.includes('gitlab')
    ? 'gitlab'
    : host.includes('bitbucket.org')
      ? 'bitbucket'
      : host.includes('dev.azure.com') || host.endsWith('.visualstudio.com') || host === 'ssh.dev.azure.com'
        ? 'azure-devops'
        : host === 'github.com'
          ? 'github'
          : 'github-enterprise'

  return {
    host,
    hostUrl: `${scheme}://${host}`,
    segments,
    providerHint,
  }
}

export function parseGitHubOwnerRepo(remoteUrl: string | null): { owner: string; repo: string; hostUrl: string } | null {
  const parsed = parseHostRemoteUrl(remoteUrl)
  if (!parsed || parsed.segments.length < 2) return null
  return {
    hostUrl: parsed.hostUrl,
    owner: parsed.segments[0],
    repo: parsed.segments[1],
  }
}

export function buildHostRepoWebUrl(remoteUrl: string | null, provider?: HostProvider): string | null {
  const parsed = parseHostRemoteUrl(remoteUrl)
  if (!parsed) return null
  const p = provider ?? parsed.providerHint
  if (p === 'azure-devops') {
    if (parsed.host === 'ssh.dev.azure.com' && parsed.segments[0] === 'v3' && parsed.segments.length >= 4) {
      return `https://dev.azure.com/${parsed.segments[1]}/${encodeURIComponent(parsed.segments[2])}/_git/${encodeURIComponent(parsed.segments[3])}`
    }
    if (parsed.host.endsWith('.visualstudio.com') && parsed.segments[1] === '_git' && parsed.segments.length >= 3) {
      const org = parsed.host.split('.')[0]
      return `https://dev.azure.com/${org}/${encodeURIComponent(parsed.segments[0])}/_git/${encodeURIComponent(parsed.segments[2])}`
    }
  }
  return `${parsed.hostUrl}/${parsed.segments.join('/')}`
}

export function buildHostCreatePrWebUrl(
  remoteUrl: string | null,
  branch: string,
  provider?: HostProvider
): string | null {
  const base = buildHostRepoWebUrl(remoteUrl, provider)
  const parsed = parseHostRemoteUrl(remoteUrl)
  if (!base || !parsed) return null
  const p = provider ?? parsed.providerHint
  const encBranch = encodeURIComponent(branch)
  if (p === 'gitlab') {
    return `${base}/-/merge_requests/new?merge_request[source_branch]=${encBranch}`
  }
  if (p === 'bitbucket') {
    return `${base}/pull-requests/new?source=${encBranch}`
  }
  if (p === 'azure-devops') {
    return `${base}/pullrequestcreate?sourceRef=${encBranch}`
  }
  return `${base}/compare/${encBranch}?expand=1`
}

export function resolveAccountGitCreds(
  matchingAcc: Account | null | undefined,
  overrideUser?: string,
  overridePass?: string
): { token: string | null; username: string | null; password: string | null } {
  let username = overrideUser ?? null
  let password = overridePass ?? null
  let token: string | null = null
  if (!overrideUser && matchingAcc) {
    if (matchingAcc.provider === 'bitbucket' && matchingAcc.token.includes(':')) {
      const idx = matchingAcc.token.indexOf(':')
      username = matchingAcc.token.slice(0, idx)
      password = matchingAcc.token.slice(idx + 1)
    } else if (matchingAcc.provider === 'gitlab') {
      username = 'oauth2'
      password = matchingAcc.token
    } else if (matchingAcc.provider === 'azure-devops') {
      username = matchingAcc.login || 'pat'
      password = matchingAcc.token
    } else {
      token = matchingAcc.token
    }
  }
  return { token, username, password }
}

export function expandTabs(text: string, tabSize: number): string {
  return text.replace(/\t/g, ' '.repeat(tabSize))
}

export function joinFsPath(base: string, rel: string): string {
  const cleanRel = rel.trim()
  if (!cleanRel) return base
  const useBackslash = base.includes('\\')
  const sep = useBackslash ? '\\' : '/'
  const trimmedBase = base.replace(/[\\/]+$/, '')
  const normalizedRel = cleanRel.replace(/^[\\/]+/, '').replace(/[\\/]+/g, sep)
  return `${trimmedBase}${sep}${normalizedRel}`
}
