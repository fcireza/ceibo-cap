# Security policy

Rec is a private project. Report a vulnerability to the repository owner privately
(GitHub: Security → Report a vulnerability, or by email); do not open a public issue.

Rec records the screen, system audio and the microphone, so:

- It never uploads anything; recordings stay in `~/Movies/Grabaciones/` (macOS).
- It asks macOS for Screen Recording and Microphone permissions and nothing else.
- Release artifacts ship with a SHA-256 checksum (`SHA256SUMS`).
