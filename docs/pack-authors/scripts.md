# Scripts

The [pattern library](patterns.md) and the parts it's built from cover most roles. When a role needs a calculation they can't do, write a
script for that one calculation.

A script is a small [Rhai](https://rhai.rs/book/) program in your pack's `scripts/` folder. It's given some values and answers with one.
That's all it can do. It can't look at the game, ask anyone anything or change anything. Your ability reads what the script needs, and
decides what to do with the answer. So a script never has to think about who is lying, who is protected or who may be told.

**Games with scripts are played online.** The app on a phone can show them, but only a server can run them. Someone who runs the site
reads a pack's scripts before it can be played. If you add one to a space, it's sent to them, and they say yes or tell you why not.

## An example

This role learns how long the longest row of villagers is, counting around the table. Nothing in the ability language can find a row, so a
script does.

The ability goes in the role's `abilities` list:

<!-- roles/reckoner.yaml -->

```yaml
- ability:
    id: reckon
    trigger: { phase: { phase: night } }
    body:
      - tell:
          to: { of: [me] }
          fact: longest-row
          value:
            script:
              script: longest-row
              with:
                teams:
                  agg:
                    agg: list
                    set:
                      { players: { is: { of: it, facet: alive, value: { lit: { bool: true } } } } }
                    per: { attr: { of: it, facet: team } }
              otherwise: { int: 0 }
```

The script is `scripts/longest-row.rhai`:

<!-- scripts/longest-row.rhai -->

```rust
// How many people in a row, around the table, seem to be villagers.
let longest = 0;
let row = 0;
// Going round twice finds a row that passes the first seat.
for team in teams + teams {
    if team == "village" {
        row += 1;
    } else {
        row = 0;
    }
    longest = max(longest, row);
}
// If everyone is a villager, the second time round counted them again.
min(longest, teams.len())
```

- **`script`** names the file, without `.rhai`.
- **`with`** is what the script is given. Each entry becomes a name it can use, with `_` in place of `-`, so `their-bids` is `their_bids`.
- **`agg: list`** gathers one value from each player, in seat order. Here it's the team each living player seems to be on. Someone who
  seems to be on another side counts as that side, as they would for any ability.
- **`otherwise`** is the answer if the script fails. Without it, the answer is nothing.
- **The last line** of a script, without a `;`, is its answer.

You can use a script anywhere the language takes a value.

## What scripts work with

| In the game     | In a script                                                                                      |
| --------------- | ------------------------------------------------------------------------------------------------ |
| A number        | A whole number. There are no fractions                                                           |
| Yes or no       | `true` or `false`                                                                                |
| A name          | Text: `"village"`. An answer that's text has to be a name such as `night-watch`                  |
| A player        | A seat. You can compare two with `==`, look for one in a list, and answer with one               |
| Nothing         | `()`                                                                                             |
| A list or a map | A list `[1, 2]` or a map `#{ most: 2 }`. Read a map with `scores.most`, or `scores["night-owl"]` |

A map lets a script answer with several things at once. Keep the answer with `let`, and read each part with `field`.

Scripts can use these functions, and any you write with `fn`:

- **Numbers:** `abs`, `is_even`, `is_odd`, `is_zero`, `max`, `min`, `range`, `sign`
- **Lists and maps:** `all`, `append`, `chop`, `clear`, `contains`, `dedup`, `drain`, `extract`, `filter`, `find`, `find_map`, `for_each`, `get`,
  `index_of`, `insert`, `is_empty`, `keys`, `len`, `map`, `order`, `order_by`, `order_desc`, `pad`, `pop`, `push`, `reduce`, `reduce_rev`, `remove`,
  `retain`, `reverse`, `set`, `shift`, `some`, `sort`, `sort_by`, `sort_desc`, `splice`, `split`, `truncate`, `values`, `zip`
- **Names:** `ends_with`, `starts_with`, `type_of`

There's no random function, and no clock. To break a tie at random, have the script answer with everyone who is level, and let a `pick`
choose between them.

## Limits

A script stops if it does more than 20,000 things, has functions calling each other more than 16 deep, or makes a list longer than 500
items. It stops at the same place on every machine. One moment of a game can run at most 200 scripts.

When a script stops or goes wrong, the ability uses `otherwise`. The Narrator's log says which script failed, on which line and why. Players
aren't told, because it could give a role away.

## When something's wrong

Compiling the pack checks every script, and points at the line:

```text
error: there's no function `revrse` that scripts can use; did you mean `reverse`?
  --> scripts/longest-row.rhai:3:7
```

It can't find everything before the script runs. [Write a scenario](scenarios.md) that uses the ability, and check that it says what you
expect.
