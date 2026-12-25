# Contributing

`devbox run test` (or `npm run ci`) builds, tests both languages and checks formatting and lints, as CI does.
`devbox run browser` shows the interface on made-up data in a browser.

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org): the next version and the release
notes come from them. **The notes are published where anyone can read them.**

## Releasing

Once, before the first release:

1. Create a **public** repository, `danielfoord/signal-desk-releases`, with a README so that it has a commit. Installed
   apps download updates from it, because this repository is private.
2. Create a fine-grained GitHub token for that repository only, with read and write access to **Contents**, and save it
   here as the Actions secret `RELEASES_TOKEN`.
3. Run `devbox run update-key`, then commit `src-tauri/tauri.conf.json`. **Keep the key and its password safe, off
   this computer too.** Without them no installed app can be updated.

Then run `devbox run release`, or **Run workflow** on the Release action. If it says the password is wrong, run
`devbox run update-password`.
