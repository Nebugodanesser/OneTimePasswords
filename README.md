<div align="center">

<img src="assets/icons/scalable/apps/io.github.nebugodanesser.OneTimePasswords.svg" width="112" alt="OneTimePasswords icon">

# OneTimePasswords

**A minimal two-factor authenticator for GNOME.**

Add an account name and a Base32 secret, and get a fresh six-digit code every 30 seconds. Built with Rust, GTK 4, and libadwaita.

[![Rust](https://img.shields.io/badge/Rust-1.85%2B-b7410e?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![GTK](https://img.shields.io/badge/GTK-4.6%2B-4a86cf?logo=gtk&logoColor=white)](https://gtk.org)
[![libadwaita](https://img.shields.io/badge/libadwaita-1.1%2B-9141ac)](https://gnome.pages.gitlab.gnome.org/libadwaita/)
[![License](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

</div>

<p align="center">
  <img src="screenshots/main-light.png" width="49%" alt="OneTimePasswords in the light theme">
  <img src="screenshots/main-dark.png" width="49%" alt="OneTimePasswords in the dark theme">
</p>

## Features

- **TOTP codes** — time-based one-time passwords with SHA-1, six digits, and a 30-second period.
- **Automatic refresh** — codes update on their own; the ring shows how long the current code is still valid.
- **One-click copy** — copy the current code to the clipboard from any account card.
- **Simple account management** — add an account with a name and a Base32 secret, and delete it when it is no longer needed.
- **Light and dark themes** — follow the system or force either theme.
- **Six languages** — English, Russian, Simplified Chinese, Spanish, French, and German. The app follows the system language and falls back to English.
- **Private by default** — accounts stay on your computer in a hidden folder with restrictive permissions.
- **QR code import** — scan a QR code from an image file or the clipboard to add accounts from `otpauth://` codes or Google Authenticator exports.
- **Small and focused** — no cloud account, no background service, no network access.

## Requirements

OneTimePasswords is supported on Debian 12, Debian 13, Ubuntu 22.04, Ubuntu 24.04,
Ubuntu 26.04, and Fedora 45.

### Runtime

| Dependency | Why it is needed |
| --- | --- |
| **GTK 4.6+** | The user interface. |
| **libadwaita 1.1+** | GNOME widgets, header bars, preferences, and color schemes. |

### Build

- Rust **1.85** or newer (the project uses the 2024 edition)
- Cargo
- `pkg-config` and a C compiler
- GTK 4 development headers
- libadwaita development headers

### Debian / Ubuntu

```bash
sudo apt update
sudo apt install -y \
  build-essential pkg-config \
  libgtk-4-dev libadwaita-1-dev
```

> Ubuntu 22.04 ships GTK 4.6 and libadwaita 1.1, which is the minimum supported
> by this project. The same instructions apply to Debian 12/13 and Ubuntu
> 22.04/24.04/26.04.

### Fedora

Fedora 45 ships GTK 4.24 and libadwaita 1.10, which are newer than the minimum
versions required by this project.

```bash
sudo dnf install gcc pkg-config gtk4-devel libadwaita-devel cargo rust
```

### Arch Linux

```bash
sudo pacman -S base-devel pkgconf gtk4 libadwaita
```

## Build and run

```bash
git clone https://github.com/Nebugodanesser/OneTimePasswords.git
cd OneTimePasswords
cargo build --release
./target/release/one-time-passwords
```

Or use the Makefile:

```bash
make          # release build
make run      # build and launch
make test     # run unit tests
```

## Install

```bash
make
sudo make install
```

This installs:

- `one-time-passwords` into `/usr/local/bin`
- the desktop entry into `/usr/local/share/applications`
- AppStream metadata into `/usr/local/share/metainfo`
- the scalable icon into `/usr/local/share/icons/hicolor/scalable/apps`
- the bundled translations into `/usr/local/share/one-time-passwords/locales`

Use `PREFIX=/usr` to install into `/usr`, or `DESTDIR=...` for staging:

```bash
sudo make install PREFIX=/usr
make install DESTDIR="$PWD/pkgroot" PREFIX=/usr
```

Uninstall with:

```bash
sudo make uninstall
```

## Usage

1. Press **+** in the header bar, or choose **Add account** from the main menu.
2. Enter a name, such as `GitHub`, and the Base32 secret from the service where you enabled two-factor authentication, such as `L6M2Q6LTRO5YVJIR`. Spaces, hyphens, and padding in the secret are ignored.
3. Press **Add**. A card appears with the current code, a countdown ring, and a copy button.
4. Click the copy button to put the current code on the clipboard. The code refreshes automatically when the period ends.
5. Open the card menu to delete an account. You will be asked to confirm.

### Import from QR code

Choose **Main menu → Import from QR code…** (or press <kbd>Ctrl</kbd>+<kbd>I</kbd>)
and either:

- **Choose image…** — select a screenshot or image file containing a QR code;
- **Paste from clipboard** — paste a screenshot from the clipboard.

The app reads standard `otpauth://totp/...` QR codes and Google Authenticator
migration QR codes (`otpauth-migration://offline?data=...`), which can contain
several accounts at once. Only accounts that use SHA-1, six digits, and a
30-second period are imported; unsupported entries are skipped and reported in
the notification. Existing accounts with the same name and secret are not
duplicated. After a successful import the dialog closes.

### Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| <kbd>Ctrl</kbd>+<kbd>N</kbd> | Add an account |
| <kbd>Ctrl</kbd>+<kbd>I</kbd> | Import from QR code |
| <kbd>Ctrl</kbd>+<kbd>,</kbd> | Open settings |
| <kbd>Ctrl</kbd>+<kbd>Q</kbd> | Quit |

## Storage

Accounts and settings are stored in a hidden folder in your home directory:

```
~/.one-time-passwords/
├── accounts.toml
├── settings.toml
└── locales/            # optional translation overrides
```

The folder is created with `0700` permissions and files are written with `0600`
permissions, so only your user can read them. Use **Main menu → Open data folder**
to open the folder in your file manager.

Example `accounts.toml`:

```toml
[[accounts]]
name = "GitHub"
secret = "L6M2Q6LTRO5YVJIR"
```

Example `settings.toml`:

```toml
appearance = "system"   # system | light | dark
language = "system"     # system | en | ru | zh_CN | es | fr | de
```

### Importing from QR codes

The importer reads QR codes from image files (PNG, JPEG, WebP, BMP, GIF) and
from images or text on the clipboard. Besides standard `otpauth://` codes, it
understands the protobuf payload inside Google Authenticator's
`otpauth-migration://offline?data=...` export URI, so accounts can be moved
from Google Authenticator by scanning its export QR code.

> **Keep your secrets safe.** Secrets are stored in plain text in the data
> folder. Anyone who can read them can generate your codes. Keep your account
> secure and avoid sharing QR code screenshots or exports.

## Themes, language, and settings

OneTimePasswords follows the system theme and language by default. Both can be
changed in **Main menu → Settings**:

- **Appearance** — System default, Light, or Dark.
- **Language** — System language, English, Русский, 简体中文, Español, Français, or Deutsch.

Language detection checks `LANGUAGE`, `LC_ALL`, `LC_MESSAGES`, and `LANG`. Anything
other than the six supported languages falls back to English.

### Custom translations

The built-in strings live in `locales/en.toml`, `locales/ru.toml`,
`locales/zh_CN.toml`, `locales/es.toml`, `locales/fr.toml`, and
`locales/de.toml`. At runtime, the app also looks for overrides in:

```
/usr/share/one-time-passwords/locales/<lang>.toml
/usr/local/share/one-time-passwords/locales/<lang>.toml
~/.one-time-passwords/locales/<lang>.toml
```

To fix a string or add a local variation, copy the relevant file there and edit
it. Missing keys fall back to the bundled English text.

## How it works

OneTimePasswords implements TOTP according to [RFC 6238](https://www.rfc-editor.org/rfc/rfc6238)
with SHA-1, six digits, and a 30-second period. The current Unix time is divided
by 30 to get the counter, which is signed with HMAC-SHA1 using the Base32-decoded
secret. The result is truncated dynamically and reduced modulo one million to
produce the six-digit code.

The SHA-1 and HMAC-SHA1 routines are implemented in the project itself, so there
is no external crypto library to install. QR images are decoded locally with
`rqrr` and the Google Authenticator migration payload is parsed without a
protobuf runtime. The unit tests cover the SHA-1 and HMAC-SHA1 test vectors, the
HOTP examples from RFC 4226, the TOTP examples from RFC 6238, Base32 validation,
QR decoding, `otpauth://` and Google Authenticator migration parsing, and
storage and translation round-trips.

The app does not use the network. Codes are generated locally from the secret
you provide.

## Packaging

A Debian package can be built with [`cargo-deb`](https://github.com/kornelski/cargo-deb):

```bash
cargo install cargo-deb
make deb
```

The desktop file, AppStream metadata, icon, and translations are installed by
`make install` and are also listed in `[package.metadata.deb]` in `Cargo.toml`.

A Fedora RPM can be built from the spec in `packaging/fedora`:

```bash
sudo dnf install rpm-build gcc pkg-config gtk4-devel libadwaita-devel cargo rust
./packaging/fedora/build-rpm.sh
```

The resulting binary and source packages are written to `target/rpm/RPMS` and
`target/rpm/SRPMS`. Install the noarch/x86_64 package with:

```bash
sudo dnf install target/rpm/RPMS/x86_64/one-time-passwords-2.0.0-1.fc45.x86_64.rpm
```

## Publishing

The AppStream metadata and clone URL point at
<https://github.com/Nebugodanesser/OneTimePasswords>. The application ID is
`io.github.nebugodanesser.OneTimePasswords`; if you fork the project, update it
consistently in the source, resources, desktop file, metainfo, icon path,
Makefile, and Debian metadata.

Before publishing a release, run:

```bash
cargo test
desktop-file-validate data/io.github.nebugodanesser.OneTimePasswords.desktop
appstreamcli validate data/io.github.nebugodanesser.OneTimePasswords.metainfo.xml
```

## Contributing

Issues and pull requests are welcome. Before sending a change:

```bash
cargo fmt
cargo test
cargo build --release
```

Please keep the interface minimal, test both themes, and make sure all bundled
translation keys stay in sync.

## License

OneTimePasswords is released under the [MIT License](LICENSE).
