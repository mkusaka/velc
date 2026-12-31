module
public import RegexCount.Types
@[expose] public section
open Aeneas Aeneas.Std

-- Charon has erased the shared reference. Option::copied preserves the
-- variant and the pointee's value; it does not invoke a Clone implementation.
def core.option.OptionShared0T.copied {T : Type _} (_ : core.marker.Copy T) :
    Option T → Result (Option T) := .ok
