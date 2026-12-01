# Safety and approvals

Anything2MCP lets your agent act in software on your behalf, so it is built to keep you in control and to make every action checkable.

## You approve what matters

- **Publishing** a tool needs you, unless you have granted your agent full autonomy. The page shows exactly what will go live, which checks ran, and what each tool may do, ordered by risk.
- **Every write** waits for your approval by default. The page shows the change, record by record, before anything is sent.
- **Approval is confirmed by your operating system**: Windows Hello, Touch ID or your account password on macOS, or polkit on a Linux desktop. Your agent can ask; it cannot approve, and no command or tool does it for you.
- **You choose how much your agent may do without asking**, per scope and until an expiry, with `anything2mcp autonomy grant`. Your agent can never raise its own level.

The prompt guards against a mistaken, runaway, or manipulated agent. It does not guard against a hostile program already running as your user, which could change your files directly.

## Every write is checked

1. The intent is recorded in a ledger before the write is sent.
2. The write is sent once.
3. The value is read back from the system and compared with the intent.
4. A run whose answer was lost is reconciled by reading the system before anything is sent again.

Where a system offers no way to read a value back, the operation must be declared irreversible, you approve it as that, it is never sent twice, and its result is never called verified.

## Why you can trust the result

These are not promises in prose alone. The steps above rest on the nine rules of the ledger, and each rule is a test that must pass on Windows, macOS, and Linux before any change merges. Tests prove a write by asking the test system what it stored. They also cut the connection after a write was sent, end the session before the write, make an approval stale, and kill the program at a random point during an approved write; in every case the write lands once or not at all, and never twice. Approved writes have also been made against widely used open-source software the project runs itself, each confirmed in that software's own store. The [README](../../README.md#why-you-can-trust-it) gives the evidence, with links, and the [security model](../spec/5-security/501-security-model.md) lists the threats the design answers.

## Secrets stay with you

Passwords, tokens, and cookies are kept in an encrypted vault on your machine, in your operating system's key store where it has one. They never appear in a tool's input or result, in logs, traces, or recordings, or in anything your agent sees. When a sign-in or a secret is needed, you type it on the engine's own page.

## It operates openly

- The browser it drives has its own profile; it never reads or drives your everyday browser or another program's cookies.
- It reaches controls through the page or the accessibility interface, never by clicking screen positions or reading screenshots.
- It does not hide that it is automation, answer a CAPTCHA or a multi-factor prompt, imitate another application, or get past a licence check or a device's protection. A block is a clear stop.

## It runs locally and privately

The engine runs on your machine and serves only that machine. It sends no usage data, crash reports, or update checks unless you switch them on. Settings start safe: an empty settings file is the safe single-user setup, and project settings can only make things stricter.

## Use it responsibly

Anything2MCP works through access you already have. Wrapping a system you do not own may be restricted by its terms, by law, or by your organization's policy; get the owner's agreement before using it on real work. To report a vulnerability, see [SECURITY.md](../../SECURITY.md).
