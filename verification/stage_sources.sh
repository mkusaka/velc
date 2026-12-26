#!/usr/bin/env bash
# A mutation is applied only to this fresh scratch closure. Preserve the
# original hierarchy, so cross-crate #[path] modules resolve to copied
# sources, not live project files or an ancestor of a temporary directory.
stage_verifier_sources() {
    local scratch=$1 unit=$2 crate link next
    local -a queue=("$unit") found
    [[ $unit =~ ^[a-z0-9_]+$ ]] || return 2
    mkdir -- "$scratch" || return
    # The unit, the crates whose files it includes, and those they include.
    for ((next = 0; next < ${#queue[@]}; next++)); do
        crate=${queue[next]}
        if [[ -e $scratch/crates/velc-$crate ]]; then continue; fi
        mkdir -p -- "$scratch/crates/velc-$crate/src" || return
        cp -a -- "$ROOT/crates/velc-$crate/src/." "$scratch/crates/velc-$crate/src/" || return
        mapfile -t found < <(sed -nE 's@^[^/]*"\.\./\.\./velc-([a-z0-9_]+)/.*@\1@p' \
            "$scratch/crates/velc-$crate/src"/*.rs | sort -u)
        queue+=("${found[@]}")
    done
    link=$(find "$scratch" -type l -print -quit) || return
    if [[ -n $link ]]; then
        printf 'refusing symlink in mutation scratch closure: %s\n' "$link" >&2
        return 2
    fi
    printf '%s/crates/velc-%s/src\n' "$scratch" "$unit"
}
