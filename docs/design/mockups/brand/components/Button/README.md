# Button

Round, warm pill buttons in sentence case: one ember primary per view, quiet secondaries, and a danger style that always carries an icon and words.

- **Primary:** `ember-fill` with `on-ember` text and a `text`-coloured 2px border (needed in Day, where the fill is under 3:1 against linen).
- **Secondary:** transparent with a `line-strong` border. **Danger:** `danger` text and border, plus an icon.
- 48px minimum height (44px is the floor), `button` text style, 3px `focus` ring with 3px offset.
- The consumer provides the label and handler; labels say what happens ("Pull up a chair", not "Submit").
