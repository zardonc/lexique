# Native OAuth command acceptance

Date: 2026-12-02. Platform: Windows x64.

The native synchronization command accepts the renderer's `oauth_start` and
`oauth_cancel` action names. Both Rust variants have explicit Serde names;
unknown fields remain rejected. This fixes Settings connection and cancellation
before either request enters the OAuth worker.

The real packaged IPC call rejected `oauth_start` on runtime `a01a545` because
Serde derived `o_auth_start`. No OAuth request or cloud write occurred.
`ipc_accepts_renderer_oauth_actions` reproduced the same failure before the fix.
After the fix, all eight `sync_runtime::tests::` tests passed in 0.50 seconds,
including rejection of a token field in the OAuth action. Compilation was
separate; execution retained the runner's hard 60-second timeout.

Commands:

```text
cargo fmt --all -- --check
cargo test --locked --release -p lexique-desktop --lib --no-run
node scripts/test-rust.mjs --desktop-lib sync_runtime::tests:: --test-threads=1
```

Logs and the native receipt are retained under
`target/issue-238-current/real-drive-1796251139199/`. A/B are fresh synthetic
devices; the earlier package, learning data and acceptance evidence are retained.
The external OAuth JSON remains outside Git and application builds.

Real OAuth authorization and account confirmation passed on rebuilt runtime
`06465d7`. Provider results continue in [real-drive.md](real-drive.md); this
command regression does not establish synchronization or release readiness.
