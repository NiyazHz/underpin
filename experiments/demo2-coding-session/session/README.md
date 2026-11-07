# The recorded demo 2 session

The session of 2026-10-24 (Claude Code 2.1.310, isolated configuration), as `evaluate.py` and `../../demo2b-scripted/run.sh` use it:

- `project/`: the German example project (package `kasse`) as the agent left it, without bytecode, and its ledger. The ledger was
  recorded as `.quipu/` and converted to the v0.2.0 format; it is `.underpin/` here, without its lock file.
- `session.jsonl`: the transcript (stream-json). Local paths are replaced by placeholders (`<project>`, `<claude-config>`,
  `<project-key>`, `<socket>`, `<repo>`, `<home>`), and so are the API request IDs and the signature of the agent's thinking
  (`<request-id>`, `<signature>`). Everything else is as recorded.

Not included: `settings.json` and `mcp.json` (written by `../run.sh`, they only held absolute paths to the binary) and the empty
`stderr.txt`.
