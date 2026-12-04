# Build Log -- RegexCraft

## v0.2.0 (2026-12-04)

- **Pipeline:** `scripts/release.ps1 -Publish` on Goliath (Windows 11, x64)
- **Commit / Tag:** `a5e9e35` / `v0.2.0`
- **Release URL:** https://github.com/sandraschi/regexcraft/releases/tag/v0.2.0
- **Gates:**
  - `cargo fmt --all --check`: clean
  - `cargo clippy --workspace --all-targets --all-features -- -D warnings`: clean (0 warnings)
  - `cargo test --workspace`: `21` passed, `0` failed (`9` core unit + `9` core integration + `3` MCP)
  - Release smoke: `regexcraft-app --smoke`, `regexcraft-mcp status`, `regexcraft-mcp --mcp` (`initialize`) all green
- **Artifacts staged & uploaded:**
  - `regexcraft-app.exe` (18.6 MB) -- `b7cfb26eefa74b2367d30767658ec03ab4574195cd5f734380332e7e208143c1`
  - `regexcraft-mcp.exe` (4.8 MB) -- `9af46917570724127318d05eb6b5f4a8a49df593fdb74ec8fe796c700f807fb3`
  - `regexcraft-0.2.0-setup.exe` (6.9 MB, per-user NSIS installer via `installer/craft-installer.nsi`) -- `930ca0e8a56de76aa07fc39ce063b85e306190b95bfa9066e70bacff4314b2e6`
  - `regexcraft-0.2.0-windows-x64-portable.zip` -- `e0e595465dba15ffd3fe6944c7e1a5d804362a3294340bee8d7ce928ca837cb2`
  - `regexcraft-v0.2.0.mcpb` (2.1 MB, validated & packed via `@anthropic-ai/mcpb`) -- `5dc6cfd3513dc62406a4f9a2bb64b4f120e02eaa13a339876ed656fd0778fae0`
  - `SHA256SUMS.txt`
- **Failures / regressions encountered:** None (first-pass green build).
