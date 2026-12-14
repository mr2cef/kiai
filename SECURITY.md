# Security Policy

Please **do not** open public issues for security problems. Report them privately via GitHub Security Advisories ("Report a vulnerability") on this repository.

Areas of interest:
- Downloading KataGo binaries and models (integrity: we verify SHA-256 checksums)
- SGF parsing of untrusted files
- Storage of optional LLM API keys (OS keychain only, never plain text)

Only the latest release is supported.
