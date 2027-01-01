# 0112. Traces hold only what the server chose to write

- Status: Accepted
- Date: 2026-12-29

## Context

[ADR 0001](0001-tech-stack.md) says the server exports traces with OpenTelemetry, so an operator can see where time goes when something is slow.
Traces are finer than the [metrics](0110-metrics.md): one line for each thing done, with when it was done. They may go to a company that isn't the
operator.

The web library's own tracing notes the address asked for. A room's address is its invite, so passing on whatever libraries trace would hand out rooms.

## Decision

- **`[server] traces` names a collector,** such as `http://collector:4318`. Without it nothing is sent.
- **Three things are traced:** a request, what it waited for the database, and a room updating. Nothing else is ever sent, whatever a library
  traces.
- **A request has its method, its route as it's written in the code, and how it was answered.** A room's update has only when it was and how long it took, and
  nothing ties two updates of one room together.
- **Reports and moderation leave no trace,** as with the metrics. The database is traced only within a request that's traced, since a wait on its own would show
  that something had been left out.
- **The server writes the messages itself,** in OpenTelemetry's JSON. The format is stable and we send one kind of message. Its libraries would add a second copy of our web client and several more packages.
- **Playing never waits for it.** Steps are sent every five seconds. While the collector can't be reached they're let go, and the log says so once.

## Consequences

- The server doesn't take part in a trace that began elsewhere, such as in the operator's proxy. Anyone could send it a made-up one.
- The last few seconds before a restart aren't sent.
- There's no setting for a password. A collector on the operator's own network can add one before passing traces on.
- Something new to trace is added in `traces.rs`, where what it says can be seen in one place.

## Alternatives considered

- **OpenTelemetry's own libraries,** with a filter on what they pass on. A field somebody added to a library later would go out until we noticed.
- **Sending a share of the traces.** A collector can do that, and a small instance wants them all.
