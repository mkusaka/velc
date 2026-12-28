# What the units have and need

Two tables say where everything goes; [structure.md](../../structure.md) explains them, and
`tools/structure/map.py check` compares them with the source and the objects in every full check.

| File | One line for each |
|---|---|
| `crates.tsv` | crate: its layer, whether it is there already, the folders that it has now and that some units still include, what it may use, the order of its modules, what it holds |
| `assignment.tsv` | unit, shared folder, and file, function or static that goes elsewhere: crate, layer, step, module, reason |

The others are an inventory of the 139 units before the first move, at the commit that changed them last. Nothing checks them, and
nothing reads them; they are the evidence for the decision.

| File | One line for each |
|---|---|
| `units.tsv` | unit: its names, the files that it includes, calls, names of the malloc family, shared state, assembly, lines |
| `edges.tsv` | name that a unit takes from another one, and file that it includes with `#[path]` |
| `cycles.tsv` | set of units that need each other |
| `sizes.tsv` | crate, as it would be if all parts moved as they were |

`tools/structure/map.py` makes them from the output of `map.py objects DIR` on both machines. Calls, names and
shared state are those of the objects of each target. Included files, declarations, assembly and lines are
those of the source.

* 121 units are for both targets, 17 only for x86-64 and one (`quad`) only for AArch64.
* AArch64 has 394 pairs of units with a call and x86-64 has 430. `how` in `edges.tsv` says whether
  the source declares the name, only assembly or a macro has it, or the compiler calls it. The last
  are the copies and comparisons of memory in `core`; they are no edge in `cycles.tsv`.
* The most called units are `runtime`, `core`, `allocator`, `stdio` and `thread`.
* 21 units call `malloc` or another public name of its family. Eight call the hidden names
  (`__velc_malloc`), which a program cannot replace.
* 41 units have shared state, 88 have `global_asm!`.
* `arch`, `caller`, `contract`, `gate`, `lock`, `math`, `string` and six more crates are no units: their
  files are compiled again in each unit that includes them.

## Cycles

`fewest edges` is the smallest number of edges without which the set has no cycle. The column before
it shows as many cycles that share no edge, so fewer do not suffice. The edges in the last column are
one such choice; often the other direction would do as well.

* Calls alone make five sets: `clone`, `scan`, `signal`, `spawn` and `stdio`; `thread`, `wait` and
  `thread_sync_extra`; `dirfd` and `procfd`; `netdb` and `resolver`; and on x86-64 `hypot80` and
  `x87round`. Six edges break all of them.
* With the included files the second set has twelve units, because `core` and `mb`, and `runtime` and
  `thread`, include files of each other or call back, and `crypt` with the three hash units is a new
  set. Eleven edges break all of them; the six above are among them.

## What the tables do not show

* Calls through a pointer that one unit gives to another, such as `__velc_dl_register`.
* The members of `core` and of other units with several sources: a unit is one object.
* Names that only a test or a program uses.
* A name that is defined and used by nobody, for instance `__velc_tsd_slots` in `runtime`.
