# 0132. News by email is chosen, and says only what's still true

- Status: Accepted
- Date: 2026-12-30

## Context

[ADR 0131](0131-news.md) keeps the news of someone's games and shows it in the app. A chair can be kept for as little as ten minutes, so people need a way to hear with the app closed.
[community.md section 7](../design/community.md#7-social) asks for a choice for each kind of thing, quiet hours and a daily digest.

## Decision

- **Nothing is sent until someone chooses it.** People gave their address to sign in. The News page has the way to choose.
- **Six kinds of thing, each straight away, once a day or not at all:** a chair for them or one they lose, answers, invitations, people asking for a chair in their game, reminders, and games that move or are taken down.
- **It's put together when it's sent.** What they've seen in the app, or has stopped being true, isn't in it. What happened before they first chose isn't either.
- **One email at a time.** News waits a minute, in case they're looking at the app. What's happened since the last email goes together, and there are at least five minutes between them. Daily news goes at 9 in the morning, with what happened before then.
- **Quiet hours** hold everything until they end. Hours are by the time zone of the device they last chose on.
- **Every email can stop them all, signed in or not.** The link goes to a page with a button, and the headers that mail apps look for (RFC 8058) let theirs do it. The key in it does nothing else.
- **It goes to the first address they sign in with.** Someone with only a passkey or Discord can add one.
- **It's written down as sent before it's sent.** If the mail server is down it's lost, and still in the app. The other way round, a fault could send it over and over.

## Consequences

- Whoever carries the email learns the games' names and times and who runs them. The privacy template says that they see what an email says.
- Someone who chooses once a day can lose a chair that was kept for them. The page says so.
- Emails are in English, as the others are, and quiet hours are off until they're turned on.
- An instance that lists no games has no news to send.

## Alternatives considered

- **Having the urgent ones on from the start.** More people would keep their chairs, but they'd be sent something they didn't ask for. An instance's operator may have to answer for that.
- **A time for the daily email that each person sets.** Quiet hours that end later already move it.
- **Several addresses.** It'd need a choice for each, for few people.
