# 0169. Live captions made on each speaker's own device

- Status: Accepted
- Date: 2026-12-31

## Context

[ADR 0005](0005-accessibility.md) plans live captions for voice, as an opt-in that respects privacy, and [the safety design](../design/safety.md#recording-and-captions) says they're never stored. Someone who can't hear can write in every channel, but can't follow what the others say aloud.

Turning voice into words needs something to listen to it. Our server never hears anyone ([ADR 0106](0106-two-tracks-each.md)). Most browsers' speech recognition sends the sound to the browser maker's server. Some can now do it on the device, and can be told to do it only there.

## Decision

- **Each person chooses whether what they say is captioned.** Their own browser does it, on their device. A browser that can't keep it there isn't asked to, and the person is told. It may download a language the first time.
- **It listens to what's sent, not to the microphone,** so nothing said with the microphone off is captioned.
- **A caption goes only to those who hear it.** The speaker's app says which track it was said on and who could have that then. The server passes it on only if they still talk on that track, and only to those named who can still hear them. Moving between the table and a private talk drops what was being said.
- **It's sent only to those who asked for captions,** and nobody is told who did. Everyone is told whose voices are captioned, so a reader knows whose aren't.
- **Someone can have the room asked for captions without saying who asks.**
- **The server keeps none.** A reader's page keeps the last ten minutes in memory.
- **A reporter can show the captions they got of someone's words,** if they choose to. The server puts a mark on each finished caption that only it can make, for that reader alone. So a report holds only captions that were sent, though nothing was stored.

## Consequences

- Few browsers can do this yet, and the page says so. Everyone can read captions, whatever their browser.
- Someone who doesn't have captions made can still be understood only by those who hear them. The app asks, and never insists.
- Captions can be wrong, and the page says that too. A moderator is told the same.
- A changed app can send words its owner never said, as it could send any sound. They're still theirs, and can be reported.
- A mark can't be checked once the voice server's secret changes.
- Watchers aren't in voice, so they and overlays get no captions. Someone who streams from inside a game can show their own.

## Alternatives considered

- **Recognition on our server, or the voice server.** Something there would hear everyone, private talk included.
- **The browser maker's server.** Good captions in more browsers, and it'd send everyone's voice to a company they didn't choose.
- **A speech model that comes with the app.** It'd work in every browser. The small ones are tens of megabytes, slow on phones, and beside a game they'd drain them. It could be added later, behind the same choice.
- **Each reader's device making them.** It'd work without the speaker's choice, and that's the trouble with it.
