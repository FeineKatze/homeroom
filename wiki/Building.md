Get the code, then open the section for your system. Only Arch-based Linux and the
automatic builds (Ubuntu, Windows) are tried; if a step fails elsewhere, please open an
issue.

```sh
git clone https://github.com/FeineKatze/homeroom
cd homeroom
```

You need [Rust](https://rustup.rs) from rustup (the versions in most distributions are too
old) and [Node.js](https://nodejs.org) 20.19, 22.12 or newer. Check with `node --version`.

## Linux

Install the packages for your distribution:

<details>
<summary><b>Arch, CachyOS, EndeavourOS, Manjaro</b></summary>

```sh
sudo pacman -S --needed git rustup nodejs npm base-devel webkit2gtk-4.1 curl wget file \
  openssl appmenu-gtk-module libappindicator-gtk3 librsvg xdotool dbus
rustup default stable
```

</details>

<details>
<summary><b>Debian, Ubuntu, Linux Mint, Pop!_OS</b></summary>

```sh
sudo apt update
sudo apt install git build-essential curl wget file pkg-config libwebkit2gtk-4.1-dev \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev libdbus-1-dev patchelf
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

The Node.js of Ubuntu 24.04 and Mint 22 is too old; take it from
[nodejs.org](https://nodejs.org/en/download).

</details>

<details>
<summary><b>Fedora</b></summary>

```sh
sudo dnf install git curl wget file webkit2gtk4.1-devel openssl-devel dbus-devel \
  libappindicator-gtk3-devel librsvg2-devel libxdo-devel nodejs npm
sudo dnf group install c-development
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

</details>

<details>
<summary><b>openSUSE</b></summary>

```sh
sudo zypper in git curl wget file webkit2gtk3-devel libopenssl-devel dbus-1-devel \
  libappindicator3-1 librsvg-devel pkg-config nodejs npm
sudo zypper in -t pattern devel_basis
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

</details>

Then build:

```sh
scripts/build-all.sh linux       # the programs, in out/linux/
```

For a `.deb` and an `.AppImage` instead:

```sh
npm ci --prefix app && npm ci --prefix ui
cd app && npm run tauri build -- --bundles deb,appimage
```

## Windows

<details>
<summary><b>On Windows itself</b></summary>

In PowerShell, install the tools, then open a new window:

```powershell
winget install --id Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install --id Rustlang.Rustup
winget install --id OpenJS.NodeJS.LTS
winget install --id Git.Git
```

Windows 10 and 11 already have the WebView2 runtime. Then, in the folder with the code:

```powershell
cargo build --release --locked -p homeroom-cli
npm ci --prefix app
npm ci --prefix ui
cd app
npm run tauri build -- --bundles nsis
```

The installer is in `target\release\bundle\nsis\`.

</details>

<details>
<summary><b>From Linux (cross-compiled, shown for Arch)</b></summary>

```sh
sudo pacman -S --needed rustup mingw-w64-gcc
rustup default stable
rustup target add x86_64-pc-windows-gnu
scripts/build-all.sh windows     # in out/windows/
```

Copy `homeroom.exe` **and `WebView2Loader.dll`** to the Windows machine.

</details>

## Android

<details>
<summary><b>The APK (shown for Arch)</b></summary>

1. Tools:
   ```sh
   sudo pacman -S --needed rustup jdk17-openjdk
   rustup default stable
   rustup target add aarch64-linux-android
   ```
2. In Android Studio → SDK Manager, install **Android SDK Platform 37**,
   **NDK (Side by side)**, **SDK Command-line Tools** and **Platform-Tools**.
3. Build and install:
   ```sh
   scripts/build-all.sh android   # in out/android/
   adb install -r out/android/homeroom*.apk
   ```

Without a key of your own this makes a debug APK. For a release APK:
[android-release.md](https://github.com/FeineKatze/homeroom/blob/main/docs/android-release.md).

</details>

## Tests

```sh
scripts/build-all.sh test linux
```

More for developers:
[development.md](https://github.com/FeineKatze/homeroom/blob/main/docs/development.md).
