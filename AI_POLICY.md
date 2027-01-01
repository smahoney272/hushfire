# AI usage policy

Hushfire welcomes contributions made with AI coding assistants (Claude, Gemini and others). This
policy keeps that safe and keeps the quality bar high.

## For people using AI tools

1. **You are accountable.** Everything you submit is yours. Read and understand every line, run
   the tests, and be able to explain the change in review. "The AI wrote it" is not an answer to
   a review comment.
2. **Disclose substantial AI help.** Tick the AI box in the pull request template and add a
   `Co-Authored-By:` trailer for the tool. Autocomplete-sized help doesn't need disclosing.
3. **Your sign-off is a human promise.** The DCO `Signed-off-by:` line certifies _your_ right to
   submit the change. Only add it after you've reviewed the change yourself.
4. **No third-party IP, ever.** Don't prompt an AI to reproduce or imitate another game's roles,
   text, art or setting, and check AI output for it. Models can regurgitate. See
   [CONTENT_POLICY.md](CONTENT_POLICY.md).
5. **Keep private things private.** Don't paste secrets, private player data, or other people's
   unpublished work into AI tools.
6. **Quality over volume.** Large, unfocused or unverified AI-generated pull requests and issues
   will be closed. One small, tested change is worth more than a large speculative one.
7. **AI-generated art and text in content packs** must be disclosed in the pack's `SOURCE.md`.
   Copyright in AI output is legally unsettled, so maintainers may decline it.

## For AI agents working in this repository

Agents must follow [AGENTS.md](AGENTS.md), which states the project's rules in a form written for
coding agents. [CLAUDE.md](CLAUDE.md) and [GEMINI.md](GEMINI.md) load it automatically for Claude
Code and Gemini CLI. Other tools should be pointed at `AGENTS.md`.

The rules are enforced the same way for people and agents: git hooks and CI check formatting,
lints, tests, licensing, commit messages and sign-off. An agent's work isn't done until those
checks pass.
