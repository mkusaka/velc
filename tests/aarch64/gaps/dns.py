#!/usr/bin/env python3
"""Loopback DNS fixture. Answers a fixed zone over UDP and TCP and logs the
questions it receives. usage: dns.py LOG ADDRESS..."""
import contextlib
import ipaddress
import socket
import struct
import sys
import threading

A, CNAME, PTR, TXT, AAAA = 1, 5, 12, 16, 28


def name(text):
    return b"".join(bytes([len(p)]) + p for p in text.encode("latin1").split(b".") if p) + b"\0"


def rr(kind, data, ttl=60):
    return b"\xc0\x0c" + struct.pack(">HHIH", kind, 1, ttl, len(data)) + data


def ip(text):
    return ipaddress.ip_address(text).packed


def v4(*items):
    return [(A, ip(i)) for i in items]


def v6(*items):
    return [(AAAA, ip(i)) for i in items]


ZONE = {
    "plain.test": v4("10.1.0.1") + v6("2001:db8::11"),
    "multi.test": v4("10.1.0.1", "10.1.0.2", "10.1.0.3") + v6("2001:db8::11", "2001:db8::12"),
    "alias.test": [(CNAME, name("target.test"))] + v4("10.1.0.9") + v6("2001:db8::99"),
    "chain.test": [(CNAME, name("one.test")), (CNAME, name("two.test"))] + v4("10.1.0.8"),
    "badchars.test": [(CNAME, name("bad*name.test"))] + v4("10.1.0.7"),
    "only6.test": v6("2001:db8::66"),
    "only4.test": v4("10.1.0.44"),
    "mapped.test": v4("10.1.0.45") + v6("::ffff:10.1.0.46"),
    "order.test": v4("10.1.0.1", "127.0.0.5", "203.0.113.9", "169.254.3.3")
    + v6("2002::1", "fc00::5", "::1", "2001::5", "2001:db8::11", "fe80::7", "fec0::1", "ff05::2"),
    "many.test": v4(*(f"10.2.0.{i}" for i in range(1, 80))),
    "big.test": v4(*(f"10.3.{i // 250}.{i % 250 + 1}" for i in range(600)))
    + [(TXT, b"\xc8" + b"t" * 200)] * 30,
    "-dash.test": v4("10.1.0.20"),
    "under_score.test": v4("10.1.0.21"),
    "searchonly.dom.test": v4("10.1.0.30"),
    "sub.dom.test": v4("10.1.0.31"),
    "abs.other": v4("10.1.0.32"),
    "nodata.test": [(TXT, b"\x01x")],
    "1.0.0.10.in-addr.arpa": [(PTR, name("ten.test"))],
    "2.0.0.10.in-addr.arpa": [(PTR, name("a.test")), (PTR, name("b.test"))],
    "105.0.99.10.in-addr.arpa": [(PTR, name("digits.test"))],
    str(ipaddress.ip_address("2001:db8::1").reverse_pointer): [(PTR, name("six.test"))],
}
CODES = {"servfail.test": 2, "refused.test": 5, "formerr.test": 1}
failures = {}


def answer(query, tcp, log):
    labels, at = [], 12
    while at < len(query) and query[at]:
        labels.append(query[at + 1:at + 1 + query[at]])
        at += 1 + query[at]
    if len(query) < 17:
        log(f"malformed {len(query)}")
        return None
    text = b".".join(labels).decode("latin1")
    kind = struct.unpack(">H", query[at + 1:at + 3])[0]
    question = query[12:at + 5]
    log(f"{'tcp' if tcp else 'udp'} {text} type {kind} flags {query[2]:02x}{query[3]:02x} rest {query[4:12].hex()} extra {len(query) - at - 5}")
    head = lambda flags, n: query[:2] + struct.pack(">HHHHH", flags, 1, n, 0, 0) + question
    if text == "silent.test":
        return None
    if text == "lost.test":
        # Answer only a retry.
        key = (kind, log.side)
        failures[key] = failures.get(key, 0) + 1
        return None if failures[key] % 2 else head(0x8180, 1) + rr(A, ip("10.1.0.50"))
    if text == "short.test":
        return query[:2] + b"\x81\x80\0\1"
    if text == "garbage.test":
        return head(0x8180, 3) + rr(kind, ZONE["plain.test"][0][1])[:11]
    if text == "wrongid.test":
        good = head(0x8180, 1) + rr(kind, ip("10.1.0.60" if kind == A else "2001:db8::60"))
        return [bytes([good[0] ^ 1]) + good[1:], good]
    if text in CODES:
        return head(0x8180 | CODES[text], 0)
    if text not in ZONE:
        return head(0x8183, 0)
    records = [rr(k, d) for k, d in ZONE[text] if k in (kind, CNAME)]
    full = head(0x8180, len(records)) + b"".join(records)
    if len(full) > 512 and not tcp:
        keep = [r for i, r in enumerate(records) if i < 20]
        return head(0x8380, len(keep)) + b"".join(keep)
    return full


def main():
    out = open(sys.argv[1], "a", buffering=1)
    lock = threading.Lock()

    def make_log(side):
        def log(text):
            with lock:
                out.write(f"{side} {text}\n")
        log.side = side
        return log

    def udp(sock, log):
        while True:
            data, peer = sock.recvfrom(4096)
            reply = answer(data, False, log)
            for item in reply if isinstance(reply, list) else [reply]:
                if item is not None:
                    sock.sendto(item, peer)

    def tcp(sock, log):
        while True:
            peer, _ = sock.accept()
            with contextlib.suppress(OSError), peer:
                data = b""
                while len(data) < 2 or len(data) < 2 + int.from_bytes(data[:2], "big"):
                    more = peer.recv(4096)
                    if not more:
                        break
                    data += more
                reply = answer(data[2:], True, log)
                if isinstance(reply, list):
                    reply = reply[-1]
                if reply is not None:
                    wire = len(reply).to_bytes(2, "big") + reply
                    # Split to exercise partial reads.
                    for at in range(0, len(wire), 1000):
                        peer.sendall(wire[at:at + 1000])

    for address in sys.argv[2:]:
        family = socket.AF_INET6 if ":" in address else socket.AF_INET
        u = socket.socket(family, socket.SOCK_DGRAM)
        t = socket.socket(family, socket.SOCK_STREAM)
        u.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 1 << 22)
        t.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        u.bind((address, 53))
        t.bind((address, 53))
        t.listen(16)
        threading.Thread(target=udp, args=(u, make_log(address)), daemon=True).start()
        threading.Thread(target=tcp, args=(t, make_log(address)), daemon=True).start()
    print("ready", flush=True)
    sys.stdin.read()


if __name__ == "__main__":
    main()
