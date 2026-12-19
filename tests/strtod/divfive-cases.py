#!/usr/bin/env python3
# A decimal field with negative scale and a known residue modulo 5.
# Exact cases reduce to small odd significands times a power of two.
for e in (128, 129, 140, 1024, 1025, 1036, 1041):
    for odd in (1, 3, 7, 2**24-1, 2**53-1):
        for places in (1, 2, 7, 19):
            for delta in (0, 1, 2, 3, 4):
                whole = odd << e
                print(f'    "{whole}.{delta:0{places}d}",')
