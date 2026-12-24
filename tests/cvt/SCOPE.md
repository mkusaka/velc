# Native legacy decimal output on Linux x86-64
These GNU declarations use velc's existing binary64 decimal renderer and
the same x87 floating-environment projection as its wide formatting route.
Decimal text is ASCII for all supported built-in locales. gcvt writes the
actual bounded result plus NUL to caller storage. ecvt and fcvt use a
shared, externally serialized static digit buffer; fcvt may also return
the pinned constant zero suffix. A caller must provide distinct writable
decimal-point/sign integers, and gcvt must provide sufficient storage.

The pinned finite capacity/precision boundaries are taken seriously:
ecvt's 16-digit result needs a 17th byte for NUL; a fixed-format zero at
precision zero can give pinned fcvt an uninitialized scan start; and
the pinned fixed-format temporary only has 1500 bytes. The comparison
driver excludes only these undefined reference paths and nonfinite
ecvt/fcvt, verifying each admissibility condition before calling.
The candidate bounds all scans, gives 16 digits real space, accepts
the precision-zero zero branch and higher finite fixed lengths safely,
and rejects nonfinite ecvt/fcvt with EINVAL, NULL and unchanged out fields.
No similarity is asserted for those undefined cases, and their candidate
tests never execute the reference. gcvt admits canonical nonfinite text.

A binary64 value needs at most 309 integer digits and 1074 decimal
fraction digits. A %g precision beyond 1400 cannot affect rounding,
notation or the result after trailing zeros are removed. The exact float
formatting machine/code composition is not wholly proved here; checked
pieces include the precision decisions, bounded emitted decimal scan,
signed exponent and digit projections, and fixed zero/integer prefixes.
