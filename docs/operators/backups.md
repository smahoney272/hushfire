# Backups

The database is the only thing you need to back up besides your instance file and your secrets. Valkey holds nothing that
can't be made again. Backups hold everyone's personal data and what's hidden in every game, so they're encrypted, and they expire.

## Before you start

You need a key pair from [age](https://age-encryption.org), a small encryption program. **Make it on your own computer, not on the
server:**

```sh
age-keygen -o hushfire-backup-key.txt
```

It prints a public key, which starts with `age1`. The file holds the private key.

- **The public key goes on the server.** It can only make backups, so it isn't a secret.
- **The private key stays off the server.** Keep two copies in different places, such as a password manager and a drive in a
  drawer. **Without it nobody can open your backups, and nobody can make you another.**

## Turn them on

With the Compose file, put the public key in the environment and add the `backups` profile. `BACKUP_DIR` is the folder they go in:

```sh
export BACKUP_RECIPIENT=age1…
export BACKUP_DIR=/srv/hushfire-backups
docker compose -f deploy/compose.yaml --profile backups up --build --detach
```

It makes one at once, then one a day. Each is a file such as `hushfire-2027-01-31T03-00-00Z.dump.age`. If one fails it says why
in its log and tries again in an hour, and the container shows as unhealthy after a day without one.

To make one now, such as before you update:

```sh
docker compose -f deploy/compose.yaml --profile backups run --rm backup now
```

### Without Compose

[`deploy/backup/hushfire-backup`](../../deploy/backup/hushfire-backup) is a shell script. It needs `age` and `pg_dump`, which has to be
as new as your database, and finds the database by `PGHOST`, `PGUSER`, `PGPASSWORD` and `PGDATABASE`. Run it with `now` each day.

It has to sign in as a login that row-level security doesn't hold back: a superuser, or one with `BYPASSRLS` that can read every table.
The server's own login can't, and a hosted Postgres's main login often can't either. The backup then fails with `query would
be affected by row-level security policy`, and leaves nothing out quietly.

## Keep a copy somewhere else

A backup on the server's disk goes when the disk does. Copy the folder to another place each day, with whatever you use for that,
such as `rclone` or your host's storage. The files are encrypted already, so the other place can't read them.

**Delete them there on time too.** Most storage can do it by a rule.

## How long they're kept

They're deleted after 35 days. Set `BACKUP_KEEP_DAYS` to change it, and say the same in your
[privacy information](templates/privacy.md): someone who deletes their account is told how long backups keep it.

**To stop them expiring,** such as when [the police may need one](child-safety.md), make an empty file named `hold` in the folder.
Delete it when you're done, and everything that's over its time goes with the next backup. Do the same wherever you keep copies.

## Restore one

**Try this before you need it,** on another machine, and again now and then. A backup you've never restored may not be one.

1. **Stop the server,** and get the backup and your private key onto the machine.
2. **Start an empty database.** With Compose on a new machine, starting it is enough. On the old one, this deletes what's there,
   so be sure that you want to:

   ```sh
   docker compose -f deploy/compose.yaml --profile backups down
   docker volume rm hushfire_db-data
   ```

   Then start the database alone, which also makes the server's login:

   ```sh
   docker compose -f deploy/compose.yaml up --detach --wait db
   ```

3. **Restore it:**

   ```sh
   docker compose -f deploy/compose.yaml --profile backups run --rm \
     --volume "$PWD/hushfire-backup-key.txt:/key.txt:ro" --env BACKUP_KEY_FILE=/key.txt \
     backup restore /backups/hushfire-2027-01-31T03-00-00Z.dump.age
   ```

   It reads the whole file before it changes anything, and only fills a database that's empty. If any of it goes wrong, nothing is kept.

4. **Start the server** as usual. If it's newer than the backup, it brings the tables up to date. A server older than the backup won't
   work with it.
5. **Take the private key off the machine.**

Everyone has to sign in again, on every device. That's on purpose: someone may have signed out a lost phone since the backup was made.

### What to check afterwards

You've gone back to when the backup was made, so tell people what they've lost. Games carry on from there.

- **Decisions by moderators since then are gone.** Someone banned yesterday can be back. Ask your team what they did, and do it again.
- **Accounts deleted since then come back.** One whose owner asked for it goes by itself within the hour, if they asked before the backup was
  made, which with the latest backup is all but a few: a deletion takes a week. Ask your team about any they deleted.
- **Reports since then are gone,** and any still being looked at. If one was about a child, start from
  [what you've written down](child-safety.md).

## Losing less than a day

These lose up to a day. If that's too much, look at [archiving Postgres's log](https://www.postgresql.org/docs/17/continuous-archiving.html),
which loses seconds and takes more looking after. Encrypt and expire that too.
