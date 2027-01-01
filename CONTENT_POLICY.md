# Content and intellectual property policy

Hushfire is an engine for _any_ social deduction game. That only works if the project itself is
legally clean, so this policy decides what game content may live in this repository.

## Mechanics versus expression

Game **mechanics** (night phases, nominations, voting, hidden roles, "a role that learns one
true and one false fact") are generally not protected by copyright. The **expression** of a
game is: role names, flavor and ability text, character art, icons, rulebook wording, setting
and lore. So are **trademarks** (game titles and logos).

Hushfire implements mechanics generically. Content is what gives them names, words and art.

## What may be added to this repository

### 1. Official content (`content/official/`)

- Written originally for Hushfire and licensed CC BY 4.0.
- The conformance packs in `content/conformance/` are official content too. They exist to test
  the engine, so instances don't offer them by default, but the same rules apply.
- Inspired by the genre is fine. A recognizable reskin of a specific existing game is not: no
  role sets that map one-to-one onto another game's roles, no paraphrased ability text, no
  imitated names, art or setting.
- Folk games with no single owner (for example Mafia and Werewolf) can be implemented, with
  original wording.

### 2. Third-party content (`content/third-party/<pack>/`)

Allowed **only when all of the following hold**:

1. **The license permits redistribution and adaptation**, and is compatible with how Hushfire is
   distributed. Accepted by default: CC0, CC BY, CC BY-SA, and other OSI- or
   Creative-Commons-approved licenses that allow commercial use. Anything else, including
   explicit written permission from the rights holder, needs maintainer approval in the pull
   request.
2. **Provenance is recorded** in the pack's `SOURCE.md`: the original title, author or
   publisher, source URL, license (as an SPDX identifier, where one exists) and a link to the
   license or permission. If permission was granted privately, a maintainer keeps the evidence.
3. **The license is declared to REUSE**, with an annotation in `REUSE.toml` or a `.license`
   sidecar file, so that `reuse lint` passes.
4. **Trademarks are used only to say what the content is** ("compatible with _X_"), never to
   imply endorsement.

**Not accepted in this repository:** content under non-commercial (NC) or no-derivatives (ND)
licenses, content with no clear license, and content from games whose owners have not licensed
it, including Blood on the Clocktower and Town of Salem. If a rights holder later publishes an
open license or grants permission, that content can be added under rule 2.

## Content on running instances

Instance operators and their users may load content packs that are not in this repository.
Responsibility for that content lies with whoever runs the instance, not with the Hushfire
project. Hushfire will provide tooling to help, such as pack licensing metadata, reporting and
takedown. Its design is tracked in the design doc.

## AI-generated content

AI tools must not be used to reproduce or imitate another game's protected expression. AI
assistance with original content must be disclosed in the pull request. See
[AI_POLICY.md](AI_POLICY.md).

## Takedown requests

If you believe content in this repository infringes your rights, open a confidential report
through [GitHub's private vulnerability reporting](SECURITY.md) and mark it "Content / IP". We
will respond promptly and remove content while the report is reviewed when appropriate.

_This policy is not legal advice. When in doubt, leave it out and ask in an issue first._
