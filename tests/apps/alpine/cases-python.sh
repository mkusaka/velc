# Modules of "python3 -m test". The outcome of each test is compared, from the XML
# report; output and times are not. A run without a report shows the end of its log.
pt() {
    timeout 800 python3 -m test --junit-xml="$PWD/j.xml" "$1" >log 2>&1; echo "status $?"
    python3 - <<'P' || { tail -n 30 log; return 1; }
import xml.etree.ElementTree as E
rows = []
for t in E.parse("j.xml").iter("testcase"):
    rows.append(t.get("name") + " " + ",".join(sorted(c.tag for c in t if c.tag in ("skipped", "failure", "error"))))
print("\n".join(sorted(rows)))
print("info tests", len(rows))
raise SystemExit(not rows)
P
}

== py-threading 900s
pt test_threading

== py-thread 900s
pt test_thread

== py-threading_local 900s
pt test_threading_local

== py-socket 900s
pt test_socket

== py-socketserver 900s
pt test_socketserver

== py-subprocess 900s
pt test_subprocess

== py-os 900s
pt test_os

== py-posix 900s
pt test_posix

== py-posixpath 900s
pt test_posixpath

== py-time 900s
pt test_time

== py-locale 900s
pt test_locale

== py-_locale 900s
pt test__locale

== py-c_locale_coercion 900s
pt test_c_locale_coercion

== py-utf8_mode 900s
pt test_utf8_mode

== py-re 900s
pt test_re

== py-math 900s
pt test_math

== py-cmath 900s
pt test_cmath

== py-strtod 900s
pt test_strtod

== py-float 900s
pt test_float

== py-ctypes 900s
pt test_ctypes

== py-mmap 900s
pt test_mmap

== py-signal 900s
pt test_signal

== py-select 900s
pt test_select

== py-selectors 900s
pt test_selectors

== py-poll 900s
pt test_poll

== py-epoll 900s
pt test_epoll

== py-eintr 900s
pt test_eintr

== py-fork1 900s
pt test_fork1

== py-wait3 900s
pt test_wait3

== py-wait4 900s
pt test_wait4

== py-pty 900s
pt test_pty

== py-openpty 900s
pt test_openpty

== py-termios 900s
pt test_termios

== py-fcntl 900s
pt test_fcntl

== py-ioctl 900s
pt test_ioctl

== py-resource 900s
pt test_resource

== py-syslog 900s
pt test_syslog

== py-pwd 900s
pt test_pwd

== py-grp 900s
pt test_grp

== py-io 900s
pt test_io

== py-memoryio 900s
pt test_memoryio

== py-file 900s
pt test_file

== py-largefile 900s
pt test_largefile

== py-shutil 900s
pt test_shutil

== py-tempfile 900s
pt test_tempfile

== py-glob 900s
pt test_glob

== py-fnmatch 900s
pt test_fnmatch

== py-stat 900s
pt test_stat

== py-pathlib 900s
pt test_pathlib

== py-zipfile 900s
pt test_zipfile

== py-tarfile 900s
pt test_tarfile

== py-codecs 900s
pt test_codecs

== py-unicodedata 900s
pt test_unicodedata

== py-format 900s
pt test_format

== py-str 900s
pt test_str

== py-datetime 900s
pt test_datetime

== py-strptime 900s
pt test_strptime

== py-calendar 900s
pt test_calendar

== py-zoneinfo 900s
pt test_zoneinfo

== py-random 900s
pt test_random

== py-hashlib 900s
pt test_hashlib

== py-ssl 900s
pt test_ssl

== py-urllib2_localnet 900s
pt test_urllib2_localnet

== py-httpservers 900s
pt test_httpservers

== py-logging 900s
pt test_logging

== py-concurrent_futures 900s
pt test_concurrent_futures

== py-queue 900s
pt test_queue

== py-multiprocessing_fork 900s
pt test_multiprocessing_fork

== py-multiprocessing_spawn 900s
pt test_multiprocessing_spawn

== py-multiprocessing_forkserver 900s
pt test_multiprocessing_forkserver

== py-multiprocessing_main_handling 900s
pt test_multiprocessing_main_handling

== py-asyncio 900s
pt test_asyncio

== py-gc 900s
pt test_gc

== py-memoryview 900s
pt test_memoryview

== py-struct 900s
pt test_struct

== py-decimal 900s
pt test_decimal

== py-dbm 900s
pt test_dbm

== py-sqlite3 900s
pt test_sqlite3

== py-platform 900s
pt test_platform

== py-sys 900s
pt test_sys

== py-import 900s
pt test_import

== py-embed 900s
pt test_embed

== py-capi 900s
pt test_capi

== py-exceptions 900s
pt test_exceptions

== py-readline 900s
pt test_readline

== py-curses 900s
pt test_curses

== py-faulthandler 900s
pt test_faulthandler

== py-venv 900s
pt test_venv

== py-zlib 900s
pt test_zlib

== py-lzma 900s
pt test_lzma

== py-bz2 900s
pt test_bz2

== py-uuid 900s
pt test_uuid

== py-repl 900s
pt test_repl

== py-cmd_line 900s
pt test_cmd_line

== py-external_inspection 900s
pt test_external_inspection

== py-free_threading 900s
pt test_free_threading

== py-interpreters 900s
pt test_interpreters

== py-zstd 900s
pt test_zstd

== py-remote_pdb 900s
pt test_remote_pdb
