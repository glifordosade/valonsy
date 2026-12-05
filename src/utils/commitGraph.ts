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
  edges: GraphEdge[]
}

export const GRAPH_PALETTE = [
  '#2f81f7',
  '#2ea043',
  '#d29922',
  '#a371f7',
  '#f778ba',
  '#39c5cf',
  '#f85149',
] as const

interface LaneSlot {
  sha: string
  colorIndex: number
}

/**
 * Compute per-commit SVG branch lanes & join/split edges from ordered commit parent links.
 */
export function computeCommitGraph(commits: readonly CommitInfo[]): CommitGraphRow[] {
  let lanes: Array<LaneSlot | null> = []
  let nextColor = 0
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
      colorIndex = nextColor++ % GRAPH_PALETTE.length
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

    // Clear consumed slots pointing to this commit
    for (const idx of incoming) {
      lanes[idx] = null
    }

    // Assign parent continuation lanes for bottom-half segments
    const parents = commit.parents
    if (parents.length > 0) {
      const p0 = parents[0]
      const existingP0 = lanes.findIndex(s => s?.sha === p0)
      if (existingP0 >= 0) {
        edges.push({
          fromLane: lane,
          toLane: existingP0,
          colorIndex: lanes[existingP0]!.colorIndex,
          half: 'bottom',
        })
      } else {
        lanes[lane] = { sha: p0, colorIndex }
        edges.push({ fromLane: lane, toLane: lane, colorIndex, half: 'bottom' })
      }

      for (let pIdx = 1; pIdx < parents.length; pIdx++) {
        const parentSha = parents[pIdx]
        const existingIdx = lanes.findIndex(s => s?.sha === parentSha)
        if (existingIdx >= 0) {
          edges.push({
            fromLane: lane,
            toLane: existingIdx,
            colorIndex: lanes[existingIdx]!.colorIndex,
            half: 'bottom',
          })
        } else {
          const branchColor = nextColor++ % GRAPH_PALETTE.length
          let targetLane = lanes.indexOf(null)
          if (targetLane < 0) {
            targetLane = lanes.length
            lanes.push(null)
          }
          lanes[targetLane] = { sha: parentSha, colorIndex: branchColor }
          edges.push({ fromLane: lane, toLane: targetLane, colorIndex: branchColor, half: 'bottom' })
        }
      }
    }

    // Pass-through lanes (other active branches continuing below)
    for (let i = 0; i < lanes.length; i++) {
      const slot = lanes[i]
      if (!slot) continue
      const alreadyDrawnStraight = edges.some(
        e => e.half === 'bottom' && e.fromLane === i && e.toLane === i
      )
      if (!alreadyDrawnStraight) {
        edges.push({ fromLane: i, toLane: i, colorIndex: slot.colorIndex, half: 'bottom' })
      }
    }

    // Trim trailing null lanes so graph width adapts dynamically
    while (lanes.length > 0 && lanes[lanes.length - 1] === null) {
      lanes.pop()
    }

    const maxEdgeLane = edges.reduce((m, e) => Math.max(m, e.fromLane, e.toLane), lane)
    rows.push({
      sha: commit.sha,
      lane,
      colorIndex,
      laneCount: Math.max(1, maxEdgeLane + 1),
      edges,
    })
  }

  return rows
}
