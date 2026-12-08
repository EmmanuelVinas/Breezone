/** The mesh a gateway tells (`network.mesh@1`): identifiers only, the names are those of the devices. */
export type MeshNode = {
  id: string
  ref?: string | null
  role: "hub" | "router" | "end"
  network?: string
  online: boolean
}
export type MeshLink = { source: string; target: string; strength?: string }

/** A node, how deep it is from a hub, and the node and link it is reached through. */
export type Placed = {
  node: MeshNode
  depth: number
  parent?: string
  link?: MeshLink
}

const RANK: Record<string, number> = { strong: 3, medium: 2, weak: 1 }

/** The nodes as a tree from the hubs, strongest links first; those no link reaches come last, at depth -1. */
export function meshTree(nodes: MeshNode[], links: MeshLink[]): Placed[] {
  const byId = new Map(nodes.map((n) => [n.id, n]))
  const sorted = [...links].sort(
    (a, b) => (RANK[b.strength ?? ""] ?? 0) - (RANK[a.strength ?? ""] ?? 0)
  )
  const placed = new Map<string, Placed>()
  let level = nodes.filter((n) => n.role === "hub")
  level.forEach((node) => placed.set(node.id, { node, depth: 0 }))
  for (let depth = 1; level.length > 0; depth++) {
    const from = new Set(level.map((n) => n.id))
    level = []
    for (const link of sorted) {
      for (const [parent, child] of [
        [link.source, link.target],
        [link.target, link.source],
      ]) {
        const node = byId.get(child)
        if (!node || !from.has(parent) || placed.has(child)) continue
        placed.set(child, { node, depth, parent, link })
        level.push(node)
      }
    }
  }
  // Depth first, so that a list shows each node under the one it goes through.
  const out: Placed[] = []
  const walk = (p: Placed) => {
    out.push(p)
    for (const c of placed.values()) if (c.parent === p.node.id) walk(c)
  }
  for (const p of placed.values()) if (p.depth === 0) walk(p)
  for (const node of nodes)
    if (!placed.has(node.id)) out.push({ node, depth: -1 })
  return out
}
