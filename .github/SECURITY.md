# Security Policy

## Supported Versions

Loom is pre-1.0. Only the latest release receives security fixes.

## Reporting a Vulnerability

Report vulnerabilities privately through [GitHub private vulnerability reporting](https://github.com/raloonsoc/loom-private/security/advisories/new). Do not open a public issue, pull request, or discussion.

Include:

- The affected version and operating system.
- Steps to reproduce or a proof of concept.
- The impact you expect (credential exposure, code execution, data loss).

Remove real passwords, tokens, salts, and personal server URLs from anything you send.

## What to Expect

- An acknowledgement within 7 days.
- An assessment and, if confirmed, a fix plan shared through the private advisory.
- Credit in the published advisory, unless you prefer to remain anonymous.

## Scope

In scope:

- Leaks of Subsonic credentials, salts, or tokens through logs, crash output, caches, or the UI.
- Insecure storage of credentials outside the OS keyring or its documented fallback.
- TLS validation weaknesses in server communication.
- Path traversal or arbitrary file writes through cover art, lyrics, or cache handling.

Out of scope:

- Vulnerabilities in the Subsonic server itself (report them to the server project).
- Attacks that require an already compromised user account or machine.
