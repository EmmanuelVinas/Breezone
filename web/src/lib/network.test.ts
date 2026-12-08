import { describe, expect, it } from "vitest"
import { meshTree, type MeshNode } from "./network"

const node = (id: string, role: MeshNode["role"] = "end"): MeshNode => ({
  id,
  role,
  online: true,
})

describe("meshTree", () => {
  it("puts each node under the best link towards a hub", () => {
    const nodes = [node("c", "hub"), node("p", "router"), node("s"), node("x")]
    const tree = meshTree(nodes, [
      { source: "c", target: "p", strength: "strong" },
      { source: "s", target: "c", strength: "weak" },
      { source: "s", target: "p", strength: "strong" },
    ])
    expect(tree.map((p) => [p.node.id, p.depth, p.parent])).toEqual([
      ["c", 0, undefined],
      ["p", 1, "c"],
      ["s", 1, "c"],
      ["x", -1, undefined],
    ])
  })

  it("keeps every node when there is no hub", () => {
    expect(meshTree([node("a")], []).map((p) => p.depth)).toEqual([-1])
  })
})
