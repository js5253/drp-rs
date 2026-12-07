# drp-rs - Discord Rich Presence

Discord Rich Presence is a tool that lets you update your Discord playing status
to whatever is playing on your computer. Linux and Windows support are both
offered. Binaries aren't available at the moment, but they will eventually be.

## Project Support

| OS            | Supported?                    |
| ------------- | ----------------------------- |
| Linux         | yes                           |
| Windows       | yes                           |
| YouTube Music | yes(Firefox/Chrome extension) |

## Architecture & Project Structure

The bulk of the app is contained in the main.rs file, but metadata providers are
separated into their respective files. Linux support is offered through
mpris_parser.rs, while the Windows support is at windows.rs crate. A small
webserver with Axum is offered in case you want to use the extension (found in
the "extension" directory.) This project largely uses Tokio to handle
concurrency, along with a bevy of other features (cancellation tokens,
spawn_local, etc)


## Planned features

This project is considered finished save for a few things: CI/CD, adding tests,
improving the UI. If anybody wants to add more websites (currently it has
support for YouTube Music) they are welcome.
