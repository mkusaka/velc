"""Tracked storage and scalar fixtures for the remaining vacuity witness gaps."""


def cell(tag, typ, width, align, offset=0, extent=None, backing=None):
    extent = width if extent is None else extent
    layout = f'    vstd::layout::layout_for_type_is_valid::<{backing}>();\n' if backing else ''
    size = f'core::mem::size_of::<{backing}>()' if backing else extent
    alignment = f'core::mem::align_of::<{backing}>()' if backing else align
    source = layout + f'''    let ({tag}_base, Tracked({tag}_raw), Tracked({tag}_free)) = vstd::raw_ptr::allocate({size}, {alignment});
    let {tag}_addr = {tag}_base.addr() + {offset};
    let {tag}_ptr = {tag}_base.with_addr({tag}_addr) as *mut {typ};
'''
    restore = f'    let tracked {tag}_raw = {tag}_slot.into_raw();\n'
    if offset or width != extent:
        source += f'''    let ghost {tag}_used = vstd::set::Set::range({tag}_addr as int, {tag}_addr as int + {width});
    assert({tag}_used.subset_of({tag}_raw.dom()));
    let tracked ({tag}_raw, {tag}_rest) = {tag}_raw.split({tag}_used);
'''
        restore = f'    let tracked {tag}_raw = {tag}_slot.into_raw().join({tag}_rest);\n'
    source += f'''    let tracked mut {tag}_slot = {tag}_raw.into_typed::<{typ}>({tag}_addr);
    proof {{ {tag}_slot.is_nonnull(); }}
'''
    cleanup = f'''    proof {{ {tag}_slot.leak_contents(); }}
{restore}    vstd::raw_ptr::deallocate({tag}_base, {extent}, {align}, Tracked({tag}_raw), Tracked({tag}_free));
'''
    return source, cleanup


def optional(tag, prefix, suffix):
    return (prefix + f'    let tracked mut opt = Some({tag}_slot);\n',
            f'    let tracked mut {tag}_slot = opt.tracked_unwrap();\n' + suffix)


def write(tag, value):
    return f'    vstd::raw_ptr::ptr_mut_write({tag}_ptr, Tracked(&mut {tag}_slot), {value});\n'


def make(name, setup, call, cleanup='', wrong=''):
    def witness(bad=False):
        return (f'#[allow(dead_code, unused_mut, unused_variables)]\nfn vacuity_{name.lstrip("_")}() {{\n'
                '    broadcast use vstd::set_lib::range_set_properties;\n' + setup
                + '    let _ = ' + (wrong if bad else call) + ';\n' + ('' if bad else cleanup) + '}\n')

    return name, (witness(), witness(True) if wrong else '')


def gaps(arch):
    # Each group names its native build unit, edited module (or crate root),
    # verifier module, exact Rust layouts, and witness pairs.
    signal, cleanup = cell('word', 'u32', 4, 4, 8, 60)
    yield ('termios', None, '', 'global layout u32 is size == 4, align == 4;', dict(
        make(name, signal + write('word', '0u32'),
             f'unsafe {{ {name}(word_base as *const Termios, Tracked(&word_slot)) }}', cleanup,
             f'unsafe {{ {name}(word_base.with_addr(word_base.addr() + 4) as *const Termios, Tracked(&word_slot)) }}'
             if name == 'cfgetispeed' else '') for name in ('cfgetispeed', 'cfgetospeed')))

    node, cleanup = cell('node', 'Node', 16, 8)
    empty = '    let tracked mut nodes = Nodes::tracked_empty();\n'
    insert = make('insque', node + empty,
                  'unsafe { insque(node_ptr, ptr::null_mut(), Tracked(&mut node_slot), Tracked(&mut nodes)) }', cleanup,
                  'unsafe { insque(ptr::null_mut(), ptr::null_mut(), Tracked(&mut node_slot), Tracked(&mut nodes)) }')
    remove = make('remque', node + write('node', 'Node { next: ptr::null_mut(), prev: ptr::null_mut() }') + empty +
                  '    proof { nodes.tracked_insert(node_ptr, node_slot); }\n',
                  'unsafe { remque(node_ptr, Tracked(&mut nodes)) }',
                  '    let tracked mut node_slot = nodes.tracked_remove(node_ptr);\n' + cleanup)
    yield 'search', None, '', 'global layout Node is size == 16, align == 8;', dict((insert, remove))

    words, cleanup = optional('bar', *cell('bar', 'VacuityBarrier', 32, 8, backing='VacuityBarrierMemory'))
    barrier = make('pthread_barrier_init', words, 'pthread_barrier_init(bar_ptr, None, 1, Tracked(&mut opt))', cleanup,
                   'pthread_barrier_init(core::ptr::null_mut(), None, 1, Tracked(&mut opt))')
    entries = [barrier]
    if arch == 'x86_64':
        spin, cleanup = cell('spin', 'AtomicU32', 4, 4)
        entries.append(make('pthread_spin_trylock', spin + write('spin', 'AtomicU32::new(0)'),
                            'unsafe { pthread_spin_trylock(spin_ptr) }', cleanup))
    yield ('thread_sync_extra', None, '',
           'type VacuityBarrier = [u32; 8];\nglobal layout VacuityBarrier is size == 32, align == 4;\n'
           '#[repr(C, align(8))]\nstruct VacuityBarrierMemory { _words: VacuityBarrier }\n'
           'global layout VacuityBarrierMemory is size == 32, align == 8;\n'
           'global layout AtomicU32 is size == 4, align == 4;', dict(entries))

    tid, untid = cell('tid', 'AtomicI32', 4, 8, 48, 320, backing='VacuityThreadMemory')
    out, unout = cell('out', 'i32', 4, 4)
    name, (clock, _) = make('pthread_getcpuclockid', tid + out + write('tid', 'AtomicI32::new(1)'),
        'unsafe { pthread_getcpuclockid(tid_base as *const u8, out_ptr, Tracked(&tid_slot), Tracked(&mut out_slot)) }',
        unout + untid)
    # Isolate the output mismatch from allocation and cleanup obligations.
    wrong_clock = '''#[allow(dead_code)]
fn vacuity_pthread_getcpuclockid(target: *const u8, Tracked(t): Tracked<&PointsTo<AtomicI32>>,
    Tracked(out): Tracked<&mut PointsTo<i32>>)
    requires target@.addr + 48 <= usize::MAX, t.is_init(),
        t.ptr() == target.with_addr((target@.addr + 48) as usize) as *mut AtomicI32,
        old(out).ptr()@.addr != 0,
{
    let _ = unsafe { pthread_getcpuclockid(target, core::ptr::null_mut(), Tracked(t), Tracked(out)) };
}
'''
    yield ('thread_meta', None, '', '#[repr(C)]\nstruct VacuityThreadMemory { _words: [u64; 40] }\n'
           'global layout VacuityThreadMemory is size == 320, align == 8;\n'
           'global layout AtomicI32 is size == 4, align == 4;\n'
           'global layout i32 is size == 4, align == 4;', {name: (clock, wrong_clock)})

    byte, unbyte = cell('byte', 'u8', 1, 1, 0, 2)
    field, unfield = cell('mnt', 'VacuityOptions', 8, 8, 24, 40)
    setup = byte + field + write('byte', '0u8') + write('mnt', 'Raw(byte_ptr as *mut c_char)') + '''    let tracked mut map = vstd::map::Map::tracked_empty();
    proof { map.tracked_insert(0int, byte_slot); }
    let tracked mut cells = Cells { map };
'''
    cleanup = '    let tracked mut byte_slot = cells.map.tracked_remove(0int);\n' + unfield + unbyte
    args = 'Tracked(&mnt_slot), Ghost(0int), Tracked(&cells), Ghost(0int), Tracked(&cells)'
    yield ('mntent', None, '', 'type VacuityOptions = Raw<c_char>;\nglobal layout VacuityOptions is size == 8, align == 8;\n'
           'global layout u8 is size == 1, align == 1;', dict([make('hasmntopt', setup,
           f'unsafe {{ hasmntopt(mnt_base as *const Mnt, byte_ptr, {args}) }}', cleanup,
           f'unsafe {{ hasmntopt(mnt_base as *const Mnt, ptr::null(), {args}) }}')]))

    yield 'dirfd', 'crates/velc-dirfd/src/directory.rs', 'directory', '', dict(
        make(name, '    let meta = state::initial(0);\n', f'{name}(&meta)') for name in ('dirfd', 'telldir'))
    yield 'velc_c', 'crates/velc-c/src/stdlib.rs', 'stdlib', '', dict([
        make('rand_r', '    let mut seed = 0u32;\n', 'rand_r(&mut seed)')])
    yield 'wait', 'crates/velc-wait/src/c11.rs', 'c11', '', dict([
        make('mtx_destroy', '    let tracked mut end = None;\n', 'mtx_destroy(ptr::null_mut(), Tracked(&mut end))')])

    year, cleanup = optional('year', *cell('year', 'i32', 4, 4, 0, 8))
    yield 'civil', None, '', 'global layout i32 is size == 4, align == 4;', dict([make('__year_to_secs', year,
           'unsafe { __year_to_secs(70, year_ptr, Tracked(&mut opt)) }', cleanup,
           'unsafe { __year_to_secs(70, year_ptr.with_addr(year_addr + 4), Tracked(&mut opt)) }')])
    yield 'core', 'crates/velc-string/src/width.rs', 'strings::wide::column_width', '', dict([
        make('wcswidth', '', 'unsafe { wcswidth(core::ptr::null(), 0, Tracked(None), Ghost(Seq::empty())) }', '',
             'unsafe { wcswidth(core::ptr::null(), 1, Tracked(None), Ghost(Seq::empty())) }')])


def calls(names):
    return dict(make(n, '', f'{n}({args})') for n, args in names)


def scalars():
    yield 'core', 'crates/velc-integer/src/lib.rs', 'integer', '', calls([
        (n, '3, 2' if n.endswith('div') else '5')
        for n in ('abs', 'div', 'ffs', 'ffsl', 'ffsll', 'imaxabs', 'imaxdiv', 'labs', 'ldiv', 'llabs', 'lldiv')])
    yield 'core', 'crates/velc-string/src/width.rs', 'strings::wide::column_width', '', calls([('wcwidth', '65')])
    yield 'confquery', None, '', '', calls([('getpagesize', '')])
    yield 'sysadmin', None, '', '', calls([('issetugid', '')])
    yield 'thread_meta', 'crates/velc-thread_meta/src/reference_disposition.rs', 'reference_disposition', '', calls([
        ('pthread_setconcurrency', '0')])
    yield 'velc_c', 'crates/velc-c/src/signal.rs', 'signal', '', calls([
        ('__libc_current_sigrtmin', ''), ('__libc_current_sigrtmax', '')])
    yield 'velc_c', 'crates/velc-c/src/complex.rs', 'complex', '', calls([
        (n, ('C32' if n.endswith('f') else 'C64') + ' { re: 1.0, im: 0.0 }')
        for n in ('creal', 'crealf', 'cimag', 'cimagf')])
    yield 'net', 'crates/velc-net_unit/src/ip.rs', 'ip', '', calls([
        (n, '0x1234') for n in ('htonl', 'htons', 'ntohl', 'ntohs')])
    yield 'net', 'crates/velc-net_unit/src/legacy.rs', 'legacy', '', calls([
        ('inet_lnaof', '0x01020304'), ('inet_netof', '0x01020304'), ('inet_makeaddr', '1, 2')])


# These bodies have no explicit postcondition. Their false-result control adds
# a clause without changing the body, rather than claiming a result is specified.
NO_POST = {'endspent', 'setspent', 'endutxent', 'setutxent', 'updwtmpx', 'sethostent', 'endhostent',
           'setservent', 'endservent', '__cxa_finalize', 'cnd_destroy', 'nan', 'nanf', 'swab', 'wmemcmp',
           'setkey', 'encrypt'}
ALIASED = {'__velc_equal': ('pthread_equal', 'thrd_equal')}


def dispositions():
    null = 'core::ptr::null()'
    mut = 'core::ptr::null_mut()'
    yield 'accounts', 'crates/velc-accounts/src/reference_empty.rs', 'reference_empty', '', calls([
        (n, '') for n in ('endspent', 'setspent', 'getspent')])
    yield 'accounts', 'crates/velc-accounts/src/utmp.rs', 'utmp', '', calls([
        *((n, '') for n in ('endutxent', 'setutxent', 'getutxent')),
        *((n, null) for n in ('getutxid', 'getutxline', 'pututxline')), ('updwtmpx', f'{null}, {null}')])
    yield 'netdb', 'crates/velc-netdb/src/reference_empty.rs', 'reference_empty', '', calls([
        *((n, '') for n in ('endhostent', 'endservent', 'gethostent', 'getnetent', 'getservent')),
        ('sethostent', '0'), ('setservent', '0'), ('getnetbyaddr', '0, 2'), ('getnetbyname', null)])
    yield 'runtime', 'crates/velc-rt/src/lib.rs', 'runtime', '', calls([('__cxa_finalize', mut)])
    yield 'wait', 'crates/velc-wait/src/c11.rs', 'c11', '', calls([('cnd_destroy', mut)])
    yield 'thread', None, '', '', calls([('__velc_equal', f'{mut}, {mut}')])

    bits, cleanup = cell('bits', 'VacuityBits', 64, 1, 0, 65)
    setup = bits + write('bits', '[0u8; 64]')
    yield ('crypt', 'crates/velc-crypt/src/des.rs', 'des',
           'type VacuityBits = [u8; 64];\nglobal layout VacuityBits is size == 64, align == 1;', dict([
           make('setkey', setup, 'unsafe { setkey(bits_ptr as *const u8) }', cleanup,
                f'unsafe {{ setkey({null}) }}'),
           make('encrypt', setup, 'unsafe { encrypt(bits_ptr as *mut u8, 0) }', cleanup)]))
    yield 'velc_c', 'crates/velc-c/src/math.rs', 'math', '', calls([('nan', null), ('nanf', null)])
    yield 'civil', None, '', '', calls([('__month_to_secs', '0, 0')])
    yield 'velc_alloc', 'crates/velc-alloc/src/allocator.rs', 'allocator', '', dict([
        make('malloc_usable_size', '', f'unsafe {{ malloc_usable_size({mut}, Tracked(None)) }}')])
    yield 'core', 'crates/velc-integer/src/lib.rs', 'integer', '', dict([
        make('swab', '', f'unsafe {{ swab({null}, {mut}, 0) }}', '', f'unsafe {{ swab({null}, {mut}, 2) }}')])
    yield 'velc_c', 'crates/velc-c/src/wchar.rs', 'wchar', '', dict([
        make('wmemcmp', '', f'unsafe {{ wmemcmp({null}, {null}, 0) }}', '',
             f'unsafe {{ wmemcmp({null}, {null}, 1) }}')])

    layout, entries = '', []
    for bits in (16, 32):
        typ, width = f'VacuityWire{bits}', bits // 8
        setup, cleanup = cell('out', typ, width, 1)
        layout += f'type {typ} = [u8; {width}];\nglobal layout {typ} is size == {width}, align == 1;\n'
        entries.append(make(f'ns_put{bits}', setup,
                            f'unsafe {{ ns_put{bits}(123, out_ptr as *mut u8, Tracked(&mut out_slot)) }}', cleanup,
                            f'unsafe {{ ns_put{bits}(123, {mut}, Tracked(&mut out_slot)) }}' if bits == 16 else ''))
    yield 'net', 'crates/velc-net_unit/src/wire.rs', 'wire', layout, dict(entries)

    layout = ('type VacuityFlags = [u32; 4];\nglobal layout VacuityFlags is size == 16, align == 4;\n'
              'type VacuityCC = [u8; 2];\nglobal layout VacuityCC is size == 2, align == 1;')
    setup, cleanup = cell('flags', 'VacuityFlags', 16, 4, 0, 60)
    setup += write('flags', '[0u32; 4]') + '''    let cc_addr = flags_base.addr() + 22;
    let ghost cc_used = vstd::set::Set::range(cc_addr as int, cc_addr as int + 2);
    assert(cc_used.subset_of(flags_rest.dom()));
    let tracked (cc_bytes, flags_rest) = flags_rest.split(cc_used);
    let tracked mut cc_slot = cc_bytes.into_typed::<VacuityCC>(cc_addr);
'''
    cleanup = '''    proof { cc_slot.leak_contents(); }
    let tracked flags_rest = cc_slot.into_raw().join(flags_rest);
''' + cleanup
    yield 'termios', None, '', layout, dict([make('cfmakeraw', setup,
               'unsafe { cfmakeraw(flags_base as *mut Termios, Tracked(&mut flags_slot), Tracked(&mut cc_slot)) }',
               cleanup, 'unsafe { cfmakeraw(core::ptr::null_mut(), Tracked(&mut flags_slot), Tracked(&mut cc_slot)) }')])


def catalog():
    aiocb = ('#[repr(C)]\nstruct VacuityAiocb { _words: [u64; 21] }\n'
             'global layout VacuityAiocb is size == 168, align == 8;\n'
             'global layout AtomicI32 is size == 4, align == 4;\n'
             'global layout isize is size == 8, align == 8;')
    entries = []
    for n, typ, width, offset, value in (
        ('aio_error', 'AtomicI32', 4, 112, 'AtomicI32::new(0)'), ('aio_return', 'isize', 8, 120, '0isize'),
    ):
        setup, cleanup = cell('aio', typ, width, 8, offset, 168, backing='VacuityAiocb')
        wrong = ('unsafe { aio_error(aio_base.with_addr(aio_base.addr() + 8) as *const Aiocb, Tracked(&aio_slot)) }'
                 if n == 'aio_error' else '')
        entries.append(make(n, setup + write('aio', value),
                            f'unsafe {{ {n}(aio_base as *mut Aiocb, Tracked(&aio_slot)) }}', cleanup, wrong))
    yield 'aio', None, '', aiocb, dict(entries)

    mutex = 'type VacuityMutex = [u32; 10];\nglobal layout VacuityMutex is size == 40, align == 4;'
    setup, cleanup = cell('lock', 'VacuityMutex', 40, 4, backing='VacuityMutex')
    opt, unopt = optional('lock', setup, cleanup)
    yield 'wait', None, '', mutex, dict([make('pthread_mutex_init', opt,
          'unsafe { pthread_mutex_init(lock_ptr, None, Tracked(&mut opt)) }', unopt,
          'unsafe { pthread_mutex_init(core::ptr::null_mut(), None, Tracked(&mut opt)) }')])
    yield 'wait', 'crates/velc-wait/src/c11.rs', 'c11', mutex, dict([make('mtx_init', setup,
          'unsafe { mtx_init(lock_ptr, 0, Tracked(&mut lock_slot)) }', cleanup)])

    init, uninit = cell('word', 'u32', 4, 4)
    dest, undest = cell('word', 'AtomicU32', 4, 4)
    yield ('thread_sync_extra', None, '', 'global layout u32 is size == 4, align == 4;\n'
           'global layout AtomicU32 is size == 4, align == 4;', dict([
        make('pthread_spin_init', init, 'unsafe { pthread_spin_init(word_ptr, 0, Tracked(&mut word_slot)) }', uninit,
             'unsafe { pthread_spin_init(core::ptr::null_mut(), 0, Tracked(&mut word_slot)) }'),
        make('pthread_spin_destroy', dest + write('word', 'AtomicU32::new(0)'),
             'pthread_spin_destroy(word_ptr)', undest)]))
    yield 'termios', None, '', '', calls([('grantpt', '0')])

    # Replace replay-only witnesses with actual calls to the reference dispositions.
    null, mut = 'core::ptr::null()', 'core::ptr::null_mut()'
    yield 'net', 'crates/velc-net_unit/src/ether.rs', 'ether', '', calls([
        ('ether_hostton', f'{null}, {mut}'), ('ether_line', f'{null}, {mut}, {mut}'),
        ('ether_ntohost', f'{mut}, {null}')])
    yield 'accounts', 'crates/velc-accounts/src/reference_empty.rs', 'reference_empty', '', calls([
        (n, '') for n in ('gethostid', 'lckpwdf', 'ulckpwdf')])
    yield 'thread_meta', 'crates/velc-thread_meta/src/reference_disposition.rs', 'reference_disposition', '', calls([
        ('pthread_getconcurrency', ''), ('pthread_mutex_getprioceiling', f'{null}, {mut}'),
        ('pthread_mutex_setprioceiling', f'{mut}, 0, {mut}')])
    yield 'velc_c', 'crates/velc-c/src/pthread.rs', 'pthread', '', dict([
        make('pthread_rwlock_destroy', '', f'unsafe {{ pthread_rwlock_destroy({mut}) }}')])
    yield 'netdb', 'crates/velc-netdb/src/res_state.rs', 'res_state', '', calls([('res_init', '')])
    yield 'sem', None, '', '', calls([('sem_destroy', mut)])


def latest():
    yield 'stdio', 'crates/velc-stdio/src/stdio_ext.rs', 'streams::stdio_ext', '', calls([
        ('__fsetlocking', 'core::ptr::null(), 0')])
    yield 'mb', 'crates/velc-mb/src/locale_ext.rs', 'multibyte::locale_ext', '', calls([('localeconv', '')])
    yield 'velc_c', 'crates/velc-c/src/stdlib.rs', 'stdlib', '', calls([('rand', '')])
