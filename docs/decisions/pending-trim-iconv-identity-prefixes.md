# Try omitting the identity prefixes from iconv codepages

**2027-01-02 · Trial in progress**

Replace the 30 by 256 fixed-width slab with one suffix per legacy page.
The omitted leading bytes map to themselves, as they do in musl. Keep
reverse lookup's identity preference, first-match order and replacement
byte. Do not touch any multibyte table or cursor, error and overlap rule.

Regeneration from the pinned musl 1.2.6 source gave 6,904 bytes of suffix
values instead of 15,360, before descriptors. The reconstruction check
matched all 7,680 original entries; all other tables and aliases stayed
identical. A reference model compared reverse selection over 26,070 cases
and rejected a late prefix boundary in every page. The model does not
check executing Rust. Test its actual bounds and wrong prefix boundary,
full-page conversion and paired speed in both native layouts before
adoption. This introduces no trusted body.
