# Troubleshooting

Every answer from Anything2MCP that is not a success carries a class, a code, a message, and a `fix` that says what to do next. Start with `anything2mcp doctor`, which checks this machine and names what is missing.

| You see | What it means | What to do |
| --- | --- | --- |
| The program exits at once with no output (Windows) | A build older than 0.1.0 needed the Visual C++ runtime | Use 0.1.0 or later, which needs nothing installed |
| `vault_passphrase_missing` | On Linux without a key store, the vault needs a passphrase | Set `A2M_VAULT_PASSPHRASE` (16 characters or more) in the shell, and keep it |
| `socket_path_too_long` | The engine's folder is on a path too long for a local socket | Set `A2M_HOME` to a shorter path; the message gives the longest that works |
| `needs_person` with a link | A publish or another person's act waits for you | Open the link on the same machine and approve |
| `needs_approval` | A write waits for your approval; nothing was written | Open the link, approve, then have your agent resume the run |
| `approval_refused`, status `expired` | An approval page waited 15 minutes with no answer, which counts as a decline | Call the tool again; a new approval is asked for |
| The page waits and no prompt appears (Windows) | Windows Hello opened behind other windows | Look for "Windows Security" on the taskbar |
| `presence` is `component_missing` in `doctor` | Nothing on this machine can show an approval prompt, as in a container | Run on a desktop session; on Linux, install the polkit policy with the command `doctor` gives |
| `not_found` when calling a tool | No published tool has that name yet, or its publish still waits for you | `anything2mcp status <target>` says what waits |
| `publish_gates_not_passed` | A drafted tool has not passed its checks | Its `fix` names the draft; remove it or make it pass, then ask again |
| `drift` | The software changed in a way the tool does not expect | Ask your agent to propose a repair; you approve it like any change |
| `-32700` from `stdio` when piping by hand on Windows | Older builds refused the byte-order mark Windows PowerShell adds | Use 0.1.0 or later |

On Windows PowerShell 5.1, JSON passed as an argument needs its inner quotes escaped: `--input '{\"order_id\": \"A-100\"}'`.
