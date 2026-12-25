# Publishing `receiptedit` to crates.io

Nothing has been published. The crate name `receiptedit` was free on crates.io on 2026-12-25 (`GET https://crates.io/api/v1/crates/receiptedit` answered 404). `receiptedit-api` was free too, as a fallback.

docs.rs builds the documentation by itself a few minutes after the first publish, at https://docs.rs/receiptedit. The crates.io page links to the homepage (https://receiptedit.com/receipt-maker), the docs and the repository from `Cargo.toml`.

## One-time setup

1. Create the public GitHub repository `receiptedit/receiptedit-rust` under the `receiptedit` GitHub account or organization, and push the contents of this folder to it (the `repository` field in `Cargo.toml` already points there). The `.gitignore` here already leaves out `target/` and `Cargo.lock`.
2. Sign in to https://crates.io with **GitHub, using the `receiptedit` account** (crates.io only supports GitHub login). Never use a personal GitHub account; the owner of the first publish becomes the crate owner.
3. On https://crates.io/settings/profile, set and verify the email `hello@receiptedit.com` (crates.io will not publish without a verified email).
4. On https://crates.io/settings/tokens, create an API token with the scope `publish-new` and `publish-update`, limited to the crate `receiptedit`. Copy it once.
5. Install Rust if needed: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal`, then `rustup component add clippy rustfmt`.

## Publish

```sh
cd developer-sdks/rust
cargo test
cargo clippy --all-targets -- -D warnings
RECEIPTEDIT_LIVE=1 cargo test --test live -- --test-threads=1
cargo package --list          # check the file list (no keys, no target/)
cargo publish --dry-run
cargo login                   # paste the token; it is saved in ~/.cargo/credentials.toml
cargo publish
```

A version can never be overwritten or deleted, only yanked, so check the dry run first.

## After publishing

1. Check https://crates.io/crates/receiptedit (homepage, documentation and repository links on the right) and https://docs.rs/receiptedit (built without errors).
2. Optional: add a second owner, for example a GitHub team in the `receiptedit` organization: `cargo owner --add github:receiptedit:maintainers`.
3. Optional, better long term: set up Trusted Publishing on crates.io (crate settings > Trusted Publishing > GitHub repository `receiptedit/receiptedit-rust`, workflow `publish.yml`) and delete the API token.
4. For a new version: bump `version` in `Cargo.toml`, add a `CHANGELOG.md` entry, then repeat the publish steps.
