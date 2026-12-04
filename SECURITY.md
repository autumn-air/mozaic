# Security

If you find a security problem in Mozaic, report it privately so it can be fixed before it is public.

1. Open the repository's **Security** tab on GitHub.
2. Choose **Report a vulnerability**. This is GitHub's private vulnerability reporting: only you and the maintainer can see it.
3. Say what you found, how to reproduce it, and which version (the commit you built from) it affects.

Please don't open a public issue or pull request for a vulnerability, and don't post it anywhere else until it has been fixed.

Mozaic runs extensions in a sandbox and runs shells and Claude on your Mac, so problems that let an extension escape its permissions, read or change what it wasn't given, or run something you didn't ask for are the ones to report this way.
