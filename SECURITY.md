# Security

Clef reads mods from sources it cannot trust. It is a security bug if an ini makes it panic, hang, or use far more memory
than its limits allow.

A mod near the limits can take many seconds, and one past them gives `Refused::TooLarge`. Neither is a bug.

Report it in private on GitHub: **Security**, then **Report a vulnerability**. Say what Clef did, with which commit, and
give the smallest ini that shows it. Do not attach another author's mod. Fixes are made on the latest commit of `main`.
