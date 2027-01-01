# 0160. News by Discord message

- Status: Accepted
- Date: 2026-12-31

## Context

[ADR 0132](0132-news-by-email.md) sends people news by email if they choose it. [community.md section 7](../design/community.md#7-social) also has it sent by Discord message, which waited for [our bot](0111-discord-voice-bot.md).

Discord warns against a bot that messages people who haven't asked, and can stop it from messaging anyone new ([its documentation](https://docs.discord.com/developers/resources/user), read on 30 December 2026).

## Decision

- **Everything ADR 0132 decides holds for both,** including what's sent, how soon, quiet hours, and that nothing is sent until someone chooses it.
- **It goes one way or the other,** by email or by Discord, for everything they chose.
- **It goes to the Discord account they sign in with.** We never message anyone else.
- **The bot says hello as they choose it.** That's how we learn that it can. If Discord refuses, they're told why and nothing changes.
- **If Discord refuses later, we stop** until they choose again, and the page says so. It doesn't switch to email by itself.
- **A message says up to five things,** counts the rest, and has the link that stops them all, as an email does.

## Consequences

- Discord sees what the messages say, which the page and the privacy template both say.
- They have to share a server with the bot and let that server's members message them. Someone who leaves the last one stops hearing, and may not know until they open the page.
- Someone with no email address can now have news sent.

## Alternatives considered

- **Email and Discord together, or a choice for each kind of thing.** It'd be a table of choices for few people, and the same news twice.
- **Going back to email when Discord refuses.** It'd send to an address that they'd chosen not to use.
