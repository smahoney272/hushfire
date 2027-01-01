# 0110. Metrics are totals, on an address of their own

- Status: Accepted
- Date: 2026-12-28

## Context

[instances.md section 6](../design/instances.md#6-hosting) wants numbers for an operator's own monitoring, on a private address and off by default. They have to be useful
for noticing trouble. They mustn't become a second place where someone's play can be followed.

## Decision

- **`[server] metrics` names an address, and `/metrics` there gives the numbers.** Without it nothing listens. The instance's own address never serves them, so
  a proxy that passes everything on can't make them public by mistake.
- **The text format Prometheus reads.** Nearly every monitoring tool understands it. It's a few lines of text, so the server writes it without a library.
- **Totals only.** Nothing carries a person, account, room, game or address. A request is counted by its route as it's written in the code, such as
  `/api/rooms/{room}/people`. One that matches no route, or uses a made-up method, shares a line with the others, so nobody can fill the server's memory with them.
- **Two lengths of time are kept:** how long a request takes, and how long a room takes from hearing something to having told everyone. The second is
  the one players feel, and what `PERF2` has a target for.
- **Reports aren't counted,** and neither is any request to make one or deal with one, in the totals or the times. An operator isn't told of a report about them, and a number that went up without the queue changing would tell them.
- **It's read live.** The database and Valkey are asked when the numbers are, so a monitor that asks every 15 seconds adds two small questions each time.

## Consequences

- Whoever can reach the address can read it. There's no password: the guide says to keep it on a private network.
- Counts start again when the server does, which Prometheus expects.
- A room's time ends when its messages are handed to each connection, not when they arrive on a phone.
- With several servers, each has its own numbers, for the monitoring to add up.

## Alternatives considered

- **Pushing metrics out over OpenTelemetry.** The export of traces (`CI5b`) could carry them later. On its own it would need a collector running before a small
  instance saw anything.
- **A metrics library.** It would bring more kinds of number than are needed, and make it easy to add a label that says too much.
- **Showing them on the instance's own address to operators only.** Monitoring tools don't sign in.
