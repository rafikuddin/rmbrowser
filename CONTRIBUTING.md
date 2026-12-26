# Contributing to RM Browser

Thank you for helping.

## Report a problem

Open an [issue](https://github.com/rafikuddin/rmbrowser/issues) and say:

- your device and system (for example Windows 11, or Android 15 on a Xiaomi phone),
- what you did, what you expected and what happened,
- a screenshot, if it helps. Remove private information first.

For security problems, follow [SECURITY.md](SECURITY.md) instead.

## Send a change

1. For anything large, open an issue first so the idea can be discussed.
2. Fork the repository and make a branch.
3. Run `cargo test` in the main folder, and again in `android-rust/rust` if you changed the phone app.
4. Open a pull request that says what changed and how you tried it.

Never add passwords, signing keys or other secrets to the repository.

How the code is laid out and how to build it: [developer notes](DEVELOPMENT.md).

Your contributions are shared under the project's [Apache License 2.0](LICENSE).
