# 0170. Rooms on several servers

- Status: Accepted
- Date: 2026-12-31

## Context

A room is one task on one server ([ADR 0021](0021-online-rooms.md)). An instance that grows, or that wants to update without stopping games, needs a second server, and [ADR 0001](0001-tech-stack.md) says rooms are routed between them through Valkey. Whatever is in front sends each browser to either one, so two people at the same table can reach different servers.

## Decision

- **A room runs on one server at a time, the one that holds its lease in Valkey.** A lease lasts 15 seconds and is renewed every 5, for all of a server's rooms together. Playing never calls Valkey.
- **The other servers pass people on.** Someone who reaches another server is carried over a private WebSocket link to the one that has the room. The room treats them as anyone else, so it sends them only their own projection, and the server between only passes it on.
- **A server that stops gives its rooms up,** and browsers come back to them on another at once. One that dies is noticed when its leases run out, and its rooms open elsewhere from Postgres.
- **Postgres still decides.** A lease only says where a room should run. A server that has lost one without knowing can't write another step of its game, and it stops the room the next time it looks.
- **One server leads.** It holds a lease of its own, and does what's done once for the instance: news, moving waitlists up, posts on Discord and clearing up there.
- **The link listens on an address of its own,** and lets in only a server that shows the instance's key. The key is compared without its timing giving anything away, and it comes only from the environment. A link isn't encrypted, so it's for a private network, as Valkey is.
- **It's off unless `[nodes]` is in the instance file.** One server has no leases and asks Valkey nothing about rooms.

## Consequences

- Servers can be updated one at a time. People in the rooms of the one that stops are dropped for a moment and come back.
- When a server dies, its rooms can't be reached for up to 15 seconds.
- While Valkey is away, rooms that are open go on. No room can open, and no server leads.
- Two servers that can't reach each other, but can both reach Valkey, leave people unable to come in through the wrong one. A moderator's change to a room can fail to reach it, and the log says so. The room reads it when someone next connects.
- Links have a version. Servers whose versions differ refuse each other, so an update that raises it has to replace them all at once. The changelog will say when one does.
- Each room has its own link from each other server with someone in it, which keeps a busy room from holding up another.
- How much each server is used is known to the others within 5 seconds. Metrics stay each server's own ([ADR 0110](0110-metrics.md)).

## Alternatives considered

- **Sending everyone in a room to the same server** by its address, with rules in the proxy. It's quicker, and it ties an instance to a proxy that can do it. Moving a room when a server stops is then the proxy's problem.
- **Passing every message through Valkey.** There'd be no link to keep, and Valkey would carry all of the traffic, with everyone's private views in it.
- **One link between each two servers.** Fewer connections, and one slow room would hold up the rest.
- **Leases in Postgres.** One part fewer, for a write every few seconds for every open room. Every instance has Valkey already.
