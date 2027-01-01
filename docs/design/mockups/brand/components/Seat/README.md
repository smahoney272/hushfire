# Seat

A player's place in the circle: a round token with the player's initial, their name, and a status line in words.

- **States:** not voted, spark given (an ember diamond on the token), on the block (3px ember ring, `shadow-glow`, upward triangle), dead (dashed outline and a cross), and at night a paper silhouette with a `line-strong` rim.
- Every state is carried by shape and text as well as colour. The whole seat is one button whose accessible name reads "Theo, on the block".
- Minimum target 60px; seats sit on a ring around the fire, with a list view for screen readers and narrow phones.
- The consumer provides the player name, initial or avatar, and the state; game packs supply the words for their own statuses.
