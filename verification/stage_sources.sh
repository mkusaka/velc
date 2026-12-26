#!/usr/bin/env bash
# A mutation is applied only to this fresh scratch closure. Preserve the
# original hierarchy, so cross-crate #[path] modules resolve to copied
# sources, not live project files or an ancestor of a temporary directory.
stage_verifier_sources() {
    local scratch=$1 unit=$2 crate link
    local -a closure=("$unit")
    [[ $unit =~ ^[a-z0-9_]+$ ]] || return 2
    case "$unit" in
        rt) closure+=(thread) ;;
        dup) closure+=(path) ;;
        thread_meta) closure+=(lock) ;;
        wintparse) closure+=(intparse) ;;
        ffi) closure+=(mem string ctype sort integer path math fnmatch mb) ;;
    esac
    mkdir -- "$scratch" || return
    for crate in "${closure[@]}"; do
        mkdir -p -- "$scratch/crates/velc-$crate/src" || return
        cp -a -- "$ROOT/crates/velc-$crate/src/." "$scratch/crates/velc-$crate/src/" || return
    done
    link=$(find "$scratch" -type l -print -quit) || return
    if [[ -n $link ]]; then
        printf 'refusing symlink in mutation scratch closure: %s\n' "$link" >&2
        return 2
    fi
    printf '%s/crates/velc-%s/src\n' "$scratch" "$unit"
}
