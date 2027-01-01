-- What someone lets others see on their profile page (docs/adr/0151-your-games-and-what-others-see.md).
ALTER TABLE profiles
    -- Whether it says which games they've played, and which ones it leaves out.
    ADD COLUMN shows_games boolean NOT NULL DEFAULT true,
    ADD COLUMN hidden_games text[] NOT NULL DEFAULT '{}' CHECK (cardinality(hidden_games) <= 200),
    -- Whether it, and a game they list, say what people have thanked them for.
    ADD COLUMN shows_kudos boolean NOT NULL DEFAULT true,
    -- How they describe their own experience, if they do.
    ADD COLUMN experience text CHECK (experience IN ('new', 'some', 'plenty')),
    -- Whether it says if they come to games they've a seat in.
    ADD COLUMN shows_record boolean NOT NULL DEFAULT false;
