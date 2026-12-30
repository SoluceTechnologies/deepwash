# Installing Deepwash

| Way | Version |
|---|---|
| [Archives of the releases page](README.md#archives), for Linux, macOS and Windows | 2.0 beta |
| [Cargo, from the repository](README.md#from-source) | 2.0 beta |
| Homebrew, apt, crates.io | 1.4, until 2.0.0 is out |

The two versions do not remove the same things: read the [migration guide](docs-public/migration-2.0.md) before you change from one to the other.

## 1.4

### Homebrew (macOS)

    brew install solucetechnologies/deepwash/deepwash

### apt (Debian, Ubuntu)

    curl -fsSL https://solucetechnologies.github.io/deepwash/deepwash-archive-keyring.gpg \
      | sudo tee /usr/share/keyrings/deepwash.gpg >/dev/null
    echo "deb [arch=amd64,arm64 signed-by=/usr/share/keyrings/deepwash.gpg] https://solucetechnologies.github.io/deepwash stable main" \
      | sudo tee /etc/apt/sources.list.d/deepwash.list
    sudo apt update && sudo apt install deepwash

### Cargo

    cargo install deepwash

### By hand

Download the `.deb` (amd64, arm64) or the `.tar.gz` (Linux, macOS) of your system from the [latest release](https://github.com/SoluceTechnologies/deepwash/releases/latest).

## What the repository publishes

| When | Workflow | Result |
|---|---|---|
| A tag `2.0.0-beta.N` on the branch `v2` | `beta.yml` | A draft of a pre-release with six archives, `SHA256SUMS` and a build attestation. The owner publishes it by hand |
| A pull request merged into `main` | `release.yml` | A release, crates.io, apt and Homebrew |

Each archive of a beta holds the program, its licence, the licences of the libraries inside it, the README and the completion scripts. The Linux programs are static, so they run on any distribution. The macOS ones are built for macOS 13 or newer, and the Windows ones need no other library.
