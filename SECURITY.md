# Security policy

Ceibo Cap is a private project. Report a vulnerability to the repository owner privately
(GitHub: Security → Report a vulnerability, or by email); do not open a public issue.

Ceibo Cap records the screen, system audio and the microphone, so:

- It never uploads anything; recordings stay in `~/Movies/Grabaciones/` (macOS).
- It asks macOS for Screen Recording and Microphone permissions and nothing else.
- Release artifacts ship with a SHA-256 checksum (`SHA256SUMS`).

## Repository protections

Applied on GitHub: private repository, squash-only merges, branches deleted after merge, Dependabot
alerts and security updates, Actions restricted to GitHub-owned actions with a read-only default token
(and no PR approval by workflows), all actions pinned by commit SHA, workflows audited by zizmor,
history scanned by gitleaks, releases created as drafts for a human to publish.

**Not enforceable on the current plan** (GitHub Free + private repo): branch and tag rulesets,
required reviewers on environments, native secret scanning with push protection. The ready-to-use
rulesets are in `.github/rulesets/`; once the account is on GitHub Pro (or the repo becomes public):

```sh
gh api -X POST repos/fcireza/ceibo-cap/rulesets --input .github/rulesets/protect-main.json
gh api -X POST repos/fcireza/ceibo-cap/rulesets --input .github/rulesets/protect-release-tags.json
gh api -X PATCH repos/fcireza/ceibo-cap -f 'security_and_analysis[secret_scanning][status]=enabled' \
  -f 'security_and_analysis[secret_scanning_push_protection][status]=enabled'
```
