# 0102. A setup of your own is a pack's setup with changes

- Status: Accepted
- Date: 2026-12-28

## Context

Setups are fixed in their packs. [Game-model section 7b](../design/game-model.md#7b-setups-and-dealing) and
[community.md section 8](../design/community.md) want Narrators to copy a setup, change it, and keep it or share it.

A setup is more than a list of roles. It can add phases, order the night, say who learns what, and mark or bluff with particular
roles. Folk Werewolf's Wise Woman, for one, needs a place in the night that only her own setup gives her.

## Decision

- **It's one of a pack's setups, with changes.** They're kept beside the game's modifiers, and the pack itself isn't touched. So the
  game keeps its pack's fingerprint, words, version and rating, and following a new version works as it does for any other game.
- **What can change:** which of the setup's roles are left out, how many copies of a role there can be, how many of each category are
  dealt for each number of players, and a smaller range of players. Modifiers are chosen as well, as they are now.
- **Roles can be left out, never brought in.** Whatever the setup's plan can play, it can still play, so nothing needs checking again
  but the deal. The way to have a role is to start from a setup that has it.
- **What the setup says about a role that's left out goes with it,** such as a mark, a bluff or a rule about who sits beside whom.
- **Changes that can't be played are refused, with every reason:** a role every game needs, one that's only dealt beside another that's
  gone, counts that don't add up, or too few roles for a number of players. A category that the setup always deals somebody in can't be
  emptied, because a game with no werewolves is over before it starts.
- **Whether there are enough roles is answered by dealing,** with the same code a game uses, for each number of players.
- **Players see the changed list.** The role list announced at the start is the one dealt from, the lobby says what's changed,
  and the role sheet's address names the roles left out.
- **The device checks changes as they're made,** with the engine it would play the game with, and the server checks a room's again.
  When an update means a room's changes can't be played, its lobby goes back to the pack's own setup, as it does with modifiers.

## Consequences

- Saved games hold their changes, and ones without any are saved as they were before.
- Packs should offer one setup with everything in it, for people to start from.
- Nobody can make an unplayable night, but nobody can add a new phase or a role from another setup either. That's what making a pack is for.

## Alternatives considered

- **Compiling a new pack for each.** Every one would need its own fingerprint, words and updates, and phones would have to fetch it.
- **Letting any of the pack's roles in.** A role with no place in the setup's night would never wake.
- **Editing everything a setup can say.** It's most of the pack format, and the form builder (`PK8`) is the place for it.
