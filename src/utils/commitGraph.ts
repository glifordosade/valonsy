import type { CommitInfo } from '../types/desktop'

export interface GraphEdge {
  fromLane: number
  toLane: number
  colorIndex: number
  half: 'top' | 'bottom'
}

export interface CommitGraphRow {
  sha: string
  lane: number
  colorIndex: number
  laneCount: number
  isMerge: boolean
  isHead: boolean
  edges: GraphEdge[]
}

export const GRAPH_PALETTE = [
  '#2f81f7',
  '#d29922',
  '#f778ba',
  '#2ea043',
  '#a371f7',
  '#39c5cf',
  '#f85149',
] as const

interface LaneSlot {
  sha: string
  colorIndex: number
}

function allocBranchColor(nextColorRef: { value: number }, avoidColorIndex?: number): number {
  let color = nextColorRef.value++ % GRAPH_PALETTE.length
  if (GRAPH_PALETTE.length > 1 && color === avoidColorIndex) {
    color = nextColorRef.value++ % GRAPH_PALETTE.length
  }
  return color
}

/**
 * Compute per-commit SVG branch lanes & join/split edges from ordered commit parent links.
 * Preserves leftmost (primary/mainline) lane ownership when a side branch already referenced
 * the same parent earlier in the log, and avoids drawing phantom vertical pass-through stubs
 * on newly opened lanes.
 */
export function computeCommitGraph(commits: readonly CommitInfo[]): CommitGraphRow[] {
  const lanes: Array<LaneSlot | null> = []
  const nextColorRef = { value: 0 }
  const rows: CommitGraphRow[] = []

  for (const commit of commits) {
    const incoming: number[] = []
    for (let i = 0; i < lanes.length; i++) {
      if (lanes[i]?.sha === commit.sha) {
        incoming.push(i)
      }
    }

    let lane: number
    let colorIndex: number
    if (incoming.length > 0) {
      // Leftmost incoming lane owns the commit row so mainline trunks stay unbroken.
      lane = incoming[0]
      colorIndex = lanes[lane]!.colorIndex
    } else {
      const free = lanes.indexOf(null)
      if (free >= 0) {
        lane = free
      } else {
        lane = lanes.length
        lanes.push(null)
      }
      colorIndex = allocBranchColor(nextColorRef)
    }

    const edges: GraphEdge[] = []
    const beforeCount = lanes.length

    // Incoming top-half segments leading into this row
    for (let i = 0; i < beforeCount; i++) {
      const slot = lanes[i]
      if (!slot) continue
      if (slot.sha === commit.sha) {
        edges.push({ fromLane: i, toLane: lane, colorIndex: slot.colorIndex, half: 'top' })
      } else {
        edges.push({ fromLane: i, toLane: i, colorIndex: slot.colorIndex, half: 'top' })
      }
    }

    // Clear all consumed slots that pointed to this commit
    for (const idx of incoming) {
      lanes[idx] = null
    }

    // Snapshot pre-existing active lanes BEFORE allocating this commit's parent edges
    // so newly created branch-out lanes never receive bogus straight vertical stems.
    const passThroughLanes: Array<{ lane: number; colorIndex: number }> = []
    for (let i = 0; i < lanes.length; i++) {
      const slot = lanes[i]
      if (slot) {
        passThroughLanes.push({ lane: i, colorIndex: slot.colorIndex })
      }
    }

    for (const pt of passThroughLanes) {
      edges.push({
        fromLane: pt.lane,
        toLane: pt.lane,
        colorIndex: pt.colorIndex,
        half: 'bottom',
      })
    }

    // Assign parent continuation lanes for bottom-half segments
    const parents = commit.parents
    if (parents.length > 0) {
      const p0 = parents[0]
      // Keep first-parent p0 on the commit's own lane so mainline/branch trunks stay straight
      // even when another lane already references p0 (that other lane converges into p0 at its row).
      lanes[lane] = { sha: p0, colorIndex }
      edges.push({ fromLane: lane, toLane: lane, colorIndex, half: 'bottom' })

      for (let pIdx = 1; pIdx < parents.length; pIdx++) {
        const parentSha = parents[pIdx]
        if (!parentSha || parentSha === p0) continue

        const existingIdx = lanes.findIndex(s => s?.sha === parentSha)
        if (existingIdx >= 0) {
          edges.push({
            fromLane: lane,
            toLane: existingIdx,
            colorIndex: lanes[existingIdx]!.colorIndex,
            half: 'bottom',
          })
        } else {
          const branchColor = allocBranchColor(nextColorRef, colorIndex)
          let targetLane = lanes.indexOf(null)
          if (targetLane < 0) {
            targetLane = lanes.length
            lanes.push(null)
          }
          lanes[targetLane] = { sha: parentSha, colorIndex: branchColor }
          edges.push({
            fromLane: lane,
            toLane: targetLane,
            colorIndex: branchColor,
            half: 'bottom',
          })
        }
      }
    }

    // Trim trailing null lanes so graph width adapts dynamically
    while (lanes.length > 0 && lanes[lanes.length - 1] === null) {
      lanes.pop()
    }

    const maxEdgeLane = edges.reduce((m, e) => Math.max(m, e.fromLane, e.toLane), lane)
    const isHead = commit.refs.some(r => r === 'HEAD' || r.startsWith('HEAD -> '))
    rows.push({
      sha: commit.sha,
      lane,
      colorIndex,
      laneCount: Math.max(1, maxEdgeLane + 1),
      isMerge: parents.length > 1,
      isHead,
      edges,
    })
  }

  return rows
}
