# What it costs to run

**These are estimates,** worked out from list prices in 2026 and not from
running a real site. Prices have been rising, so check them before you decide.

| Players at your busiest | What to run                                                  | About, a month                                |
| ----------------------- | ------------------------------------------------------------ | --------------------------------------------- |
| Up to 50                | One machine with everything on it                            | €20 to €45 without voice, €100 with it        |
| 1,000                   | Two servers for the app, two for the database, two for voice | €600 to €650                                  |
| 20,000                  | About 20 servers, load balancing and monitoring              | €5,000 to €6,000, and people to look after it |

These are for rented dedicated machines that don't charge for traffic. A cloud that does charge can cost several times as much, and nearly
all of the difference is voice.

## What makes the difference

- **Voice is most of the traffic:** about 0.045 GB for each hour someone is in it, against about half a megabyte for the game. Running
  [your own voice server](voice.md) costs far less than paying for a hosted one.
- **Without voice, a small machine goes a long way.** Rooms nobody is using take no memory.
- **A place to keep [backups](backups.md),** somewhere other than the same machine.
- **Email.** Providers often let you send a small number free. Passkeys need no email at all.
- **Your time.** Reports have to be looked at every day, urgent ones [within a day](child-safety.md). That's the cost that grows with
  people, and the one most easily forgotten.
- **Your domain name, and any registration the law asks for,** such as a data protection fee.

## Growing

Start with one machine. The server keeps no game in memory that isn't also in the database, so moving to a bigger one means
restarting it. After that, [run a second server](../../deploy/README.md#more-than-one-server) beside it, with the same database and Valkey.

**What we've measured,** with computer players on a laptop on 31 December 2026
([all of it](../design/testing.md#two-kinds-of-check)): 600 people in 50 games kept 4% of one core busy in the server
itself, and it needed about 40 MB and 1.4 MB more for each game. Answers reached everyone's screens in well under a
tenth of a second. That leaves out the database, voice and video, which need more than the server does. Nobody has yet run a
real evening on a rented machine, or an instance on more than one in earnest.

| Players at once              | A machine for everything but voice |
| ---------------------------- | ---------------------------------- |
| A few tables, up to about 50 | 1 or 2 cores and 2 GB of memory    |
| Hundreds                     | 4 cores and 8 GB                   |

These have room to spare, and are judgement as much as measurement. With voice on the same machine, add 2 cores and 2 GB. Most of
the memory goes to the database, not the games.

**When to get a bigger one:** if games feel slow to answer, or the machine's memory or processor is nearly full. Building the
server from source takes more than running it does, so use the ready-made image on a small machine.
