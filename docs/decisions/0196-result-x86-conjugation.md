# 0196: Credit exact x86-64 complex conjugation

**2027-01-01 · Adopted**

On x86-64 `conj` and `conjf` preserve every real-component bit and flip
only the imaginary sign bit, even for zeros and NaN payloads. Join the
proved C entry to the actual component return path under H1 and the
native complex ABI. Do not assert anything about exceptional flags.

Arm's checked value relation allows the alternate NaN sign behavior
under FPCR.AH. Leave the existing Arm Kani verdict in place rather than
claim the x86-64 result there. Both targets refuse an unchanged imaginary
component at both the native entry and the bit helper, using a finite
operand as a witness. Run the native complex and Arm math fixtures.
