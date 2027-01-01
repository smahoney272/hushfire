# The manual accessibility checklist

[ADR 0005](../adr/0005-accessibility.md) asks for a person to try every release with a screen reader and with only a keyboard.
The automatic checks find missing labels, poor contrast and small targets. They can't tell whether a game makes sense by ear, or
whether someone can keep up. This is for finding that out.

It has never been run in full. Whoever runs it first will find steps that are wrong or missing: fix them here too.

## Before you start

- Use a server like the one being released, with online rooms on. [CONTRIBUTING.md](../../CONTRIBUTING.md#trying-a-game) says how to
  start one, and how to fill a room with simulated players so that you can do this alone.
- Someone who uses a screen reader every day finds far more than someone who's learning one. Ask, and pay them for their time.
- Turn the screen off, or look away, for the screen-reader parts. It's easy to fill in what you didn't hear.

| Do this with                    | Which parts                          |
| ------------------------------- | ------------------------------------ |
| Keyboard only, any browser      | All but 2                            |
| NVDA with Firefox, or JAWS      | All                                  |
| VoiceOver with Safari, on iOS   | 2, 3 and 4, since players use phones |
| TalkBack with Chrome            | 2, 3 and 4                           |
| VoiceOver with Safari, on macOS | 1, 2 and 5                           |

## 1. Every page

- [ ] The first Tab reaches **Skip to main content**, and it works.
- [ ] You always see which control the keyboard is on, and nothing covers it.
- [ ] Tab goes in the order things are read, never gets stuck, and never lands on nothing.
- [ ] After a page or step changes, the keyboard is on its heading, not back at the top.
- [ ] Escape closes whatever opened last, and the keyboard goes back to what opened it.
- [ ] At 200% zoom, and at 320 px wide, everything can be read and used without scrolling sideways.

## 2. What's read out

- [ ] Each heading, list and button is named so that it makes sense on its own.
- [ ] Moving by heading and by landmark gets you round the board and the player's screen.
- [ ] Nothing is read twice, and nothing that matters is cut off by what comes next.
- [ ] A player's row says their name, whether they're alive and anything else shown beside them.
- [ ] Names, pronouns and game words are said well enough to be recognised.

## 3. A whole online game as a player

Join by the link, and play Folk Werewolf to the end. Then do it again with the rules running the game.

- [ ] Say your age, give a name and join.
- [ ] Hear who comes and goes in the lobby, without being swamped.
- [ ] Learn your role, and nothing about anyone else's. Check that nobody near you would learn it from what's on screen.
- [ ] Hear that night has come and that you're being asked something, and answer in time.
- [ ] Hear the morning's news once, from start to finish.
- [ ] Find out how long is left, with each choice under **When a screen reader reads out the time left**.
- [ ] Vote, change your vote if the game lets you, and hear the result, with each choice under **What a screen reader reads out in votes**.
- [ ] Read back through the story and find something said two days ago.
- [ ] Read the chat, write in it, react to a message and report one. Turn off new messages being read out.
- [ ] Join voice, mute yourself, hold a key to talk and turn someone down. Check that your screen reader and the voices can be told apart.
- [ ] Lose the connection, and know that you have. Get back in.
- [ ] Die, and know that you have.
- [ ] Block someone, report someone and leave.

## 4. A game at a real table

- [ ] As the Narrator, start a game, deal, and pass the device round to show each role.
- [ ] Run a whole night: hear each step, who wakes, and what to tell them.
- [ ] Do everything that can be dragged without dragging: seats (**Players**) and markers (**Correct something**).
- [ ] Run a vote, go back a step, and put a mistake right.
- [ ] As a player, join by typing the link and not by scanning the code. Take a seat, and answer at night.
- [ ] Check that a phone read aloud gives nothing away to the person beside you, with an earphone and without.
- [ ] Read the role sheet, and find one role in it quickly.

## 5. Running a community

- [ ] Sign up, sign in with each method offered, and delete the account.
- [ ] Make a space, invite someone, give them a role and take it away.
- [ ] As a moderator, open a report, read the evidence, act on it and answer an appeal.
- [ ] As an operator, change a safety setting and hear what it did.

## 6. Settings

- [ ] **Motion:** at **Calm** nothing slides, spins or flashes. At **Off** nothing moves. The game's big moments can be skipped at any setting.
- [ ] **Contrast**, **Theme** and **Spacing:** play one day with each. Nothing disappears or overlaps.
- [ ] The device's own settings for motion, contrast and text size are followed.
- [ ] Look at the pictures that `pnpm e2e colour-vision` attaches. Teams, deaths and votes can be told apart in each.

## Writing down what you find

Open an issue for each problem, saying what you used (such as NVDA 2026 with Firefox), what you did, what you heard and what you
needed. These stop a release:

- someone can't finish a game, or can't answer in time;
- someone learns, or gives away, something the rules keep secret;
- someone can't block, report or leave.

Keep a short record with the release: who tried what, with which versions, and the issues opened.
