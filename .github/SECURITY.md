# 🔐 Security policy

Vivuko is a full-stack Rust web framework in **pre-alpha (v0.0)**. This page says what is supported, how to report a
vulnerability, and how the repository protects its code and dependencies.

## 📦 Supported versions

| Version | Supported | Notes |
|---|---|---|
| `main` (v0.0) | 🛠️ Fixes land here | Not for production use |
| Published releases | None yet | Nothing is on crates.io |

## 🚨 Report a vulnerability

**Please don't open a public issue.** Report it privately on GitHub:

1. Open [Report a vulnerability](https://github.com/D4shot5/vivuko/security/advisories/new), or go to
   **Security → Report a vulnerability** in this repository.
2. Include the affected file or crate, the commit, the steps to reproduce it and the impact you expect.
3. You'll get an answer within **7 days**.

## 🎯 What to report

| ✅ Report privately | 💬 Open a normal issue |
|---|---|
| Memory safety or injection problems in `crates/` | Crashes with no security impact |
| Secrets or private data leaking through errors or diagnostics | Wrong or unclear diagnostic text |
| A way to bypass the guards, CI or dependency checks | A guard rule that flags correct code |
| A malicious or compromised dependency | A request to update a dependency |

## 🛡️ How the repository is protected

| Protection | How |
|---|---|
| 🦀 No `unsafe` in our crates | `unsafe_code = "forbid"` for the whole workspace |
| 🔍 Dependency checks | `cargo deny` checks advisories, licenses and sources; `cargo vet` requires an audit, an imported audit or a recorded exemption |
| 📉 Unsafe code in dependencies | Counted per crate, and CI fails when a count grows without a review |
| 📌 Pinned CI | GitHub Actions are pinned to commit hashes, and CI gets read-only access to the repository |
| 🧪 Undefined behavior | Miri runs on the diagnostics crate every night |

Run the same checks locally with `cargo xtask guard --full`. The server protections, such as CSRF checks and secure headers,
are planned and not shipped; see the [roadmap](../docs/plan/13-roadmap.md).
