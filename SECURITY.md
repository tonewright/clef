# Security

Clef reads mods from sources it cannot trust. It is a security bug if an ini makes it panic, hang, or use far more memory
than its limits allow.

A mod near the limits can take many seconds, and one past them gives `Refused::TooLarge`. Neither is a bug.

Use **Security → Report a vulnerability** on GitHub to report problems privately.
If the button is unavailable, follow
[Tonewright’s reporting instructions](https://github.com/tonewright/.github/blob/main/SECURITY.md) to request a private contact.

Say what Clef did, with which commit, and give the smallest ini that shows it. Do not attach another
author's mod. Fixes are made on the latest commit of `main`.
