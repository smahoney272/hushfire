# Testing

## The bar every change meets

1. **Tests come first,** and cover the change. A bug fix starts with a test that fails.
2. **Every new event or view has a test showing who can and can't see it.** A leak is a security
   bug.
3. **Engine promises are checked on generated games** with `proptest`: the list is in
   [engine.md](engine.md#testing).
4. **Every check in `AGENTS.md` passes,** in CI as well as locally.
5. **Tests are never weakened to get a change through.**

## Scenario files

A scenario is a short, readable file kept beside the pack it tests. It gives the seats and roles,
the actions in order, and what each person should see.

```yaml
name: accusing the holder announces it and ends the game
game: toy
seats:
  Ana:
  Theo: holds the token
  Kofi:
steps:
  - do: Ana accuses Kofi
    expect:
      everyone:
        sees: [Ana accused Kofi, the search is on]
        not-sees: [the token was found]
  - Kofi accuses Theo
expect:
  everyone: [the token was found on Theo, the game is over]
  Ana: { not-sees: [whether Ana holds the token] }
```

The format is settled and described for pack authors in
[testing a pack](../pack-authors/scenarios.md). The runner is `crates/hushfire-scenario`. Each game
writes its scenarios in its own phrases, through a vocabulary that turns each phrase into core
syntax every game shares. Setup is matched by trying seeds in order, so the same file always deals
the same way.

- **Expectations say what someone must not see,** as well as what they must.
- **The runner checks every scenario in three ways:** played live, rebuilt from the log, and with
  its inputs re-run. All three must agree.
- **Every role, interaction rule and conformance pattern has at least one scenario.**
- Pack authors can write and run them without knowing Rust.

## Simulated players

Random and scripted players are built, in `crates/hushfire-sim`. They fill empty seats in
development builds, and play the pull-request load check, the chaos run and the soak. The full load
runs below and heuristic players are still to come.

A simulated player is a program that plays a seat through the same connection a real player's
screen uses. It sees only its own projection, so it can't cheat, and every game it plays is also a
test of what the server sends.

- **They live in a crate of their own,** `hushfire-sim`, which talks to the server over the network
  like the web app does. It's Apache-2.0 like the scenario runner, since it uses only the engine's
  types and never links the server. It reuses the engine's screen types and its list of valid
  answers for a prompt (`screen::check::answers`).
- **Two ways to play:**
  - **random:** any valid answer to whatever is asked, from a seeded random source, so a failing
    game can be replayed exactly;
  - **scripted:** follows a scenario file's steps, so a scenario can run against the real server
    as well as the engine.
- **Human-like timing:** each answer waits a few seconds, and some players are slower than others. Load then looks like real evenings,
  not a burst.
- **Trouble on purpose:** they drop and rejoin, reload mid-phase, open a second tab, lose the
  connection for a while, and arrive on an older app version, so the paths in
  [engine.md section 7](engine.md#7-disconnects-pauses-and-handover) get exercised constantly.
- **Coming back like the web app:** when the server drops their connection, they try again after
  the same waits the web app uses (half a second, then one, two, five and ten seconds, spread a
  quarter either way), and give up after three minutes.
- **Every message they receive is checked:** it must be a valid view for that seat (the engine's
  `screen::check`), and must never contain anything outside the seat's projection.
- **What a scripted run can't do yet:** scenarios whose setup needs a seed, since the server deals
  with its own, and steps where a timer runs out or the Narrator goes back. Those still run
  against the engine. A scripted run checks more than a random one: after every step, each screen
  must have been sent exactly what the engine's feeds would send it.
- **Filling seats while developing.** In a development build, whoever opens a room can fill the
  empty seats with simulated players, so one person can test an online game alone. It's never
  available on a normal instance: only a server built with the `simulated-players` feature, as
  `pnpm dev` builds it, offers it. They play at random, a little quicker than people, through
  the room's WebSocket like any browser, and belong to the room that seated them: their
  connections don't keep it open, and they stop when it does.
- **Later, not now:** heuristic players that play sensibly (werewolves don't attack each other,
  a seer votes for the wolf it found), which would let pack authors estimate a setup's balance
  over thousands of games; and practice games against computer players, as a feature for
  players. Both are in the later pipeline.

## Load tests

The load tests check the cost targets in
[instances.md section 8](instances.md#8-cost-targets): game traffic per player-hour, memory per
running game, players per core, and idle rooms using no memory. They also check how it feels: the
time from an answer to everyone's screen updating.

### Two kinds of check

Shared CI machines vary in speed from run to run, so checks that depend on speed can't gate a pull
request without failing at random.

- **On every pull request:** a short run, about 100 simulated players for a few minutes, measuring
  what doesn't depend on the machine: game traffic, memory per running game, and database writes
  and Valkey calls per action. A change that makes any of them more than 10% worse fails, unless
  the pull request updates the baseline and says why. It's `tests/load.rs` in `hushfire-server`,
  with its baseline beside it in `load-baseline.json`:
  - **Game traffic** is compared as the bytes each player is sent for each answer the server
    accepts. Unlike bytes per player-hour, that doesn't depend on how quickly people answer, so
    the players can answer quicker than people and the run takes about ten minutes, most of it
    the games' own timers. Bytes per player-hour at the run's pace are reported, not compared.
  - **Memory per running game** is the server process's size while every game is being played,
    less its size before, divided by the number of games. It's what the operating system counts
    (RSS on Linux, the working set on Windows), so it's coarse: freed memory isn't always given
    back. It's for spotting trends, not an exact count of the heap. The server runs in a process
    of its own so the simulated players' memory isn't counted, and the baseline keeps one figure
    for each kind of count.
  - **Database writes** are rows written to the room tables, as Postgres counts them, and
    **Valkey calls** are commands, as Valkey counts them.
- **Nightly, on a fixed machine:** the full runs below, measuring what does depend on speed:
  players per core and the time to update everyone, with the results kept so trends show. A drop
  opens an issue rather than blocking anyone. Until the project has a machine for this, the full
  runs happen by hand before each release.

### The runs

| Run                 | What it does                                                          | What it shows                                                     |
| ------------------- | --------------------------------------------------------------------- | ----------------------------------------------------------------- |
| **Evening peak**    | Many games of 8 to 15 players at once, mostly text, with human timing | Players per core, update time, memory per game                    |
| **Reconnect storm** | The server restarts under load and every player comes back at once    | Everyone is back at their table within 30 seconds, deadlines held |
| **Idle rooms**      | 10,000 saved rooms with nobody in them                                | They use no memory, and reopening one is quick                    |
| **Lobby churn**     | People joining, leaving and rejoining lobbies                         | Rate limits hold and nothing leaks                                |
| **Two nodes**       | The evening peak across two app nodes sharing Valkey                  | Rooms route correctly and nothing is lost when a node restarts    |

- **Targets for how it feels:** at the target load, an answer reaches every screen within 250
  milliseconds for 95% of updates, on the nightly machine.
- **Voice is tested separately.** LiveKit has its own load tester for its servers. Ours check our
  part: issuing tokens and changing who hears whom when people move between rooms.
- **Baselines live in the repository,** so a change to them is reviewed like code.
- **The first measurements,** on Windows in a debug build, with 8 games of 12 players:
  - **game traffic:** about 865 KB per player-hour at human pace (two to eight seconds an answer),
    within the target of about 1 MB; 645 bytes per player for each answer accepted. Measured again on
    2026-12-31 (`PERF4`), in games of 17 minutes on average: 484 KB per player-hour, and 677 bytes for each
    answer. Two fifths of it is the seats round the table, sent again with every change, and a sixth is
    what the player alone is told. Chat, voice's own messages and the connection's overhead aren't in
    it. `HUSHFIRE_LOAD_PACE=human` runs it, in about half an hour;
  - **memory per running game:** about 3.6 MB of working set, above the target of 1 MB. The
    measure is coarse and the build unoptimised. On Linux, counting the bytes in use showed the
    allocator held back almost none of it: the bytes in use grew by 2.3 MB a game and the process
    by 2.2 MB. About 1.5 MB was the WebSocket library's 128 KiB read buffer for each connection,
    which it fills with zeros on the first read. With 4 KiB buffers a game takes about 0.6 MB on
    Linux (`PERF3`), and the baseline keeps that figure for Linux; the Windows one was 2.0 MB
    when it was measured again on 2026-12-31;
  - **database writes:** 3.3 rows for each answer accepted;
  - **Valkey calls:** two each time someone opens or joins a room, for the rate limits, and none while
    they play on one server;
  - Three runs in a row differed by under 2% in traffic and writes, and 5% in memory.
- **The first full runs,** by hand on 2026-12-31: a release build on a Windows laptop, with Postgres,
  Valkey and the simulated players on it too. `tests/full_load.rs` has them, and the longest takes 45
  minutes. All met their targets:

| Run                 | What it did                                                               | What it measured                                                                                                                                                        |
| ------------------- | ------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Evening peak**    | 50 games of 12, at the pace of people                                     | An answer reached 95% of screens within 24 ms, and all of them within 53 ms. 441 KB a player-hour, and 1.4 MB a game. The server's own process kept 4% of one core busy |
| **Two nodes**       | The same on two servers, one of which dies                                | 95% of screens within 21 ms. Everyone was back within 28 seconds, 15 of which are the wait before another server takes a room on                                        |
| **Reconnect storm** | The server dies under 600 players, and starts again                       | Everyone was back within a second of its start                                                                                                                          |
| **Idle rooms**      | 10,000 saved rooms with nobody in them                                    | No more memory than none. 95% opened again within 16 ms                                                                                                                 |
| **Lobby churn**     | 16 lobbies, with about 40 people a second coming and going for 10 minutes | 22,020 people came. The server took 47 MB early on and 48 MB at the end                                                                                                 |

By the evening peak, a core would carry about 14,000 players. That's worked out from far fewer, and leaves out Postgres
and Valkey, which would be busy long before. It says only that the server's own work isn't what limits an instance.

## Mutation testing

[cargo-mutants](https://mutants.rs) makes small mistakes in the rules engine, one at a time, such as `<` for `<=` or a function that returns nothing,
and runs the engine's tests against each. A mistake that no test notices shows what isn't tested.

- **It covers the engine alone.** Everyone's game rests on it, and its tests take seconds. What's covered is in `.cargo/mutants.toml`.
- **It runs the engine's own tests.** Some mistakes get past those and are caught by the tests of the bundled games and the standard modules, which take
  minutes for each mistake.
- **It's run by hand,** on a change's own lines while working on the engine, and in full before a release. In full it takes hours.
- **A mistake that gets through isn't always a gap.** Some change nothing anyone could notice. Where it is one, the test that catches it is
  written from what the engine should do, and not from the code.

## Soak tests, fuzzing and chaos

These run nightly alongside the full load runs, in `.github/workflows/nightly.yml`. A failure opens
an issue rather than blocking anyone. Until the project has a machine for them, they also run by
hand before each release, as `CONTRIBUTING.md` says.

- **Soak:** a few hours of steady play, watching for memory or connections that keep growing.
  It's `tests/soak.rs` in `hushfire-server`. Four tables of 8 simulated players play one game after
  another on a server in a process of its own, with mishaps on their connections now and then. It
  fails if a game fails, if the server is more than 25% bigger in the last quarter of the run than
  in the second (the first is left out while it warms up), or if it holds more database
  connections than its pool. Size is the operating system's count, as in the load check, so it's
  coarse; every reading goes to `target/tmp/soak.csv`, and the nightly run keeps them in its
  summary so the trend can be compared.
- **Fuzzing:** the pack compiler, the scenario parser, Fluent text and the server's message
  decoding get fuzz targets. A crash found by fuzzing becomes a normal test before it's fixed.
  They're `proptest` properties, in `hushfire-sim/tests/fuzz.rs` for packs, Fluent text and
  scenarios and `hushfire-server/tests/fuzz.rs` for what browsers send. Inputs are the real files
  and messages with random edits, which reach further into a reader than random bytes do, and
  random text. Every `cargo test` tries a few; the nightly run tries 20,000 of each. A failure is
  shrunk and kept in the crate's `proptest-regressions/`, which is committed, so it's tried first
  from then on. Coverage-guided fuzzing (`cargo fuzz`) would find more, but needs a nightly
  compiler and new dependencies, so it's for later.
- **Chaos:** the database or Valkey stops for a minute during play. Games pause and resume, and
  nothing is lost or leaked. It's `tests/chaos.rs` in `hushfire-server`, with 4 games of 8 at human
  pace. The database refuses connections and drops the server's for a minute, as in a failover;
  then Valkey stops answering for a minute (`CLIENT PAUSE`). Each time the server must say it isn't
  ready, and be ready again soon after. The rooms stop, the players come back as the web app does,
  and every game carries on to its end. Every screen checks that each update follows on from the
  last one it had, so an answer the server confirmed and then forgot would show, and the server's
  database connections must stay within its pool.
- **The first runs,** on Windows in a debug build:
  - **chaos** took 16 minutes. The server was ready again 41 milliseconds after the database came
    back and 5 after Valkey did, and every game ended. The 36 screens made 366 connections between
    them, nearly all of them tries during the database's minute away;
  - **a 15-minute soak** played 18 games with 51 mishaps. The server's working set was 51 MB in the
    second quarter and 48 MB in the last, and it never held more than 9 of its 10 database
    connections. Whether it keeps level over hours is for the first full soak to show;
  - **fuzzing** found nothing in 3,000 tries of each property against the packs and scenarios and
    5,000 against browser messages.

## Next steps

1. **`hushfire-sim`** with random and scripted players, and scenarios run against the real server.
2. **Filling seats with simulated players** in development builds.
3. **The pull-request load check,** its baseline, and the first measurements, which set the final
   cost targets.
4. **The nightly runs:** soak, fuzzing and chaos, by hand before releases until there's a machine.

All four are done, and so are the full load runs, by hand. Still to come: a machine to run them on every night;
coverage-guided fuzzing; and heuristic players.
