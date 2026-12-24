The GNU API returns a new allocation spelling PWD exactly, including a relative
spelling, when successful stat(PWD) and stat(".") yield the same device and
inode; otherwise it asks the native getcwd allocator for the physical result.
A failed stat may leave errno changed even when getcwd then succeeds. A failed
strdup on the validated logical branch returns ENOMEM; the fixture interposes
only that allocation boundary, then confirms recovery. The shared native stat
and getcwd implementations retain their own kernel/filesystem boundaries.
The test creates all symlinks, directories and the unlinked cwd within a new
private directory for each independent executable. Neither environment entries
nor filesystem namespace mutations racing these calls are promised atomic.
