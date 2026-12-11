import { describe, expect, it } from "vitest"
import { RELAY, relayCommand, relayConfig } from "./mcp-relay"

const relay = {
  endpoint: "https://nas.example.org:8428/mcp",
  token: "bzt_abc",
  pin: "sha256//AAAA=",
}

describe("the relay of an MCP client", () => {
  it("never skips the checks without pinning the key", () => {
    expect(RELAY).toContain("--pinnedpubkey")
    expect(RELAY).not.toContain("'")
  })

  it("gives a command and a configuration", () => {
    expect(relayCommand(relay)).toBe(
      "claude mcp add breezone --env 'BREEZONE_URL=https://nas.example.org:8428/mcp' --env 'BREEZONE_PIN=sha256//AAAA=' --env 'BREEZONE_TOKEN=bzt_abc' -- sh -c '" +
        RELAY +
        "'"
    )
    expect(relayConfig(relay).mcpServers.breezone.env.BREEZONE_PIN).toBe(
      "sha256//AAAA="
    )
  })

  it("quotes what the shell would read", () => {
    expect(
      relayCommand({ ...relay, endpoint: "https://x/$(id)'/mcp" })
    ).toContain("'BREEZONE_URL=https://x/$(id)'\\''/mcp'")
  })
})
