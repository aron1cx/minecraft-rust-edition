# Security Policy

## Supported Versions

This project currently supports the following versions:

| Version | Supported          |
| ------- | ------------------ |
| 0.1.x  | :white_check_mark: |
| < 0.1  | :x:                |

## Reporting a Vulnerability

We take security seriously and appreciate responsible disclosure of vulnerabilities.

### How to Report

Please report any security vulnerabilities via GitHub Security Advisories:

1. Navigate to the MRE repository on GitHub
2. Click "Security" tab
3. Select "Report vulnerability"
4. Provide detailed information about the vulnerability

### What We Need

When reporting a vulnerability, please include:

- A clear description of the vulnerability
- Steps to reproduce (if applicable)
- Potential impact/impact scope
- Any mitigations you've identified

### Response Timeline

We aim to respond to all security reports within 48 hours and provide a timeline for remediation.

## Security Best Practices

### Development

- Run `cargo clippy --workspace --all-targets` before committing
- Enable `unsafe` block documentation with safety arguments
- Review third-party dependencies regularly via `cargo audit`

### Production

- Keep Rust toolchain updated (1.85+)
- Monitor dependency updates and security advisories
- Regular code reviews for all changes

## Security Contacts

For urgent security issues, contact the project maintainers through GitHub Issues.

---

*Last updated: December 15, 2026*
