# 0171. Encrypted backups

- Status: Accepted
- Date: 2026-12-31

## Context

The database holds every game's secrets and everyone's personal data. [instances.md section 6](../design/instances.md#backups) asks for backups that are encrypted and expire after 35 days, so that a deletion is complete by then. It didn't say what makes them. An operator of a small instance has a machine with Compose on it, and may never have restored a database.

## Decision

- **A small container makes them,** beside the database in the Compose file, turned on by a profile. It's Postgres's own image with [age](https://age-encryption.org) added, and one shell script. The server does nothing for backups, and never holds a key to them.
- **They're encrypted to a public key.** The private key isn't on the machine, so whoever takes it can't read the backups. The container won't start without a public key.
- **Nothing readable is written.** The dump is encrypted as it's made, and gets its name only once it's whole.
- **One a day,** and each is deleted when it's 35 days old, or however many days the operator chooses. That goes on even if new ones fail, because a deleted account has to go from backups on time. A file named `hold` in the folder stops it, for a case that needs an old one.
- **Restoring takes an empty database, and is all or nothing.** The file is read to its end with the key before anything is changed.
- **Restoring signs everyone out.** Otherwise a device that was signed out after the backup was made would be signed in again.

## Consequences

- An operator who loses the private key has no backups. The guide says to keep two copies of it, away from the server.
- Copying them to another place, and deleting them there on time, is the operator's to arrange. A backup on the same disk doesn't survive the disk.
- What happened since the backup is lost: games, decisions by moderators, accounts made. An account that has been deleted since comes back with its date, and goes again within the hour, if it had asked before the backup was made. The guide says what to check.
- The login that makes backups has to get past row-level security. Compose's owner does. A hosted Postgres's owner may not, and the backup then fails rather than leaving rows out.
- Up to a day is lost. An instance that can't afford that archives Postgres's own log, which the guide mentions and the project doesn't ship.

## Alternatives considered

- **A command in the server.** It would need Postgres's programs in the server's image, or its own way of writing out a database.
- **pgBackRest or WAL-G.** They lose seconds instead of a day, and suit a large instance. They're a lot to learn for a club's.
- **A password instead of a key pair.** It would have to be on the machine for each backup, where whoever takes the machine finds it.
- **GnuPG.** It does the same with far more to get wrong.
