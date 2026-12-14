# Security

If you find a security problem in Mozaic, report it privately so it can be fixed before it is public.

1. Open the repository's **Security** tab on GitHub.
2. Choose **Report a vulnerability**. This is GitHub's private vulnerability reporting: only you and the maintainer can see it.
3. Say what you found, how to reproduce it, and which version (the commit you built from) it affects.

Please don't open a public issue or pull request for a vulnerability, and don't post it anywhere else until it has been fixed.

Extensions are reviewed, not sandboxed. An extension runs with your rights: it can read and write your files and run programs, and Mozaic doesn't stop it. Mozaic also runs shells and your agent on your Mac. What this means, what reaches your agent from outside, and what is protected today is in the [threat model](docs/threat-model.md). Where your data lives and how to remove it is in [your data](docs/your-data.md).

Problems that let a page, a file, a program's output, or an extension do something to your Mac or your agent that this page doesn't say it can do are the ones to report this way.
