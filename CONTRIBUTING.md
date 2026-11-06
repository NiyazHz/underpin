# Contributing

Thanks for your interest. underpin is a small personal project; issues and focused pull requests are welcome.

- `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and `cargo test` must pass (CI checks them).
- The web UI is prebuilt in `web/dist/` and embedded into the binary. If you change `web/src/`, rebuild with `web/build.sh`
  (Node ≥ 22) and commit `web/dist/` as well.
- Experiments are preregistered: specifications are committed before results, and deviations are documented, not edited away.
- Do not commit raw data (`data/` is ignored) or anything personal.

## AI-assisted contributions

Contributions written with AI tools are welcome if you say so in the pull request (which tool, and for what). A human is
responsible for every commit and answers for it in review, whoever or whatever typed it. The bar is the same as for any other
change: every claim needs evidence someone else can check, such as a test, a command to run or the numbers it produced.
underpin itself was built this way; see "How this was built" in the README.
