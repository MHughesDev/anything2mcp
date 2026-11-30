# anything2mcp

Anything2MCP latches onto existing software and systems and exposes them to AI agents as deterministic, verified MCP tools. It is being built in the open at <https://github.com/MHughesDev/anything2mcp>, and is not ready for use yet.

`pip install anything2mcp` gives two things:

- The `anything2mcp` program, with `a2m` as a short name for it. The wheel carries the prebuilt binary for your platform; no Rust toolchain is needed.
- `import anything2mcp`: a thin client of the local engine, using only the standard library.

The client is a preview in the first release (decision 0495 of the project). Its documented surface is five calls:

```python
import anything2mcp

with anything2mcp.connect(project=".") as client:
    found = client.tool_search(query="order")                      # find a published tool
    run = client.tool_call(tool="example_order_get", input={"order_id": "A-100"})
    run = client.run_get(run_id="<run id from the answer>")            # get a run
    client.run_resume(run_id="<run id>")                               # resume a stopped run
    client.run_cancel(run_id="<run id>")                               # cancel one
```

Each answer is the engine's `Response`: `ok`, `exit_class`, `result`, and `next`. These five are the client's only typed methods. Any other action the engine serves is reached with `client.call(action, input)`, such as `client.call("engine.status", {})`; that is not part of what the preview promises, and may change.

When no engine runs, `connect` has the program this wheel installed start one, by running `anything2mcp engine start` as any command would, and then connects to it; `connect(start=False)` starts nothing and raises `engine_unreachable`. It reaches the engine on macOS and Linux by its socket, and on Windows by its named pipe. On Windows it checks that the process serving the pipe runs as you before it sends anything, and a read has no timeout there.

Most people do not need the client: an agent uses the program through MCP (`anything2mcp stdio`), started by the agent plugin or by `uvx anything2mcp stdio`.

Licensed under the MIT licence.
