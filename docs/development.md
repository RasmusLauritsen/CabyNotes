# Development

Use current stable Rust and GTK 4.10 or later. On Ubuntu 24.04, use the commands below to install dependencies and run the app or tests.

```sh
sudo apt install build-essential pkg-config libgtk-4-dev xvfb xauth dbus fonts-dejavu-core
cargo build --locked
cargo run --locked -- path/to/file.txt
GTK_A11Y=none GSK_RENDERER=cairo dbus-run-session -- xvfb-run -a cargo test --locked
```

On Arch, install `base-devel rust gtk4 xorg-server-xvfb xorg-xauth dbus ttf-dejavu` with Pacman. Run the same Cargo commands.

The test suite covers timestamp formatting, literal Unicode search, search direction and wrapping, replacement behavior, UTF-8 and line-ending round trips, and rejection of invalid input. A GTK integration test opens a real window and drives its actions, checks grouped Undo and Redo, saves a file, and checks that an external edit is reported without overwriting the file.

## Packages and releases

Run `scripts/build-deb` on Ubuntu 24.04 with `dpkg-dev` installed. Run `scripts/build-arch` from a committed checkout with Docker, or set `CONTAINER_RUNTIME=podman`. Both scripts write packages to `dist/`. The Arch helper builds the commit checked out at HEAD using the same PKGBUILD shipped with the source. When run directly, that PKGBUILD uses the matching GitHub release tag.

To release, update the version in `Cargo.toml`, `Cargo.lock`, and `packaging/arch/PKGBUILD`, then push a matching `v<version>` tag. GitHub Actions tests the tag, installs both packages in their target environments, and attaches the packages to the GitHub release.

## Dependency updates

Dependabot opens individual Cargo and GitHub Actions updates weekly. The dependency workflow enables GitHub auto-merge for recognized patch and minor updates after verifying that the `Tests and packages` rule is active. It reads Dependabot metadata from the base branch and leaves major and unclassified updates for manual review. The branch ruleset requires the Ubuntu and Arch CI jobs to pass through the combined `Tests and packages` check.
