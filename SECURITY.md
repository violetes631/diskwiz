# Security Policy

DiskWiz deletes files and can request elevated privileges, so safety bugs are taken seriously.

## Reporting a vulnerability

Report issues privately on GitHub via **Security > Report a vulnerability**:
<https://github.com/violetes631/diskwiz/security/advisories/new>

Please do not open public issues for bugs that can cause data loss or privilege escalation.
Include your OS/version, `diskwiz --version` output, and reproduction steps.

## Scope

- Any cleaner deleting files outside its documented targets.
- The elevated helper (`--root`) doing anything beyond running known administrator cleanup items.
- Bypasses of path-safety checks (`is_dangerous_target`, `caches.txt` parsing).

Only the latest release is supported.
