# Security policy

## Reporting a vulnerability

**Please do not open a public issue.** Report privately through GitHub:
**Security → Report a vulnerability** on the repository page (private vulnerability reporting).
We aim to acknowledge reports within 3 days and to agree on a disclosure timeline with you.

## What counts as a security issue here

On top of the usual (authentication, authorization, injection, data exposure), Hushfire treats
the following as security vulnerabilities, because they break games for real people:

- **Hidden-information leaks.** Any way for a player's client to learn something the rules say
  they shouldn't know, such as roles, night actions, private messages, a facilitator's notes or
  another player's view. This includes data sent to the client and merely hidden in the UI.
- **Game-state tampering.** Any way for a client to act outside the rules or out of turn, or to
  change state that the server should own.
- **Sandbox escapes** from custom role scripts or content packs.
- **Cross-instance or cross-tenant data access** on whitelabelled deployments.
- **Leaks of private data** from voice and video rooms, breakout rooms, lobbies or join requests.

Content and IP takedown requests can use the same private channel. Mark them "Content / IP".

## Supported versions

Security fixes are released for the latest minor version
([instances.md section 7](docs/design/instances.md#7-updates-and-versions)).
