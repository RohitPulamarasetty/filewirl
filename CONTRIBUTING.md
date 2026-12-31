# Contributing

Thanks for helping. Bug reports, small fixes, documentation and testing on real computers are all useful.

For anything larger, such as a new tool, a new format or a new dependency, please open an issue first so we can agree on the approach.

## Making a change

1. Fork the repository and create a branch.
2. Set up your build with the [development guide](docs/development.md).
3. Make the change with a test that fails without it.
4. Run the checks:

   ```sh
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace --locked
   ```

5. Add a line to the Unreleased section of [CHANGELOG.md](CHANGELOG.md) if users will notice.
6. Open a pull request that does one thing.

## Website and documentation

You don't need Rust for these. The guides are in [`docs`](docs) and the site is in [`website`](website); its [README](website/README.md) says which file fills which page and how to check it. Describe the published release, not work that is still on a branch, and give a source for anything you say about another product.

## Review

The maintainer reviews every pull request and is the only one who merges. The checks have to pass first; on your first pull request they start once the maintainer approves the run. If changes are asked for, push them to the same branch. A good pull request can still be turned down when it doesn't fit the project, which is why larger work starts with an issue.

## Rules the code follows

- **Never touch the original.** Results are new files, and nothing that exists is overwritten.
- **Check before saving.** Read the result back before it gets its final name. Clean up after a failure or a cancel.
- **Stay offline.** The engine has no network code, and a dependency that adds some will fail CI.
- **Offer only what works.** If a codec is missing on this computer, say so instead of failing halfway.
- **Refuse clearly.** An option that can't be applied is an error that says why, not something to ignore.
- **Keep the interface usable** with a keyboard, a screen reader and a small window.

If you add a dependency, include its licence; see [licensing](docs/licensing.md). GPL, AGPL and SSPL code can't be accepted.

## Licence and conduct

Contributions are licensed under [Apache-2.0](LICENSE). The [logo](assets/BRANDING.md) has its own terms. Please follow the [code of conduct](CODE_OF_CONDUCT.md), and report security problems [privately](SECURITY.md).
