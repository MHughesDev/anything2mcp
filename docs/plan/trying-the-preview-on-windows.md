# Trying the preview on Windows

How a person tries Anything2MCP on a Windows 11 machine before release 0.1 is published, from the Windows tester kit that CI builds, and what to write down. The same run makes three checks that only a person at the machine can make ([decision 0476](../decisions/0476-version-0-1-is-a-preview-and-the-checks-a-person-makes-move-to-before-1-0.md)): the Windows presence prompt for one publish and one write (package 3.6), the first hour timed with a person (package 5.6), and the first use from a Windows machine (package OS5). Nothing here touches a real application: the only system it reads is the test application in the kit.

## What you need

- Windows 11 on x64, signed in at the machine itself, not over remote desktop: the presence prompt refuses a remote session by design.
- Windows Hello set up, a PIN at least (Settings, Accounts, Sign-in options). The prompt is Windows Hello's.
- A GitHub account that can open the repository's Actions page, to download the kit. No Rust, Python, or Node is needed.

## Get the kit

1. Open the repository's Actions page, signed in to GitHub (an artifact is downloaded only when signed in), choose the newest run of **CI** on `main` (or on the open pull request), and scroll to **Artifacts**. A kit is kept for 14 days; if the newest run has none, it is older than that or a check failed, and a later run will have one.
2. Download `windows-tester-kit` and unzip it, for example to `C:\a2m-kit`. It holds `anything2mcp.exe`, `example-app.exe` (the test application, an imaginary order system), `write-project` (a finished project with a write tool over the test application, for the write's prompt), the wheel, `THIRD-PARTY-NOTICES.txt`, and this guide as `README.md`. The guide's links point into the repository and do not open from the kit; read them on the repository's page.
3. Windows may warn that the programs are from an unknown publisher: the kit is not signed yet. Choose to run them anyway, or unblock the zip first (its Properties, Unblock).
4. No Visual C++ runtime is needed: the programs link it statically ([decision 0517](../decisions/0517-windows-builds-link-the-c-runtime-statically.md)). A kit built before that decision exits at once with no output on a machine without the runtime; take a newer kit, or install the runtime (`winget install Microsoft.VCRedist.2015+.x64`).

## Run it

Note the time when you start. Open two PowerShell windows.

In the first, start the test application and leave it running:

```powershell
C:\a2m-kit\example-app.exe      # example-app is listening on http://127.0.0.1:4010
```

In the second. The commands are written for Windows PowerShell 5.1, the one Windows 11 ships, which needs the backslashes before the quotes inside the JSON; in PowerShell 7 (`pwsh`), write the JSON without them, as `'{"order_id": "A-100"}'`.

```powershell
$env:Path = "C:\a2m-kit;$env:Path"
mkdir $HOME\a2m-try; cd $HOME\a2m-try
$env:A2M_HOME = "$HOME\a2m-try\home"
mkdir first-project; cd first-project

anything2mcp --version
anything2mcp doctor                      # what this machine lacks, if anything
# If doctor says the key store cannot be reached, choose a passphrase of at
# least 16 characters, keep it, and set it in this window before going on:
#   $env:A2M_VAULT_PASSPHRASE = "<your passphrase>"
anything2mcp init
anything2mcp add example --address http://127.0.0.1:4010/ --kind http
anything2mcp try example --tool example_api_orders_get --input '{\"order_id\": \"A-100\"}'
```

The try should end with `status: completed` and the order of `Example Customer One`. Then make the proven reads tools:

```powershell
anything2mcp ready example
# Seven reads are ready and `example_api_stock_get` is left alone (the test
# application fails every third call), so no publish is asked for yet. Remove
# that draft, as `next` names, then ask again:
anything2mcp draft delete example --file operations/api_stock_get.yaml
anything2mcp ready example --version 1.0.0
```

The last command answers `needs_person` with a link. Its words tell an agent to give the person the link and stop: at this window, you are that person. Open it in your browser on this machine; it is good for 15 minutes, and running the command again gives its link again, or a fresh one once it has ended. Until the publish, `anything2mcp call` answers `not_found`: no published tool has that name yet.

## The presence prompt (package 3.6)

The page shows what will be published and which gates ran. When you press a button, the Windows Hello prompt ("Windows Security") may open behind other windows while the page waits: if none appears within a few seconds, look for it on the taskbar. Check each of these, and write down what happened:

1. **Cancel.** Press Carry out, and cancel the Windows Hello prompt. The page says nothing was published, and `anything2mcp ready example --version 1.0.0` still answers `needs_person`.
2. **Pass.** Press Carry out again and pass the prompt with your PIN or face. The page says it was published.
3. `anything2mcp ready example --version 1.0.0` now says the version is published, and this reads the order through the published tool:

   ```powershell
   anything2mcp call example_api_orders_get --input '{\"order_id\": \"A-100\"}'
   ```

Note the time again: from the start to this call is the first hour's measure (package 5.6, whose bar is under ten minutes).

## A write, approved through the prompt (package 3.6)

The kit's `write-project` holds a write tool, `example_line_item_upsert`, that adds or changes a line of an order in the test application. It has its own engine home, so that it stays apart from the first project. In the second window:

```powershell
cd $HOME\a2m-try
Copy-Item -Recurse C:\a2m-kit\write-project .\write-project
cd write-project
$env:A2M_HOME = "$HOME\a2m-try\home-write"
anything2mcp test example
anything2mcp version publish example
```

The publish answers `needs_person` with a link: open it, press Carry out, and pass the Windows Hello prompt, as before. Then open <http://127.0.0.1:4010/api/orders/A-102/items/L-300> in the browser: the test application says `not_found`, since the line does not exist yet. Now ask for the write:

```powershell
anything2mcp tool call example_line_item_upsert --input '{\"order_id\": \"A-102\", \"item_code\": \"L-300\", \"description\": \"New rail\", \"quantity\": 3, \"length_in\": \"12 ft 6 in\"}'
```

It answers `needs_approval`, with a `run_id` and a link, and writes nothing. Check each of these, and write down what happened:

1. **Cancel.** Open the link, press Approve, and cancel the Windows Hello prompt. Reload the test application's page: still `not_found`.
2. **Pass.** Press Approve again and pass the prompt. The page says Approved, and still nothing is written until the run is carried on.
3. Carry the run on, with the `run_id` the call gave:

   ```powershell
   anything2mcp run resume <run_id>
   ```

   It ends `status: completed`: the engine wrote the line once and read it back. Reload the test application's page: the line is there, with `"quantity":3` and `"length_in":"150"` (12 ft 6 in, in inches). That page is the test application's own answer, not Anything2MCP's.

## Connect an agent

Any MCP client that starts a program over standard input and output can use the published tool. In its configuration, with full paths:

```json
{ "mcpServers": { "anything2mcp": {
    "command": "C:\\a2m-kit\\anything2mcp.exe",
    "args": ["stdio", "--project", "C:\\Users\\YOU\\a2m-try\\first-project"],
    "env": { "A2M_HOME": "C:\\Users\\YOU\\a2m-try\\home" }
} } }
```

Ask the agent to read order A-100. It should call `example_api_orders_get` and get the same answer.

## Stop

```powershell
anything2mcp engine stop                  # the write project's engine
$env:A2M_HOME = "$HOME\a2m-try\home"
anything2mcp engine stop                  # the first project's engine
```

Then close the test application's window with Ctrl+C. Everything the run made is under `$HOME\a2m-try`; delete that folder to remove it.

## What to write down

For each step: what you ran, what it answered (copy the text), and anything that surprised you, as plain notes. Above all:

- whether the Windows Hello prompt appeared for the publish and for the write, what it said each time, and whether cancelling published or wrote nothing;
- the two times, and where the time went;
- every answer that was an error, with its code;
- what `anything2mcp doctor` said.

An agent turns the notes into entries in [the copy test results](../reviews/field-tests.md) and the rows 3.6, 5.6, and OS5 of the [roadmap](roadmap.md).
