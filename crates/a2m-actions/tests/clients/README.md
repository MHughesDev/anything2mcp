# Client configuration fixtures

Synthetic copies of the configuration file each client profile this build
carries names (`crates/a2m-actions/clients/`), each with an unrelated server
entry and other keys already in it, as a client keeps them. The unit tests
of `client.connect` (`src/handlers/client.rs`) set the `anything2mcp` entry
in a copy of each and prove that everything else is kept. No value in them
is recorded from a real machine.
