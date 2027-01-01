-- What a sign-in method is shown as to its owner, when its subject isn't something to show: a
-- Discord account's name, which the subject, its user id, isn't. It's updated each time the method
-- signs in, since people change their names.

ALTER TABLE account_methods
    ADD COLUMN display text CHECK (length(display) BETWEEN 1 AND 100);
