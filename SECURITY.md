# Security Policy

## Privacy and Offline Guarantees

- OxideKit processes all core tools locally and offline by default.
- Zero telemetry, zero analytics, zero advertisements, and zero mandatory accounts.
- JWT tokens, verification keys, HMAC secrets, and generated passwords are not written to history by default.
- History recording can be disabled entirely in Settings (`disable_history`), which immediately purges stored recent tool and recent file metadata.
- JSON Schema validation disables HTTP and local-file `$ref` resolution to avoid unintended outbound requests or local file reads.
- XML parsing enforces nesting depth caps without external entity expansion.
- Untrusted inputs are guarded by configurable `SecurityLimits` (size, nesting depth, regex size/DFA caps, match caps, graph node caps, and bounded LRU page caches).
- Outbound network requests are never triggered automatically.

## Supported Versions

Only the latest `0.1.x` release line currently receives security fixes.

## Reporting a Vulnerability

Please report suspected vulnerabilities privately through GitHub Security Advisories on the repository (`tyagiquamar/oxidekit`) rather than opening a public issue. Include:

1. Affected version and OS.
2. Minimal reproduction input or command.
3. Expected versus actual behavior.
4. Security impact assessment.

We aim to acknowledge reports within 72 hours and coordinate a fix before public disclosure.
