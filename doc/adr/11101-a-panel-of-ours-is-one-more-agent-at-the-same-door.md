# 11101 — A panel of ours is one more agent at the same door

Status: accepted (`doc/questions/A2948`); agents, after the smaller plan; Anthropic is asked before point 4 is shipped. Session 3463, at the owner's word of 2026-12-28. Stands on 10987 and 11100.

## Context

The owner, 2026-12-28: *wouldn't it make sense to provide both? the Api stays the same, it's just that we run the loop in our program if wanted*. The study's
first proposal had been that none be built in, because the text leaves the machine and the readers of other products complain of assistants that push themselves
forward [R-slow, R-why in `doc/products/selling-features-sources.md`]. Both reasons still shape what follows.

**What the makers allow**, read on 2026-12-28; it changes and is read again before each is built:

| way | read | state |
|---|---|---|
| a model on this machine (Ollama, LM Studio) | not read; named in the owner's note | nothing leaves the machine |
| OpenRouter | openrouter.ai/docs/guides/overview/auth/oauth | sign-in by the browser with a local address and no secret of ours. A limit on spending can be suggested by us and changed by the person |
| a key of the person's own | not read | the maker's ordinary way |
| a ChatGPT plan | developers.openai.com/cookbook/articles/sign-in-with-chatgpt | open to open-source programs that run locally, for Plus and Pro. Its example stands on OpenAI's own kit for JavaScript; whether it goes without is not said |
| a Claude plan by our own loop | code.claude.com/docs/en/legal-and-compliance and `/agent-sdk/overview` | **not allowed**: programs of others may not route requests through a person's plan. A key is the way |
| the person's own `claude -p`, started by us | the same two pages | **not said**: a person may sign in to the unmodified program with their plan; a program that starts it is not mentioned |

## Decision

1. **A panel, optional and off.** It is not there until the person sets it up in *Settings*, costs nothing at the start, and opens only when asked for. No
   summary by itself, no button on the page.
2. **No shortcut.** It speaks to the document through the door of 10987 and suggests as 11100 says, with the same list of commands. So whoever uses the panel
   tries the door that outside agents stand at.
3. **Two engines behind one panel.** *Our loop*: send, receive, carry out what is asked at the door, again until done, stopped by one press. *An agent the person has
   installed*, such as `claude -p`: that program runs the loop, we start it unmodified, join it to the door and show what it writes. It is started with nothing but
   our door: for Claude Code that is `--mcp-config` with `--strict-mcp-config` and `--tools ""`, options read in the help of version 2.1.339 and **not yet tried**.
4. **We never see such a program's sign-in.** And **Anthropic is asked before it is shipped for plans**; until the answer, the panel offers Claude by key, and
   who has a plan starts Claude Code themselves and joins it by 10987.
5. **The order**: a model on this machine and services that speak OpenAI's way, by key or OpenRouter, with one adapter; then an installed agent; then
   Anthropic's own interface by key; then the ChatGPT plan.
6. **Before the first sending** the panel says what goes where, once for each service and again when it changes. While it works it shows how much has gone. A model on
   this machine is looked for only when the person presses *Look*.
7. **Keys and tokens** lie in the system's own store (Keychain, Windows' credential store, the Secret Service). Where there is none they are kept until the window closes, and the
   panel says so. Never in a settings file, a log or a report.
8. A company can fix it off, or fix which services (ADR 10988).

**By system.** The panel stands where the side panel is, on the other side of the page. Each window needs its own.

**Beneath the window.** The loop and the sending are the host's, which already sends what a person allowed; the confined worker gets no network. The answer of a
service is untrusted: bounded, parsed with typed errors, shown as text, and its reader has a fuzz target in the round that builds it.

**Scope.** `CLAUDE.md` principle 3 names TLS *for a transmission a person allowed*; this is one. No new exception is asked for. An asynchronous
runtime is not needed for one conversation.

**Size.** About eleven rounds, estimated: the loop and the first adapter two, the panel in Qt and GTK three, in Windows two, keys one, an installed agent one, Anthropic's key and the
ChatGPT plan two.

**Answered** (`doc/questions/A2948`). Anthropic is asked about point 4 before it is shipped, by the owner or with their leave.

## Not chosen

- *A model of our own on the machine*: gigabytes, and answers we would answer for.
- *Driving the makers' web pages*: their terms and their guards are against it.
- *A server of ours in between*: it would hold everybody's documents and keys.
- *Reading the sign-in that another program stored*: it is not ours, and Anthropic forbids it by name.
