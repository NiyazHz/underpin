<!-- Translated from the German original used in the run; original at commit a8c002e. This comment is not sent to the agent. This project was called quipu until 2026-11-06; commands here use the old name. -->
You are working in the Python project `checkout` (current directory). Do not change any code.

Task: get an overview of how the project behaves and record what you know about it with quipu
(MCP tools `mcp__quipu__*`), so that it can be checked later.

- Tests run with `uv run --no-project python -m unittest <module>`, e.g. `tests.test_prices`, or without a module for all of them.
  The program runs with `uv run --no-project python -m checkout <price> <discount>`. Do not use pipes or redirections.
- Every command you run is recorded automatically as an observation @n (`observations`).
- Record 8 to 15 claims about the behavior (`claim`) and back each with a matching observation (`attach`).
  With `attach`, give under `files` the source files that the result of the command depends on.
- At least one claim should be negative: a command that must fail (`exit` = "nonzero" or the concrete code).
- Where a claim follows from others, record it with `on` and back it with `derive`.
- At the end check with `status` that everything is green, and answer with a short list of your claims.
