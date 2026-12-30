#!/usr/bin/env bash
set -euo pipefail
shopt -s nullglob

usage() {
    printf '%s\n' \
        'Usage: verify_install.sh LANGUAGE VERSION [LOCAL_PACKAGE]' \
        '       verify_install.sh --local LANGUAGE ARTIFACT_DIRECTORY' \
        'Languages: rust, python, ruby' >&2
    exit 2
}

find_rust_package() {
    local version=$1 directory=$2
    local package="$directory/genius-bench-kernel-$version"
    if [[ ! -f "$package/Cargo.toml" ]]; then
        printf 'Packaged crate not found: %s\n' "$package" >&2
        exit 1
    fi
    printf '%s\n' "$package"
}

find_python_package() {
    local directory=$1
    local -a wheels=("$directory"/*.whl)
    if [[ ${#wheels[@]} -ne 1 ]]; then
        printf 'Expected one wheel in %s; found %s\n' \
            "$directory" "${#wheels[@]}" >&2
        exit 1
    fi
    printf '%s\n' "${wheels[0]}"
}

find_package() {
    local language=$1 version=$2 directory=$3
    case "$language" in
        rust) find_rust_package "$version" "$directory" ;;
        python) find_python_package "$directory" ;;
        ruby) printf '%s\n' "$directory" ;;
        *) usage ;;
    esac
}

verify_rust() {
    local repository=$1 version=$2 package=$3
    cargo init --quiet --bin --name kernel-consumer --vcs none
    cp "$repository/crates/genius-bench-kernel/examples/grade_response.rs" src/main.rs

    if [[ -n "$package" ]]; then
        cargo add --path "$package"
        cargo pkgid "genius-bench-kernel@$version" >/dev/null
    else
        cargo add "genius-bench-kernel@=$version"
    fi

    cargo run --quiet >scores
}

verify_python() {
    local repository=$1 version=$2 package=$3
    cp "$repository/bindings/python/examples/grade_response.py" .
    python3 -I -m venv environment

    local -a install=(
        environment/bin/python -I -m pip --isolated install --only-binary=:all:
    )
    if [[ -n "$package" ]]; then
        install+=(--no-index "$package")
    fi
    "${install[@]}" "genius-bench-kernel==$version"

    environment/bin/python -I grade_response.py >scores
}

cache_gems() {
    local package=$1
    local -a gems
    if [[ -d "$package" ]]; then
        gems=("$package"/*.gem)
    else
        gems=("$package")
    fi
    if [[ ${#gems[@]} -eq 0 ]]; then
        printf 'No gems found in %s\n' "$package" >&2
        exit 1
    fi
    mkdir -p vendor/cache
    cp "${gems[@]}" vendor/cache/
}

verify_ruby() {
    local repository=$1 version=$2 package=$3
    cp "$repository/bindings/ruby/examples/grade_response.rb" .
    export BUNDLE_GEMFILE="$PWD/Gemfile"
    export BUNDLE_PATH="$PWD/gems"
    printf 'source "https://rubygems.org"\ngem "genius-bench-kernel", "= %s"\n' \
        "$version" >Gemfile

    if [[ -n "$package" ]]; then
        cache_gems "$package"
        bundle install --local
    else
        bundle install
    fi

    bundle exec ruby -e '
        gem = Gem.loaded_specs.fetch("genius-bench-kernel")
        abort "Bundler selected the source gem" if gem.platform == Gem::Platform::RUBY
    '
    bundle exec ruby grade_response.rb >scores
}

check_package() {
    if [[ ! -e "$1" ]]; then
        printf 'Package not found: %s\n' "$1" >&2
        exit 1
    fi
}

check_version() {
    local language=$1 version=$2
    case "$language" in
        rust | python | ruby) ;;
        *) usage ;;
    esac
    [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || usage
}

verify_installation() (
    local repository=$1 language=$2 version=$3 package=$4 consumer
    check_version "$language" "$version"
    if [[ -n "$package" ]]; then
        check_package "$package"
        if [[ "$package" != /* ]]; then
            package="$PWD/$package"
        fi
    fi
    consumer=$(mktemp -d)
    trap 'rm -rf -- "$consumer"' EXIT
    cd "$consumer"

    "verify_$language" "$repository" "$version" "$package"
    printf '%s\n' 'correctness true' 'scope false' >expected
    diff -u expected scores
)

verify_local() {
    local repository=$1
    shift
    [[ $# -eq 2 ]] || usage
    local language=$1 directory=$2 tag version package
    tag=$(python3 "$repository/scripts/release_version.py")
    version=${tag#v}
    package=$(find_package "$language" "$version" "$directory")
    verify_installation "$repository" "$language" "$version" "$package"
}

verify_version() {
    local repository=$1
    shift
    case $# in
        2 | 3) ;;
        *) usage ;;
    esac
    verify_installation "$repository" "$1" "$2" "${3:-}"
}

main() {
    local repository
    repository=$(CDPATH='' cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
    if [[ ${1:-} == --local ]]; then
        shift
        verify_local "$repository" "$@"
    else
        verify_version "$repository" "$@"
    fi
}

main "$@"
