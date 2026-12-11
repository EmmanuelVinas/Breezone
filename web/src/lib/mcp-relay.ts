/**
 * Relays an MCP client (stdio, a message per line) to the server with curl, for a certificate the
 * client refuses: `-k` skips the usual checks, but curl still refuses any key other than the
 * pinned one, before sending anything. The token goes through stdin, out of the list of processes.
 * A refusal (22: HTTP error, 90: another key) ends it, so that the client shows it as failed.
 */
export const RELAY =
  'while IFS= read -r m; do r=$(printf "header = \\"Authorization: Bearer %s\\"\\n" "$BREEZONE_TOKEN" | ' +
  'curl -q -sSfk --max-time 60 --proto =https --pinnedpubkey "$BREEZONE_PIN" -K - -H "Content-Type: application/json" --data-raw "$m" "$BREEZONE_URL") || ' +
  'case $? in 22|90) exit 1;; esac; if [ -n "$r" ]; then printf "%s\\n" "$r"; fi; done'

export type Relay = { endpoint: string; token: string; pin: string }

const quoted = (s: string) => `'${s.replaceAll("'", "'\\''")}'`

const env = ({ endpoint, token, pin }: Relay) => ({
  BREEZONE_URL: endpoint,
  BREEZONE_PIN: pin,
  BREEZONE_TOKEN: token,
})

/** The command that adds the relay to Claude Code. */
export const relayCommand = (r: Relay) =>
  [
    "claude mcp add breezone",
    ...Object.entries(env(r)).map(([k, v]) => `--env ${quoted(`${k}=${v}`)}`),
    `-- sh -c ${quoted(RELAY)}`,
  ].join(" ")

/** The same for the other MCP clients. */
export const relayConfig = (r: Relay) => ({
  mcpServers: {
    breezone: { command: "sh", args: ["-c", RELAY], env: env(r) },
  },
})
