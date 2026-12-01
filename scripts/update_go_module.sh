#!/usr/bin/env bash
set -euo pipefail

build_archive() {
    local platform=$1

    cargo build --locked --release \
        --manifest-path bindings/go/native/Cargo.toml \
        --target-dir target
    mv target/release/libgenius_bench_go.a "libgenius_bench_go_$platform.a"
}

package_module() {
    local module_path=${MODULE_PATH:?MODULE_PATH is required}
    local bundle=${RUNNER_TEMP:?RUNNER_TEMP is required}/go.bundle
    local release_tag=${RELEASE_TAG:-}
    local output=${GITHUB_OUTPUT:?GITHUB_OUTPUT is required}
    local version object

    version=$(python3 scripts/release_version.py)
    object=$(bash scripts/package_go_module.sh "$module_path" "$version" "$bundle" "$release_tag")
    printf 'version=%s\nobject=%s\n' "$version" "$object" >>"$output"
}

fetch_module() {
    local bundle=$1 ref=$2 expected_object=$3
    local actual_object

    git fetch --no-tags -- "$bundle" "+$ref:$ref"
    actual_object=$(git rev-parse --verify "$ref^{commit}")
    if [[ "$actual_object" != "$expected_object" ]]; then
        printf 'Bundled module resolves to %s; expected tested commit %s\n' \
            "$actual_object" "$expected_object" >&2
        exit 1
    fi
}

install_module() {
    local module_path=$1 version=$2 bundle=$3 expected_object=$4
    local ref="refs/tags/$module_path/$version"

    fetch_module "$bundle" "$ref" "$expected_object"
    python3 bindings/go/verify_module.py "$version" --repository "$PWD"
}

publish_module() {
    local module_path=$1 version=$2 bundle=$3 expected_object=$4
    local ref="refs/tags/$module_path/$version"

    fetch_module "$bundle" "$ref" "$expected_object"
    git push origin "$expected_object:$ref"
}

update_packaged_module() {
    local operation=$1
    local module_path=${MODULE_PATH:?MODULE_PATH is required}
    local version=${VERSION:?VERSION is required}
    local bundle=${RUNNER_TEMP:?RUNNER_TEMP is required}/go.bundle
    local object=${MODULE_OBJECT:?MODULE_OBJECT is required}
    "${operation}_module" "$module_path" "$version" "$bundle" "$object"
}

update_module() {
    case "$1" in
        archive) build_archive "${PLATFORM:?PLATFORM is required}" ;;
        package) package_module ;;
        install | publish) update_packaged_module "$1" ;;
        *)
            printf 'Unknown Go module operation: %s\n' "$1" >&2
            exit 2
            ;;
    esac
}

main() {
    if [[ $# -ne 1 ]]; then
        printf 'Usage: update_go_module.sh archive|package|install|publish\n' >&2
        exit 2
    fi
    update_module "$1"
}

main "$@"
