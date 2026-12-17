#!/bin/sh
# Install the VEYR toolchain on Linux x86_64.
#
# One-line install:
#   curl -fsSL https://raw.githubusercontent.com/Veyr-Programming-Languange/veyr/main/scripts/install.sh | sh
#
# The installer downloads the latest published release when one is available.
# If no release is published yet, it builds the toolchain from source.

set -eu

REPO="Veyr-Programming-Languange/veyr"
DEFAULT_PREFIX="${HOME:-}/.local"
ASSET_NAME="veyr-linux-x86_64.tar.gz"

prefix="${VEYR_PREFIX:-}"
version="${VEYR_VERSION:-}"
from_source="${VEYR_FROM_SOURCE:-0}"
release_base="${VEYR_INSTALL_BASE:-https://github.com/${REPO}/releases/download}"
api_url="${VEYR_API_URL:-https://api.github.com/repos/${REPO}/releases/latest}"
tmp=""

usage() {
    cat <<'EOF'
Install the VEYR toolchain on Linux x86_64.

Usage:
  install.sh [--version <tag>] [--prefix <dir>] [--from-source]

Options:
  --version <tag>   Install a specific release tag (for example v0.1.0)
  --prefix <dir>    Install under <dir>/bin and <dir>/lib/veyr
                    (default: $HOME/.local)
  --from-source     Build from source instead of downloading a release
  -h, --help        Show this help

Environment:
  VEYR_VERSION       Same as --version
  VEYR_PREFIX        Same as --prefix
  VEYR_FROM_SOURCE   Set to 1 to build from source
EOF
}

say() {
    printf '%s\n' "$*"
}

fail() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

cleanup() {
    if [ -n "$tmp" ] && [ -d "$tmp" ]; then
        rm -rf "$tmp"
    fi
}

trap cleanup EXIT
trap 'exit 1' HUP INT TERM

while [ $# -gt 0 ]; do
    case "$1" in
        --version)
            [ $# -ge 2 ] || fail "option --version needs a tag"
            version="$2"
            shift 2
            ;;
        --version=*)
            version=${1#--version=}
            shift
            ;;
        --prefix)
            [ $# -ge 2 ] || fail "option --prefix needs a directory"
            prefix="$2"
            shift 2
            ;;
        --prefix=*)
            prefix=${1#--prefix=}
            shift
            ;;
        --from-source)
            from_source=1
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            fail "unknown option \`$1' (try --help)"
            ;;
    esac
done

if [ -z "$prefix" ]; then
    [ -n "${HOME:-}" ] || fail "HOME is not set; pass --prefix <dir>"
    prefix="$DEFAULT_PREFIX"
fi

os=$(uname -s 2>/dev/null || printf unknown)
arch=$(uname -m 2>/dev/null || printf unknown)

case "$os" in
    Linux)
        ;;
    Darwin)
        fail "VEYR 0.1.0 requires Linux x86_64 and does not run natively on macOS yet. See https://github.com/${REPO}/blob/main/docs/selfhost-spec.md"
        ;;
    MINGW*|MSYS*|CYGWIN*)
        fail "VEYR 0.1.0 requires Linux x86_64 and has no Windows .exe yet. Use WSL and run this installer inside Linux."
        ;;
    *)
        fail "unsupported operating system \`$os'; VEYR 0.1.0 requires Linux x86_64"
        ;;
esac

case "$arch" in
    x86_64|amd64)
        ;;
    *)
        fail "unsupported architecture \`$arch'; VEYR 0.1.0 requires Linux x86_64"
        ;;
esac

if command -v curl >/dev/null 2>&1; then
    fetch_text() { curl -fsSL "$1"; }
    fetch_file() { curl -fsSL --retry 2 -o "$2" "$1"; }
elif command -v wget >/dev/null 2>&1; then
    fetch_text() { wget -qO- "$1"; }
    fetch_file() { wget -q -O "$2" "$1"; }
else
    fail "curl or wget is required to download VEYR"
fi

command -v tar >/dev/null 2>&1 || fail "tar is required to unpack VEYR"

tmp=$(mktemp -d "${TMPDIR:-/tmp}/veyr-install.XXXXXX") || fail "could not create a temporary directory"

verify_sha256() {
    file=$1
    checksum_file=$2
    expected=$(awk 'NR == 1 { print $1 }' "$checksum_file")
    case "$expected" in
        ''|*[!0-9a-fA-F]*)
            fail "invalid checksum file for $(basename "$file")"
            ;;
    esac

    if command -v sha256sum >/dev/null 2>&1; then
        actual=$(sha256sum "$file" | awk '{ print $1 }')
    elif command -v shasum >/dev/null 2>&1; then
        actual=$(shasum -a 256 "$file" | awk '{ print $1 }')
    elif command -v openssl >/dev/null 2>&1; then
        actual=$(openssl dgst -sha256 "$file" | awk '{ print $NF }')
    else
        say "warning: no SHA-256 tool found; skipping checksum verification"
        return 0
    fi

    expected=$(printf '%s' "$expected" | tr 'A-F' 'a-f')
    actual=$(printf '%s' "$actual" | tr 'A-F' 'a-f')
    [ "$expected" = "$actual" ] || fail "SHA-256 mismatch for $(basename "$file")"
}

install_file() {
    src=$1
    dest=$2
    mode=$3
    dest_dir=$(dirname "$dest")
    mkdir -p "$dest_dir" || fail "cannot create $dest_dir"
    staged="${dest}.tmp.$$"
    if ! cp "$src" "$staged" || ! chmod "$mode" "$staged"; then
        rm -f "$staged"
        fail "cannot install $dest"
    fi
    mv -f "$staged" "$dest" || fail "cannot install $dest"
}

install_from_tree() {
    source_tree=$1
    bin_source="$source_tree/bin/veyr"
    runtime_source="$source_tree/lib/veyr/runtime.veyr"
    [ -f "$bin_source" ] || fail "toolchain package is missing bin/veyr"
    [ -f "$runtime_source" ] || fail "toolchain package is missing lib/veyr/runtime.veyr"

    install_file "$bin_source" "$prefix/bin/veyr" 755
    install_file "$runtime_source" "$prefix/lib/veyr/runtime.veyr" 644
}

tag=""
installed_from="source"
release_dir="$tmp/release"
source_dir="$tmp/build-src"
built="0"

if [ "$from_source" != "1" ]; then
    if [ -n "$version" ]; then
        case "$version" in
            v*) tag="$version" ;;
            *) tag="v$version" ;;
        esac
    else
        api_json=$(fetch_text "$api_url" 2>/dev/null || true)
        tag=$(printf '%s\n' "$api_json" | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)
    fi

    if [ -n "$tag" ]; then
        asset_url="${release_base}/${tag}/${ASSET_NAME}"
        checksum_url="${asset_url}.sha256"
        mkdir -p "$release_dir"
        if fetch_file "$asset_url" "$tmp/$ASSET_NAME" 2>/dev/null; then
            fetch_file "$checksum_url" "$tmp/$ASSET_NAME.sha256" 2>/dev/null \
                || fail "could not download checksum for $ASSET_NAME"
            verify_sha256 "$tmp/$ASSET_NAME" "$tmp/$ASSET_NAME.sha256"
            tar -xzf "$tmp/$ASSET_NAME" -C "$release_dir" \
                || fail "could not unpack $ASSET_NAME"
            [ -f "$release_dir/bin/veyr" ] || fail "release package is missing bin/veyr"
            [ -f "$release_dir/lib/veyr/runtime.veyr" ] || fail "release package is missing lib/veyr/runtime.veyr"
            install_from_tree "$release_dir"
            installed_from="release $tag"
            built="1"
        elif [ -z "$version" ]; then
            say "No published release found; building from source instead."
        else
            fail "could not download release asset $tag/$ASSET_NAME"
        fi
    else
        say "No published release found; building from source instead."
    fi
fi

if [ "$built" != "1" ]; then
    command -v git >/dev/null 2>&1 || fail "building from source needs git, Rust/Cargo, and a C compiler"
    command -v cargo >/dev/null 2>&1 || fail "building from source needs Rust/Cargo (install it from https://rustup.rs)"
    if [ -n "${VEYR_CC:-}" ]; then
        command -v "$VEYR_CC" >/dev/null 2>&1 || fail "VEYR_CC set to \`$VEYR_CC' but it was not found"
    else
        command -v cc >/dev/null 2>&1 || fail "building from source needs a C compiler available as \`cc' (or set VEYR_CC)"
    fi

    if [ -n "$tag" ]; then
        archive_url="https://github.com/${REPO}/archive/refs/tags/${tag}.tar.gz"
    else
        archive_url="https://github.com/${REPO}/archive/refs/heads/main.tar.gz"
    fi
    say "Downloading VEYR source..."
    fetch_file "$archive_url" "$tmp/source.tar.gz" || fail "could not download VEYR source from $archive_url"
    mkdir -p "$source_dir"
    tar -xzf "$tmp/source.tar.gz" -C "$source_dir" --strip-components=1 \
        || fail "could not unpack VEYR source"

    say "Building the self-hosted VEYR toolchain (this may take a few minutes)..."
    (cd "$source_dir" && sh scripts/bootstrap-selfhost.sh "$tmp/dist") \
        || fail "source build failed"
    install_from_tree "$tmp/dist"
fi

installed_version=$("$prefix/bin/veyr" version 2>&1) \
    || fail "installed veyr could not run; try building from source with --from-source"

bin_dir="$prefix/bin"
path_updated="0"
if [ "$prefix" = "$DEFAULT_PREFIX" ] && [ -n "${HOME:-}" ]; then
    case ":${PATH:-}:" in
        *":$bin_dir:"*)
            ;;
        *)
            profile_written="0"
            for profile in \
                "$HOME/.profile" \
                "$HOME/.bashrc" \
                "$HOME/.bash_profile" \
                "$HOME/.bash_login" \
                "$HOME/.zshrc" \
                "$HOME/.zprofile"; do
                [ -f "$profile" ] || continue
                if grep -Fq '# >>> veyr >>>' "$profile" 2>/dev/null; then
                    profile_written="1"
                elif {
                    printf '\n# >>> veyr >>>\n'
                    printf 'case ":$PATH:" in\n'
                    printf '  *":$HOME/.local/bin:"*) ;;\n'
                    printf '  *) export PATH="$HOME/.local/bin:$PATH" ;;\n'
                    printf 'esac\n'
                    printf '# <<< veyr <<<\n'
                } >> "$profile" 2>/dev/null; then
                    profile_written="1"
                fi
            done
            if [ "$profile_written" = "0" ] && [ ! -f "$HOME/.profile" ]; then
                {
                    printf '# >>> veyr >>>\n'
                    printf 'case ":$PATH:" in\n'
                    printf '  *":$HOME/.local/bin:"*) ;;\n'
                    printf '  *) export PATH="$HOME/.local/bin:$PATH" ;;\n'
                    printf 'esac\n'
                    printf '# <<< veyr <<<\n'
                } >> "$HOME/.profile" 2>/dev/null && profile_written="1"
            fi
            path_updated="$profile_written"
            ;;
    esac
fi

say "VEYR installed from $installed_from."
say "  command: $prefix/bin/veyr"
say "  runtime: $prefix/lib/veyr/runtime.veyr"
say "  version: $installed_version"

case ":${PATH:-}:" in
    *":$bin_dir:"*)
        say "Run: veyr version"
        ;;
    *)
        if [ "$path_updated" = "1" ]; then
            say "Added $bin_dir to your shell setup."
            say "Open a new terminal, or run: export PATH=\"$bin_dir:\$PATH\""
        else
            say "Add $bin_dir to your PATH:"
            say "  export PATH=\"$bin_dir:\$PATH\""
        fi
        ;;
esac
