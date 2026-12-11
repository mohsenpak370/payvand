#!/usr/bin/env bash
# Upgrade the program with a binary the cluster accepts, and a CLI that accepts it.
#
# Why this exists: devnet moved to Agave 4.5. The pinned CLI 3.1.10 builds SBPFv0
# by default and its verifier refuses the SBPFv3 ELF the cluster wants, so a plain
# `solana program deploy` fails with
#
#   ELF error: Detected sbpf_version required by the executable which are not enabled
#
# Two changes make it work: build with `--arch v3` and platform-tools v1.57 (the
# toolchain 3.1.10 uses by default cannot compile v3), and send the upgrade with a
# CLI whose version matches the cluster (it knows the v3 ELF).
#
# The matching CLI is unpacked into a cache directory, not installed: the pinned
# toolchain stays as it is, so `cargo test` and CI behave exactly as before.
#
# Usage: bash scripts/deploy-program.sh [--cluster <url>]
#   CLUSTER=https://api.devnet.solana.com by default.
#   AGAVE_TOOLS=v1.57 overrides the platform-tools version.
set -euo pipefail

PROGRAM_ID="4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J"
PROGRAM_KEYPAIR="target/deploy/payvand-keypair.json"
UPGRADE_AUTHORITY="${UPGRADE_AUTHORITY:-$HOME/.config/solana/id.json}"
TOOLS_VERSION="${AGAVE_TOOLS:-v1.57}"
ARCH_TARGET="v3"

CLUSTER="https://api.devnet.solana.com"
while [ "$#" -gt 0 ]; do
  case "$1" in
    --cluster) CLUSTER="$2"; shift 2 ;;
    *) echo "unknown argument: $1 (use --cluster <url>)" >&2; exit 2 ;;
  esac
done

cd "$(dirname "$0")/.."

if [ ! -f "$PROGRAM_KEYPAIR" ]; then
  echo "$PROGRAM_KEYPAIR is missing; without it this wallet cannot upgrade $PROGRAM_ID" >&2
  exit 1
fi

# The cluster's own version decides which CLI must send the upgrade.
cluster_version="$(solana cluster-version --url "$CLUSTER" | head -1 | tr -d '[:space:]')"
if [ -z "$cluster_version" ]; then
  echo "could not read the cluster version from $CLUSTER" >&2
  exit 1
fi
echo "cluster $CLUSTER runs Agave $cluster_version"

case "$(uname -s)" in
  Darwin) os_part="apple-darwin" ;;
  Linux) os_part="unknown-linux-gnu" ;;
  *) echo "unsupported OS: $(uname -s)" >&2; exit 1 ;;
esac
case "$(uname -m)" in
  arm64 | aarch64) arch_part="aarch64" ;;
  x86_64 | amd64) arch_part="x86_64" ;;
  *) echo "unsupported architecture: $(uname -m)" >&2; exit 1 ;;
esac

cli_dir="${XDG_CACHE_HOME:-$HOME/.cache}/payvand/agave-$cluster_version"
cli="$cli_dir/solana-release/bin/solana"
# A cluster can report a version with no published release: devnet ran 4.5.0
# while Anza published only v4.5.0-rc.1, so the exact tag 404s. A cached CLI of
# the same minor version speaks the same protocol, so it sends the upgrade too.
if [ ! -x "$cli" ]; then
  for candidate in "$(dirname "$cli_dir")"/agave-"$cluster_version"-*/solana-release/bin/solana; do
    [ -x "$candidate" ] || continue
    got="$("$candidate" --version | awk '{print $2}')"
    case "$got" in
      "$cluster_version" | "$cluster_version"-*)
        echo "no release asset for Agave $cluster_version; using the cached $got CLI"
        cli="$candidate"
        break
        ;;
    esac
  done
fi
if [ ! -x "$cli" ]; then
  echo "downloading the Agave $cluster_version CLI into $cli_dir"
  mkdir -p "$cli_dir"
  url="https://release.anza.xyz/v$cluster_version/solana-release-$arch_part-$os_part.tar.bz2"
  if ! curl -sSfL "$url" -o "$cli_dir/release.tar.bz2"; then
    rm -f "$cli_dir/release.tar.bz2"
    echo "$url is not published, and no cached CLI matches Agave $cluster_version; cannot deploy" >&2
    exit 1
  fi
  tar -xjf "$cli_dir/release.tar.bz2" -C "$cli_dir"
  rm -f "$cli_dir/release.tar.bz2"
fi
echo "deploying with $("$cli" --version)"

# The cluster takes SBPFv3 now, and this toolchain is the one that can build it.
echo "building $ARCH_TARGET with platform-tools $TOOLS_VERSION"
cargo build-sbf --arch "$ARCH_TARGET" --tools-version "$TOOLS_VERSION" \
  --manifest-path programs/payvand/Cargo.toml

so_bytes="$(wc -c < target/deploy/payvand.so | tr -d '[:space:]')"
data_bytes="$("$cli" program show "$PROGRAM_ID" --url "$CLUSTER" \
  | awk '/Data Length/ {print $3}')"
if [ -z "$data_bytes" ]; then
  echo "could not read the program's data length; is it deployed at $PROGRAM_ID?" >&2
  exit 1
fi
if [ "$so_bytes" -gt "$data_bytes" ]; then
  need=$((so_bytes - data_bytes))
  # The loader refuses an extension below 10240 bytes, so always ask for more
  # than the gap.
  add=$((need + 16384))
  echo "program data is $data_bytes bytes and the new build is $so_bytes: extending by $add"
  "$cli" program extend "$PROGRAM_ID" "$add" --url "$CLUSTER"
fi

"$cli" program deploy target/deploy/payvand.so \
  --program-id "$PROGRAM_KEYPAIR" \
  --upgrade-authority "$UPGRADE_AUTHORITY" \
  --url "$CLUSTER"

# Leave `target/deploy/payvand.so` as the SBPFv0 build the test harness runs: the
# suite executes this same file inside solana-program-test, which cannot run v3.
echo "rebuilding the SBPFv0 artifact the test suite runs"
cargo build-sbf --arch v0 --manifest-path programs/payvand/Cargo.toml

echo
"$cli" program show "$PROGRAM_ID" --url "$CLUSTER" | grep -E "Last Deployed|Data Length"
echo "next: task idl:upload (the IDL lives in its own account and does not deploy with the program)"
