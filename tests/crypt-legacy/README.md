Static private legacy ABI only: fixed musl and the owned archive are compared
using the same independently linked C fixture object for each crypt variant.
Inputs are synthetic public strings only. No dispatcher, SDK API, new security
default, credential recovery, or cryptographic security property is introduced.
Pinned static/output hashes, actual exit and stderr, eventual EOF/row counts,
archive ownership and interpreter ELF locality are checked independently.
