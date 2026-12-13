# Security policy

## Supported versions
Only the latest Moonshine release receives fixes.

## Reporting a vulnerability
Please report privately: email **isaacgreenbusiness@gmail.com**, or use GitHub's **Security tab → Report a vulnerability** on this repository. Do not open a public issue for security problems.

Include what you found, how to reproduce it, the version, and the impact. We aim to acknowledge reports within a week.

## Scope
Things we treat as security issues: remote code execution, unsafe file or path handling in the launcher and updater, update or download integrity (hash checks), credential leaks.

## Safe downloads
Only get Moonshine from this repository's Releases. Every release lists SHA-256 sums in `SHA256SUMS.txt`; verify them with `Get-FileHash -Algorithm SHA256`. We never ask you to disable antivirus, and we never distribute game files. Be wary of other sites offering "Moonshine" downloads or cracks: they are not ours.
