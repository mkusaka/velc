//! English C-locale responses measured with a statically linked, pinned
//! x86-64 musl v1.2.6 strerror oracle. All table entries include their nul.
const MESSAGES: [&[u8]; super::UNTRANSLATED_COUNT] = [
    b"No error information\0",                     // 0
    b"Operation not permitted\0",                  // 1
    b"No such file or directory\0",                // 2
    b"No such process\0",                          // 3
    b"Interrupted system call\0",                  // 4
    b"I/O error\0",                                // 5
    b"No such device or address\0",                // 6
    b"Argument list too long\0",                   // 7
    b"Exec format error\0",                        // 8
    b"Bad file descriptor\0",                      // 9
    b"No child process\0",                         // 10
    b"Resource temporarily unavailable\0",         // 11
    b"Out of memory\0",                            // 12
    b"Permission denied\0",                        // 13
    b"Bad address\0",                              // 14
    b"Block device required\0",                    // 15
    b"Resource busy\0",                            // 16
    b"File exists\0",                              // 17
    b"Cross-device link\0",                        // 18
    b"No such device\0",                           // 19
    b"Not a directory\0",                          // 20
    b"Is a directory\0",                           // 21
    b"Invalid argument\0",                         // 22
    b"Too many open files in system\0",            // 23
    b"No file descriptors available\0",            // 24
    b"Not a tty\0",                                // 25
    b"Text file busy\0",                           // 26
    b"File too large\0",                           // 27
    b"No space left on device\0",                  // 28
    b"Invalid seek\0",                             // 29
    b"Read-only file system\0",                    // 30
    b"Too many links\0",                           // 31
    b"Broken pipe\0",                              // 32
    b"Domain error\0",                             // 33
    b"Result not representable\0",                 // 34
    b"Resource deadlock would occur\0",            // 35
    b"Filename too long\0",                        // 36
    b"No locks available\0",                       // 37
    b"Function not implemented\0",                 // 38
    b"Directory not empty\0",                      // 39
    b"Symbolic link loop\0",                       // 40
    b"No error information\0",                     // 41
    b"No message of desired type\0",               // 42
    b"Identifier removed\0",                       // 43
    b"No error information\0",                     // 44
    b"No error information\0",                     // 45
    b"No error information\0",                     // 46
    b"No error information\0",                     // 47
    b"No error information\0",                     // 48
    b"No error information\0",                     // 49
    b"No error information\0",                     // 50
    b"No error information\0",                     // 51
    b"No error information\0",                     // 52
    b"No error information\0",                     // 53
    b"No error information\0",                     // 54
    b"No error information\0",                     // 55
    b"No error information\0",                     // 56
    b"No error information\0",                     // 57
    b"No error information\0",                     // 58
    b"No error information\0",                     // 59
    b"Device not a stream\0",                      // 60
    b"No data available\0",                        // 61
    b"Device timeout\0",                           // 62
    b"Out of streams resources\0",                 // 63
    b"No error information\0",                     // 64
    b"No error information\0",                     // 65
    b"No error information\0",                     // 66
    b"Link has been severed\0",                    // 67
    b"No error information\0",                     // 68
    b"No error information\0",                     // 69
    b"No error information\0",                     // 70
    b"Protocol error\0",                           // 71
    b"Multihop attempted\0",                       // 72
    b"No error information\0",                     // 73
    b"Bad message\0",                              // 74
    b"Value too large for data type\0",            // 75
    b"No error information\0",                     // 76
    b"File descriptor in bad state\0",             // 77
    b"No error information\0",                     // 78
    b"No error information\0",                     // 79
    b"No error information\0",                     // 80
    b"No error information\0",                     // 81
    b"No error information\0",                     // 82
    b"No error information\0",                     // 83
    b"Illegal byte sequence\0",                    // 84
    b"No error information\0",                     // 85
    b"No error information\0",                     // 86
    b"No error information\0",                     // 87
    b"Not a socket\0",                             // 88
    b"Destination address required\0",             // 89
    b"Message too large\0",                        // 90
    b"Protocol wrong type for socket\0",           // 91
    b"Protocol not available\0",                   // 92
    b"Protocol not supported\0",                   // 93
    b"Socket type not supported\0",                // 94
    b"Not supported\0",                            // 95
    b"Protocol family not supported\0",            // 96
    b"Address family not supported by protocol\0", // 97
    b"Address in use\0",                           // 98
    b"Address not available\0",                    // 99
    b"Network is down\0",                          // 100
    b"Network unreachable\0",                      // 101
    b"Connection reset by network\0",              // 102
    b"Connection aborted\0",                       // 103
    b"Connection reset by peer\0",                 // 104
    b"No buffer space available\0",                // 105
    b"Socket is connected\0",                      // 106
    b"Socket not connected\0",                     // 107
    b"Cannot send after socket shutdown\0",        // 108
    b"No error information\0",                     // 109
    b"Operation timed out\0",                      // 110
    b"Connection refused\0",                       // 111
    b"Host is down\0",                             // 112
    b"Host is unreachable\0",                      // 113
    b"Operation already in progress\0",            // 114
    b"Operation in progress\0",                    // 115
    b"Stale file handle\0",                        // 116
    b"Data consistency error\0",                   // 117
    b"No error information\0",                     // 118
    b"Resource not available\0",                   // 119
    b"No error information\0",                     // 120
    b"Remote I/O error\0",                         // 121
    b"Quota exceeded\0",                           // 122
    b"No medium found\0",                          // 123
    b"Wrong medium type\0",                        // 124
    b"Operation canceled\0",                       // 125
    b"Required key not available\0",               // 126
    b"Key has expired\0",                          // 127
    b"Key has been revoked\0",                     // 128
    b"Key was rejected by service\0",              // 129
    b"Previous owner died\0",                      // 130
    b"State not recoverable\0",                    // 131
];

// The holes share message zero. Only the packed bytes and offsets are linked.
const fn entry(i: usize) -> &'static [u8] {
    match MESSAGES[i] {
        b"No error information\0" if i != 0 => b"",
        text => text,
    }
}
const BYTES: usize = {
    let (mut i, mut size) = (0, 0);
    while i < MESSAGES.len() {
        size += entry(i).len();
        i += 1;
    }
    size
};
struct Catalog {
    offsets: [u16; MESSAGES.len()],
    bytes: [u8; BYTES],
}
static C_TEXT: Catalog = {
    assert!(BYTES <= u16::MAX as usize);
    let mut table = Catalog {
        offsets: [0; MESSAGES.len()],
        bytes: [0; BYTES],
    };
    let (mut i, mut at) = (0, 0);
    while i < MESSAGES.len() {
        let text = entry(i);
        if !text.is_empty() {
            assert!(text[text.len() - 1] == 0);
            table.offsets[i] = at as u16;
            let mut j = 0;
            while j < text.len() {
                table.bytes[at] = text[j];
                at += 1;
                j += 1;
            }
        }
        i += 1;
    }
    table
};

#[inline(always)]
pub(super) fn pointer(index: usize) -> *const u8 {
    let offset = C_TEXT.offsets[index];
    C_TEXT.bytes.as_ptr().wrapping_add(offset as usize)
}
