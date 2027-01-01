# Cues

The `cues` module gives your game's own abilities a moment to act: drawing a secret word, laying out cards, or deciding who won.
[ADR 0125](../adr/0125-cues-and-unseen-cards.md) has the reasons behind it.

## A plan

```yaml
- id: a-word-is-drawn
  modules: [{ module: cues, settings: { cue: draw-a-word } }]
  exits:
    - when: { event: { module: cues, name: cue-done } }
      then: { to: questions }
```

`cue` is the only setting, and any name will do. Nobody is asked anything, so the phase is over at once.

An ability in `rules/` hears it:

```yaml
game-abilities:
  - ability:
      id: draw-a-word
      trigger:
        event:
          event: cue-given
          filter: { cmp: [{ field: { of: event, field: cue } }, eq, { name: draw-a-word }] }
      body:
        - pick: { var: word, by: rand, from: { of: [{ name: kettle }, { name: compass }] } }
        - tell: { to: { players: null }, about: me, fact: word, value: { get: word } }
```

## Going a different way

Whatever an ability emits comes before `cue-done`, so list that exit first:

```yaml
- id: clear-the-table
  modules: [{ module: cues, settings: { cue: clear-the-plates } }]
  exits:
    - when: { event: { module: abilities, name: supper-over } }
      then: { to: verdict }
    - when: { event: { module: cues, name: cue-done } }
      then: { to: next-course }
```

`content/conformance/silent-supper` counts its rounds this way, and `content/conformance/moonlit-ball` opens the curtain only for a
player who slipped away.

## Moving cards without their owners knowing

An ability's `move` shows a card to whoever had it and whoever has it now. With `face: up` everyone sees it, and with `face: unseen` only the
Narrator does:

```yaml
- move:
    items: { zone: { zone: coat, owner: { get: first } } }
    from: { zone: coat, owner: { get: first } }
    to: { zone: coat, owner: { get: second } }
    face: unseen
```

The players go on seeing what they were told before, so say in your rules that it may have changed. `content/conformance/borrowed-coats` has a
whole night of these.
