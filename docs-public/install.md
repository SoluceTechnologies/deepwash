# Install

## macOS

```bash
brew install solucetechnologies/deepwash/deepwash
```

## Debian and Ubuntu

```bash
curl -fsSL https://solucetechnologies.github.io/deepwash/deepwash-archive-keyring.gpg \
  | sudo tee /usr/share/keyrings/deepwash.gpg >/dev/null
echo "deb [arch=amd64,arm64 signed-by=/usr/share/keyrings/deepwash.gpg] https://solucetechnologies.github.io/deepwash stable main" \
  | sudo tee /etc/apt/sources.list.d/deepwash.list
sudo apt update && sudo apt install deepwash
```

## Cargo

You need [Rust](https://www.rust-lang.org/tools/install) 1.90 or newer and a C compiler.

```bash
cargo install --locked deepwash
```

## Archives

The [releases page](https://github.com/SoluceTechnologies/deepwash/releases/latest) has an archive for Linux, macOS and Windows, each for `x86_64` (Intel, AMD) and `arm64` (Apple silicon, ARM).

On Linux and macOS:

```bash
version=2.0.0
name=deepwash-$version-linux-x86_64   # or linux-arm64, macos-arm64, macos-x86_64
page=https://github.com/SoluceTechnologies/deepwash/releases/download/$version

curl -fLO "$page/$name.tar.gz" -fLO "$page/SHA256SUMS"
shasum -a 256 --check --ignore-missing SHA256SUMS
tar -xzf "$name.tar.gz"
mkdir -p ~/.local/bin && cp "$name/deepwash" ~/.local/bin/
```

The check must answer `OK`. If your system has no `shasum`, use `sha256sum` without `-a 256`. `~/.local/bin` has to be in your `PATH`.

On Windows, in PowerShell:

```powershell
$version = "2.0.0"
$name = "deepwash-$version-windows-x86_64"   # or arm64
$page = "https://github.com/SoluceTechnologies/deepwash/releases/download/$version"

Invoke-WebRequest "$page/$name.zip" -OutFile "$name.zip"
Invoke-WebRequest "$page/SHA256SUMS" -OutFile SHA256SUMS
(Select-String -SimpleMatch "$name.zip" SHA256SUMS).Line.Split(" ")[0] -eq (Get-FileHash "$name.zip").Hash
Expand-Archive "$name.zip" -DestinationPath .
```

The check must answer `True`. Then move `deepwash.exe` to a folder of your `PATH`.

- The Linux programs are static and run on any distribution. The macOS ones need macOS 13 or newer.
- The programs are not signed with a paid certificate. macOS blocks one that was downloaded with a browser until you allow it in the privacy and security settings. Windows may warn too.
- To check that an archive was built by this repository, use the [GitHub program](https://cli.github.com): `gh attestation verify "$name.tar.gz" --repo SoluceTechnologies/deepwash`.

## Updating

```bash
deepwash update
```

It says which version is installed and where it came from, whether a new one exists, and how to get it: `sudo apt-get update && sudo apt-get install --only-upgrade deepwash`, `brew upgrade deepwash`, `cargo install`, or the page with the archives. **It changes nothing and never replaces the program**, because a package manager may upgrade more than Deepwash.

- No other command asks, and neither does the interface. Deepwash never looks for a new version by itself.
- GitHub sees the address of your network and the word `deepwash`, nothing else. The question goes through the `curl` of your system, and `HTTPS_PROXY`, `ALL_PROXY` and `NO_PROXY` are honoured.
- The page of a version can be there before its archives. While it holds only source code, the version is not ready, so wait.
- Without an answer, it says why, and the exit code is 4. In a script, read `update.is_newer` with `--json`.

## Completion

Each archive has a folder `completions` for bash, zsh, fish, PowerShell and elvish. The program prints them too:

```bash
mkdir -p ~/.local/share/bash-completion/completions ~/.config/fish/completions
deepwash completion bash > ~/.local/share/bash-completion/completions/deepwash
deepwash completion fish > ~/.config/fish/completions/deepwash.fish
```
