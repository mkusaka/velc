# Borrowed FILE buffer

For internal consumers following musl stdio_ext, the borrowed pointer is valid
only while the caller controls exclusive FILE access (normally flockfile) and
until the next mutation or close. It spans pending pushback and cached input
as one contiguous window. Pushed bytes prepend in the buffer's reserved
8-byte prefix/read segment, without moving unread bytes or allocating;
unbuffered streams expose the actual embedded pushback range. A null return
leaves the caller's size output unchanged; __freadptrinc advances both sources
without I/O or changing EOF/error flags. Oversize increments are ignored
rather than exceeding the buffer (invalid in the musl borrow contract).

The machine-checked range and cursor arithmetic do not prove caller pointer
lifetimes, allocator correctness, concurrent close, or codec effects. Any
mixed byte/wide operations outside the documented stdio_ext borrow contract
remain unsupported. The UTF-8 fixture consumes only complete characters with
the borrowed byte cursor. __freadahead remains the existing native API.
