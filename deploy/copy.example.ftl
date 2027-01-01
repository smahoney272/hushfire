# An instance's own words, in Fluent (https://projectfluent.org). Copy this beside your instance file,
# name it there, and build the app with both:
#
#   [copy]
#   en = "copy.en.ftl"
#
# Leave out anything you don't want to change. These six are all that can be. { $instance } puts in
# your instance's name, and { $narrator } what you call the Narrator.

# The home page: a small line above the heading, the heading, and the welcome under it.
welcome-label = Every Thursday from seven
welcome-heading = Come in out of the rain
welcome-text =
    { $instance } plays social deduction games around a real table and online. Your
    { $narrator } will show you how.

# What the app calls the person running a game, and two or more of them. The games' own words, such as
# what a role does, still say Narrator. Nobody else in a room can take this as their name.
narrator = Game Master
    .plural = Game Masters

# What the app calls a community here, and a smaller circle inside one. They can come anywhere in a
# sentence, so leave off a capital unless they always have one.
space = club
    .plural = clubs
group = table
    .plural = tables
