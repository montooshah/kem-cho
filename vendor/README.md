# Vendored code

`tinyasr/` is [TinyASR](https://github.com/dkaraush/tinyasr) by Telegram, Apache 2.0, at commit
`c2e03f26442ab2e4b9e14c3919a85eede2f86d84`. Only `src`, `include`, `Cargo.toml` and `LICENSE` are
copied, unchanged; `rustfmt.toml` is ours and keeps `cargo fmt` from rewriting them.

It is copied rather than fetched because the repository is about 2 GB of model history, and the
crates.io release (0.1.0) is still under the GPL. Once an Apache-licensed release is on crates.io,
depend on that and delete this folder.

To update: copy the same paths from a newer commit, check `LICENSE` is still Apache 2.0, then update
the commit above and `TINYASR` in `crates/kemcho-core/src/models.rs` with the new sizes and hashes.
