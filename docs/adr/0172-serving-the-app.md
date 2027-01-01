# 0172. The server sends the app

- Status: Accepted
- Date: 2026-12-31

## Context

The app was built for one instance: its name, colours, words and icons were compiled in ([ADR 0004](0004-whitelabel-instances.md)). So an operator needed Node, Rust and a web server of their own, and the container image had only half an instance in it. A release has to be something an operator can run as it is, and signing one means everyone runs the same files.

## Decision

- **A release has one build of the app, for every instance.** The places for an instance's name, colours, language and settings are left open in its page.
- **The server fills them in when it starts,** and sends the app from the address it answers everything else at. It puts the same public settings in the page that `GET /api/instance` answers, and the instance's own words. The rest of the instance file stays on the server, as before.
- **It keeps the filled-in page in memory, and writes nothing.** The files that have their contents in their names are sent as they are, and browsers keep them. The page, the manifest and the service worker are asked for each time.
- **An installed app notices a new brand as it notices a new version.** The service worker lists a fingerprint of each file it keeps, and the server puts in those of the files it changed.
- **Pictures come from beside the instance file,** and only the ones it names. Nothing else in that folder can be asked for.
- **The server checks colours for contrast,** as the build did, and doesn't start with a theme that's hard to read ([ADR 0005](0005-accessibility.md)).
- **The page says what it may load:** the server's own files, the pictures the instance file has elsewhere, and its voice server. No other site can show it in a frame, or is told which page someone came from.
- **HTTPS comes from Caddy** in the Compose file, turned on by a profile. It gets and renews certificates without being asked.

## Consequences

- Running an instance takes a container and a file. Changing its brand takes a restart.
- Branding a page is written twice, in Rust for a release and in TypeScript for development and for an instance that builds its own app. Shared fixtures keep the two alike.
- Opening the app reaches the server that plays the games. It's a few small answers, because most of the app is kept by the browser, and a large instance can put a cache in front.
- An instance that had its app load something from another site, in a build of its own, has to go on sending that build itself.
- An app built for one instance can't be served this way, and the server says so when it starts.

## Alternatives considered

- **A start script that writes the brand into the files,** in a container of its own with a web server. It needs somewhere it can write, and another program that reads the instance file.
- **The app asks for its brand when it opens.** Its first screen would show nobody's name, or the last instance's, and chat apps read a link's preview without running anything.
- **Building the app on the operator's machine when the container starts.** It takes minutes and gigabytes, and what runs isn't what was signed.
- **nginx or Traefik for HTTPS.** Both need more set up to get certificates.
