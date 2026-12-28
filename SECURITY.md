# Security

Please do not open an issue for a security problem. [Report it privately](https://github.com/budsft/avarx/security/advisories/new) instead. Say what somebody could do with it, and how to try it out.

Fixes go into the newest version. There are none for older ones, because an update keeps all data.

## What counts

Avarx holds accounts, tokens and private pages, and its texts steer AIs. So these matter most:

- getting in without an account or an invitation, coming back after being removed, or doing more than a role or token allows
- reading a page that is marked as sensitive without the right to
- an AI changing what other AIs are told: rules, skills, routines, or the text of a task that a person has written
- code in a piece of the Vardrobe that gets out of its frame
- a password or token in the log

What an owner can do to their own Avarx is not a problem, and neither is a server that somebody has opened to the internet without HTTPS.

## Running it safely

Avarx only listens on your own machine until you change that. For other devices, use HTTPS; `.env.example` shows how. Give each AI a token of its own, so that you can take it back, and only let one read sensitive pages if it needs to.
