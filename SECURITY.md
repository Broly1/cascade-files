# Security Policy

## Supported Versions

Only the latest release of **Cascade** is actively supported with security updates.

| Version | Supported |
| ------- | --------- |
| 0.3.x   | :white_check_mark: |
| < 0.3.0 | :x: |

## Reporting a Vulnerability

Because Cascade operates directly on the local filesystem and launches external commands (such as `ffmpeg` and `pdftoppm` for previews, and `gio` / `trash` for Trash), please report any security concerns responsibly:

1. **Do not** open a public GitHub issue for security vulnerabilities.
2. Use GitHub's **Private Vulnerability Reporting** under the **Security** tab of this repository (`Security` → `Advisories` → `Report a vulnerability`), or contact the maintainer directly.
3. Include steps to reproduce, affected version, and potential impact.

We will acknowledge reports as quickly as possible and coordinate a fix before public disclosure.
