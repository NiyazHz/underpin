# Contributing

Thanks for your interest. underpin is a small personal project; issues and focused pull requests are welcome.

- `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and `cargo test` must pass (CI checks them).
- The web UI is prebuilt in `web/dist/` and embedded into the binary. If you change `web/src/`, rebuild with `web/build.sh`
  (Node ≥ 22) and commit `web/dist/` as well.
- Experiments are preregistered: specifications are committed before results, and deviations are documented, not edited away.
- Do not commit raw data (`data/` is ignored) or anything personal.
