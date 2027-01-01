# Voice in rooms

People in a room can talk aloud if your instance has a [LiveKit](https://docs.livekit.io/home/self-hosting/deployment/) server. It's a program of its own, which carries
the sound between players. Without one, rooms have only text, and the app doesn't mention voice.

## What to know first

- **Nothing anyone says is recorded.** Sound goes through your LiveKit server and is passed on. The connection to it is encrypted. LiveKit itself could
  hear it, so run your own or choose a host you trust, and say in your privacy information who runs it.
- **LiveKit sees players' network addresses.** It knows each of them by a number and each room by a scrambled name, and isn't told anyone's name.
- **When someone reports a person,** their app adds whom it heard talking in the ten minutes before, and when. Nothing about who talked is
  kept otherwise ([ADR 0108](../adr/0108-who-spoke-when.md)).
- **People can have what they say captioned,** by their own browser on their own device. Your server passes captions to those who hear them, and keeps
  none. Someone who reports a person can add the captions they were sent ([ADR 0169](../adr/0169-live-captions.md)).
- **Narrators can stop someone talking in their game,** and your moderators can mute someone in voice for some days
  ([ADR 0107](../adr/0107-controls-over-voice.md)). In a game with no Narrator only a moderator can, once there's a report.
- **People can have cameras on in rooms for adults only,** once whoever leads the room lets them ([ADR 0157](../adr/0157-cameras.md)). Your
  safety settings can turn video off everywhere, or allow it in any room. Pictures go through LiveKit as sound does, and aren't recorded.
- **Pictures cost far more to carry than sound.** Each small one is sent at up to 70 kilobits a second, and one that's been made larger at up to 400. So someone
  who sees nine cameras for an hour takes about 0.3 GB.
- **An adult and someone under 18 can't talk aloud in private** unless your safety settings allow it. They can write.

## Set it up

You need a machine that players can reach, a name for the voice server such as `voice.example.org`, and a certificate for it that browsers trust. One you
signed yourself won't work.

1. **Make a secret,** and set it as `LIVEKIT_API_SECRET` for both the server and LiveKit. It lets whoever has it into any room's voice.

   ```sh
   openssl rand -hex 32
   ```

2. **Say where players reach the machine.** Set `LIVEKIT_NODE_IP` to its public address, such as `203.0.113.7`.

3. **Open these ports** to everyone:

   | Port     | What for                                             |
   | -------- | ---------------------------------------------------- |
   | 443 TCP  | Your proxy, for the site and for the voice server.   |
   | 7882 UDP | The sound and pictures.                              |
   | 7881 TCP | The same, for people whose network doesn't pass UDP. |

   Keep 7880 closed. It's LiveKit's own port without encryption, and the Compose file only opens it to the machine it's on.

4. **Give it its name.** With the Compose file's own proxy, set `VOICE_DOMAIN=voice.example.org` in `deploy/.env`, and the proxy gets a certificate
   for it. With a proxy of your own, have `https://voice.example.org` go to `http://127.0.0.1:7880`. It has to pass WebSockets on.

5. **Add it to your instance file:**

   ```toml
   [voice]
   url = "wss://voice.example.org"
   api_url = "http://livekit:7880"
   api_key = "hushfire"
   ```

6. **Start both:**

   ```sh
   docker compose -f deploy/compose.yaml --profile https --profile voice up --build -d
   ```

If you run LiveKit without the Compose file, give it the same `port`, `rtc` and `keys` as [`deploy/compose.yaml`](../../deploy/compose.yaml) does.

## Try it before you tell anyone

Open a room on your site and join its voice. Then join from a phone that's on mobile data, not your own network, and check that each hears the other.

| What you see                                 | What to check                                                                                                     |
| -------------------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| The room has no voice                        | `[voice]` is in the file the server reads, and you've restarted it.                                               |
| Joining fails for everyone                   | `https://voice.example.org` opens in a browser and says OK, and both programs have the same `LIVEKIT_API_SECRET`. |
| They join, and hear nothing or soon drop out | `LIVEKIT_NODE_IP` is the public address, and 7882 UDP and 7881 TCP are open.                                      |
| It works at home and not at someone's office | Their network may only let port 443 through. See below.                                                           |

**Networks that only allow port 443** need LiveKit's own relay, called TURN. It takes a second name and certificate, and has to answer on
port 443, so it can't share an address with your site. LiveKit's guide says
[how to turn it on](https://docs.livekit.io/home/self-hosting/deployment/).

## What hasn't been tried

This has run on one computer, with a real LiveKit server and pretend microphones and cameras in Chromium. It hasn't yet been tried across the internet, in Safari or Firefox, on a phone, or
with a full table of people. LiveKit runs a little slower in a container that doesn't share its machine's network, and we haven't measured how much.
