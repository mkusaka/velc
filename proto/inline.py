#!/usr/bin/env python3
"""inline.py TREE: a copy of the crates in which short entries take the whole function into themselves."""
import pathlib
import shutil
import sys

HERE = pathlib.Path(__file__).resolve().parent
tree = pathlib.Path(sys.argv[1])
shutil.rmtree(tree, ignore_errors=True)
shutil.copytree(HERE / "crates", tree / "crates")
for path, names in (("velc-mutex/src/lib.rs", ("__pthread_mutex_lock", "__pthread_mutex_unlock", "__pthread_mutex_trylock")),
                    ("velc-tsd/src/lib.rs", ("__velc_tsd_get", "pthread_setspecific")), ("velc-thread/src/lib.rs", ("__velc_self",)),
                    ("velc-sync/src/lib.rs", ("__pthread_once", "pthread_spin_lock", "pthread_spin_unlock"))):
    file = tree / "crates" / path
    text = file.read_text()
    for name in names:
        for start in (f"pub unsafe fn {name}(", f"pub fn {name}("):
            text = text.replace(start, "#[inline(always)]\n" + start)
    file.write_text(text)
