# Security Policy

## Supported Versions

ReManim is currently in the **1.0.x** release line. Security fixes are provided
for the latest published 1.0.x release.

| Release line | Support status |
| --- | --- |
| 1.0.x (latest patch release) | Supported |
| Earlier 1.x releases | Upgrade to the latest 1.0.x release |
| 0.x and unreleased development builds | Not covered by security-fix guarantees |

This policy is updated when the project's supported release lines change.

## Reporting a Vulnerability

Please report suspected security vulnerabilities privately. **Do not open a
public GitHub issue or publish exploit details before the maintainer has had
an opportunity to investigate.**

1. Open the repository's **Security** tab.
2. Select **Advisories**, then use **Report a vulnerability** to create a
   private vulnerability report.
3. Include the affected ReManim version, affected component or package, impact,
   reproduction information, and any relevant logs. Avoid including secrets
   or personal data.

If the private reporting control is unavailable, contact the maintainer through
the contact method listed on the maintainer's GitHub profile. Do not post
sensitive details in a public issue.

### Response expectations

- The maintainer aims to acknowledge a report within **3 business days**.
- The initial triage target is **7 business days** after acknowledgement.
- The reporter will receive status updates as the investigation progresses.
- Fix timing depends on severity, reproducibility, and the availability of a
  safe remediation.

These are response targets, not guaranteed deadlines. Please allow reasonable
time for investigation and coordinated disclosure.

### Scope

Reports may cover vulnerabilities in ReManim's source code, published
packages, build and release workflows, or project-controlled infrastructure.
Issues in third-party dependencies should also be reported to the relevant
upstream maintainers when appropriate.

The project does not currently operate a bug bounty program.
