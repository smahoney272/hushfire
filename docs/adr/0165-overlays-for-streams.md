# 0165. Overlays for streams

- Status: Accepted
- Date: 2026-12-31

## Context

[table.md section 9](../design/table.md#9-streaming) has overlays a streamer lays over their picture: the seat circle, votes, the timer and the phase. Streaming programs show a web page as a "browser source", with nobody there to sign in or type a name, and lay it over the picture wherever it's transparent.

## Decision

- **An overlay is a page of its own for someone who watches the room** ([ADR 0096](0096-watching-a-room.md)), so it's sent the public view and nothing else. Whoever leads the room must have let people watch.
- **Whoever watches makes its link.** It holds their own key to the room, in the part of the address that browsers never send to a server. So it needs no age, name or sign-in of its own, and it adds nobody to the count of people watching.
- **They choose what's on it,** and can use one link for each part to place them apart.
- **A game with someone under 18 in it can't be put on a stream,** unless the instance's safety settings allow it
  ([ADR 0049](0049-protections-for-minors.md)). Everyone who plays or runs the game counts, and not those who only watch. The overlay
  empties if someone under 18 joins, and the room says only that this game can't be put on a stream.
- **There's nothing to press,** and nothing around it. Each part has the theme's paper behind it, so its words are readable over any picture.
- **It's empty when there's nothing to show,** such as when the room closes or the connection has never been made. A stream is no place for an error.

## Consequences

- Sending the watcher away, or turning watching off, empties the overlay.
- The link is as private as the watcher's place in the room. Someone who gets it can watch, and leave, as them.
- It's live. Someone playing who watches the stream learns only what they could already see, so public facts need no delay. The truth would, and isn't on it.
- What it looks like in OBS or any other streaming program hasn't been tried.

## Alternatives considered

- **A key made for overlays alone.** It would need its own row, limits and way to take it back, to protect what anyone with the watch link can see.
- **Joining from the streaming program.** Someone would have to type their age and name into a browser source.
