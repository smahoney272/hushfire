# Making it yours

Your instance's name, colours, icons, words and links come from your instance file, so there's no code to change. Start from
[`instance.example.toml`](../../deploy/instance.example.toml), whose comments explain each setting.

| What                                        | Where                          | Notes                                                                                                                      |
| ------------------------------------------- | ------------------------------ | -------------------------------------------------------------------------------------------------------------------------- |
| Name, description and who runs it           | `[identity]`                   | The short name goes under the app's icon, so it's 12 characters at most                                                    |
| Icons, and the picture for links in chats   | `[icons]`                      | Without `social_preview`, a link shows only your name and description                                                      |
| Terms, privacy, rules and support           | `[links]`                      | [Templates to start from](README.md#templates). Your site says which are missing                                           |
| Colours                                     | `[theme.night]`, `[theme.day]` | Five colours for each theme. The server won't start with one that's hard to read, and says which it is                     |
| The welcome, and your word for the Narrator | `[copy]`                       | [How to write your own words](../../deploy/README.md#your-own-words). You can rename spaces and groups too                 |
| Language                                    | `[content] default_locale`     | Only English comes with the app. Numbers and lists follow the language, and pages turn round for one written right to left |
| Which games are offered                     | `[content] enabled_games`      | Operators can turn them off, and add packs, in the app                                                                     |
| "Powered by Hushfire"                       | `[attribution]`                | You can hide it                                                                                                            |

**The source code link always shows,** because the licence requires it. If you change the code, point it at your version.

## When you change it

The server reads the file when it starts, and puts what's in it into the app it sends. So after a change, restart the server. Each device has the
change the next time it opens the app. A phone can take some days to change the icon and name on its home screen.

Put your icons beside the instance file, in a folder such as `brand`, and name them there: `app = "brand/icon.svg"`. Only the pictures the file
names are sent to anyone. **Your site can show pictures only from itself** and from the addresses in `[icons]`.

If you'd rather have your own web server send the app, build it for your instance and leave `HUSHFIRE_APP` unset:

```sh
HUSHFIRE_INSTANCE_CONFIG=/path/to/instance.toml pnpm --filter @hushfire/web build
```

That writes the site to `apps/web/dist`. Build it again after each change. Your web server has to pass `/api`, `/rooms` and `/health` on to Hushfire's, with
WebSockets, and answer any other address it doesn't know with `index.html`.

## Check it

- Look at the home page, a game and `/safety` in both themes, on a phone too.
- Paste a link to your site into a chat app and look at the preview.
- Send yourself a [test email](../../deploy/README.md#sending-email).
- Read `/safety` as a stranger would. It names you and says what's missing.
