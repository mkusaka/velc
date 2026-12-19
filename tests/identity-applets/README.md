# Synthetic-only static BusyBox identity applets

Run tests/identity-applets/check.py with --core pointing to a built velc
target/velc, --musl to the pinned musl prefix, --checkout to cached pinned
BusyBox 1.37.0 and --profile tests/apps/busybox-wide-profile.json.
Only id and whoami run; the original 115-app member set is paired unchanged.
The separately linked launcher input supplies synthetic credentials and
route-only opens of private generated fixture files. It never supplies fake
account results: the loader-free native lookup functions remain the actual
musl and velc archive owners. NSCD is intentionally disabled for this test.
After preopening the fixture files the process denies raw identity queries,
opens, network, exec and identity changes. This is nine paired static rows
of synthetic-only evidence, not unrestricted OS identity/NSS coverage and
not a dynamic-libraries claim. Never run the unwrapped arms for these cases.
