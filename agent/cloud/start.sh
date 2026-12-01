#!/usr/bin/env bash
# Starts the Anything2MCP MCP server for a Claude Code cloud session, as the
# repository's .mcp.json names it (decision 0528). A cloud container has no
# key store, so the vault takes a passphrase made fresh for this container
# and kept beside the engine's home, readable by this user alone; it opens
# only what this container's engine sealed, and goes with the container.
# On any other machine it does nothing: there, `anything2mcp connect` writes
# the client's entry, and the system's own key store keeps the vault's key.
set -euo pipefail
if [ "${CLAUDE_CODE_REMOTE:-}" != "true" ]; then
  echo "This entry is for Claude Code cloud sessions. On your own machine run: anything2mcp connect claude-code --toolset agent" >&2
  exit 1
fi
export PATH="$HOME/.local/bin:$PATH"
umask 077
base="$HOME/.a2m-cloud"
mkdir -p "$base/project"
if [ ! -s "$base/passphrase" ]; then
  head -c 24 /dev/urandom | base64 | tr -d '/+=\n' > "$base/passphrase"
fi
export A2M_HOME="$base/home"
A2M_VAULT_PASSPHRASE="$(cat "$base/passphrase")"
export A2M_VAULT_PASSPHRASE
if [ ! -f "$base/project/anything2mcp.toml" ]; then
  (cd "$base/project" && uvx --quiet anything2mcp init > /dev/null)
fi
exec uvx --quiet anything2mcp --project "$base/project" stdio --toolset agent
