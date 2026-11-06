# Security

## Model

underpin is a local tool for one user on one machine. It assumes that the agent and the project are not adversarial: it keeps
honest agents from running things by accident and makes changes traceable, but it is not a sandbox. In short:

- **No command runs without consent.** `audit` only runs a command that is on the allowlist `.underpin/allow` or that you confirm
  interactively. The git pre-commit hook and `watch` use `--allowed-only` and never ask.
- **The allowlist is an ordinary project file.** Anyone who can write to the project can extend it: an agent with file or Bash
  access, or the author of a repository you cloned. Treat `.underpin/allow` like a Makefile and review it, especially in cloned repos.
- **`--yes` is per channel, not per author.** It confirms all evidence recorded via the CLI, including `underpin run` calls that an
  agent made through Bash. Evidence recorded via MCP or the hook is only re-run from the allowlist.
- **The MCP server executes nothing.** None of its tools runs a command; command evidence from an agent comes from observations
  that the hook recorded after the harness itself ran the command.
- **Observations can be forged.** `underpin hook` trusts its input. Piping made-up JSON into it creates an observation with any exit
  code and output hash. Such a call is itself a Bash command and therefore appears in the log as an observation of its own.
- **`underpin serve` is read-only and local.** It binds to 127.0.0.1 only, accepts only GET/HEAD, rejects foreign Host headers
  (DNS rebinding), sends a strict Content Security Policy without inline scripts, renders user text only as text, writes nothing,
  runs nothing and fetches nothing. It has no access token: other users on the same machine can read the port.
- **Sources** are fetched over http/https only, with a 30 s timeout and a 5 MB size limit. Redirects are followed by underpin itself,
  at most 5, and every hop is checked like the first URL. `cite` via MCP refuses loopback, link-local and unspecified addresses
  (`localhost`, `127.0.0.0/8`, `169.254.0.0/16`, `0.0.0.0`, `[::1]`, `fe80::/10`, also IPv4-mapped): as literal hosts, as
  addresses a name resolves to (the connection uses the checked addresses), and on every redirect hop. Other private networks
  (`10/8`, `192.168/16`, …) are not refused, and a local HTTP proxy makes MCP fetches fail. The CLI does not restrict addresses.
  `audit` re-fetches every recorded source; sources recorded via MCP with the same guard.
- **Output cache (opt-in).** With `init --claude --keep-outputs` the hook keeps command outputs (which can contain secrets) in
  `.underpin/cache/outputs/` with mode 600 (directories 700) and a `.gitignore`, at most 64 KiB each and the last 200. Only output
  matching reads them; `serve`, MCP replies and `graph` never return them. `underpin cache clear` deletes them.
- **Integrity, not authenticity.** `fsck` detects damaged objects and a broken hash chain, but whoever can write the files can
  recompute the chain. There are no signatures.
- **Global Claude Code configuration is never touched.** `init --claude` only writes `<project>/.mcp.json` and
  `<project>/.claude/settings.json` and refuses if those would be the global configuration.

## Reporting a vulnerability

Please do not open a public issue. Use GitHub's private vulnerability reporting for this repository
("Security" tab → "Report a vulnerability"). You can expect an answer within a week.
