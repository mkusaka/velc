#!/usr/bin/env python3
"""Approve only the recorded static slices, toolchain and proof boundaries.

usage: static.py UNIT REPORT        an x86-64 report, and the source of the unit
       static.py --source UNIT...   only what the sources trust, for any target
       static.py --makers           only who makes a right from nothing, in all units and crates

tools/crates.py asks here about each crate that units import, before and after its proof: `check_crate` and
`check_proofs`. tests/crates/run.py plants what they have to refuse.
"""
import json
from pathlib import Path
import re
import sys

CRATES = Path(__file__).resolve().parents[1] / "crates"
WIDE_CLASSES = "iswalnum iswalpha iswblank iswcntrl iswdigit iswgraph iswlower iswprint iswpunct iswspace iswupper iswxdigit iswctype"
WIDE_CLASS_ENTRIES = WIDE_CLASSES + " " + " ".join(f"__{name}_l" for name in WIDE_CLASSES.split())
WIDE_CASE_ENTRIES = "towlower towupper towctrans __towlower_l __towupper_l __towctrans_l"
SPAWN_ENTRIES = ("posix_spawnattr_init posix_spawnattr_destroy posix_spawnattr_setflags posix_spawnattr_getflags "
                 "posix_spawnattr_setpgroup posix_spawnattr_getpgroup posix_spawnattr_setsigdefault posix_spawnattr_getsigdefault "
                 "posix_spawnattr_setsigmask posix_spawnattr_getsigmask posix_spawnattr_getschedparam posix_spawnattr_setschedparam "
                 "posix_spawnattr_getschedpolicy posix_spawnattr_setschedpolicy posix_spawn_file_actions_init")
units = {
    "cryptmd5": (45, {"legacy": "padding_position step crypt formatted value healthy __crypt_md5", "common": "encode Line::push Line::append Line::digits Line::close Line::groups", "digest": "clear"}),
    "cryptsha256": (71, {"": "pad_plan schedule_indices compress last Sha::update Sha::finish __crypt_sha256",
                         "sha": "begins digits salt parse repeat hash formatted crypt healthy answer",
                         "common": "encode Line::push Line::append Line::digits Line::close Line::groups Line::number", "digest": "clear"}),
    "cryptsha512": (71, {"": "pad_plan schedule_indices compress last Sha::update Sha::finish __crypt_sha512",
                         "sha": "begins digits salt parse repeat hash formatted crypt healthy answer",
                         "common": "encode Line::push Line::append Line::digits Line::close Line::groups Line::number", "digest": "clear"}),
    "posixmq": (8, {"": "number name_skip word open_args io_args error result"}),
    "makeshim": (8, {"":"index cap give ctermid_bytes ctermid"}),
    "inotify": (7, {"": "number word mask_bits err retry result"}),
    "memadvice": (8, {"": "number signed_word advise_kernel lock_route native_error policy remap_words"}),
    "mntent": (20, {"": "space stop token fields octal oct_step escaped advance unescape separate option_delim prefix locate hasmntopt"}),
    "filexfer": (15, {"": "number off_word fd_word copy_args send_args adv_args alloc_args read_args sync_args splice_args tee_args vmsplice_args native_error policy"}),
    "textdomain": (5, {"": "choose_domain domain_count put_back textdomain __gettextdomain"}),
    "pleval": (19, {"": "span_at",
        "value": "binary decimal_step finish_literal",
        "grammar": "skip take decimal precedence operator primary bin select expr evaluate"}),
    "cat": (71, {"": "secure_policy room path_room header_size word records bound find nul entry read_into snapshot snapshot_fd byte_pos Region::seal Handle::start Handle::bytes cut expand search message", "gettext": "delivery_category singular index_ok fallback_name translation position open_catalog read_file load prefix trim number plural_forms rule choice lookup"}),
    "confquery": (8, {"": "pathconf fpathconf path_query path_value confstr conf_kind conf_budget page_size getpagesize table_limit answer"}),
    "postimer": (7, {"": "notification native_handle native_error status_policy", "callback": "pack unpack"}),
    "cpuclock": (6, {"": "cpu_ticks seconds_difference cpu_id raw_error cpu_error millis difftime"}),
    "ftw": (54, {"": ("options route classify_error identity inspect_child child_budget in_mount layout next_level terminal_error "
                      "visit_after metadata enter_parent call resume next child leave arrive iterate unwind walk"),
                  "path": "Path::new Path::end Path::slash Path::append Path::cut Path::mend root_base is_dot",
                  "chain": "Chain::new Chain::empty Chain::push Chain::place Chain::single Chain::state Chain::seen Chain::pop"}),
    "xattr": (5, {"": "number int_word errno_word"}),
    "glob": (63, {"": "layout fm keep descend clear slot wordfree_end wordfree_step wordfree_reset wordfree_range",
        "path": "fits char_of prefix suffix component user_end Path::new Path::first Path::put Path::end Path::write",
        "lists": ("block plain Match::whole Matches::new Matches::append Matches::link Matches::discard Matches::publish "
                  "Stack::new Stack::empty Stack::push Stack::top Stack::pop"),
        "system": "Report::stop", "tree": "visit search walk"}),
    "namedsem": (17, {"": "error flags mode_for initial span shared retry_publish retry_existing paired released shm_flags shm_result"}),
    "iconv": (45, {"": "scalar utf8_start continuation second decode_utf8 encode_u8 first_byte word16 pair split_pair budget direct_source single_byte direct substituted ucs_scalar page_slot bom16 bom32",
                   "cells": "grid sjis_cell sjis_bytes shift_set kana half_kana big5_column hkscs_cell hangul gb_column gb_linear"}),
    "random": (32, {"": "enter load store ring save seed first srandom initstate setstate random degree pack unpack seed_origin advance64 upper_word first_odd seed_image saved_header lcg31 ring_update payload_at"}),
    "ipc": (12, {"": "error sem_uses_arg sem_count shm_size message_type key_bits"}),
    "avl": (57, {"": ("side depth balanced node_height local_rotation rotate_plan turn twist regrouped measured "
                     "rotate repair trace insert joined find detach_max thinned thinner erase walk destroy search delete look tsearch"),
                "tree": "lonely apart counted shallow link child set_child key set_key stored set_height ht new discard"}),
    "search": (52, {"": "index threshold checked_span slots hash_step probe_step queue_plan create_r destroy_r search_r insque remque",
                    "table": ("single absent put inside there discard same hash capacity locate enter refill shifted added "
                              "create destroy find grow make free search"),
                    "array": "Array::at first find enter"}),
    "fsstat": (5, {"": "convert error legacy_flags modern_path legacy_kernel"}),
    # Without the two calling-convention proofs that only AArch64 includes.
    "sysadmin": (5, {"": "micro_to_nano number peeks issetugid"}),
    "setxid": (9, {"": "after_issue final_word first_step grow larger initgroups"}),
    "clone": (2, {"": "plan shares_memory"}),
    "tmpname": (4, {"": "joined letter"}),
    "legacy": (4, {"": "password_end secret_modes"}),
    "shadow": (3, {"": "missing regular roomy"}),
    "wordexp": (2, {"": "grown offset_fits"}),
    "crypt": (102, {"": "select __crypt_r crypt",
                   "des": ("salt_bits unsafe_salt salt_mask nibble part schedule cipher field parse take hash digits_of healthy "
                           "__crypt_des gather setkey encrypt"),
                   "blowfish": ("cost subtype value character State::round State::encrypt State::rekey expand salt_words digest "
                                "hash healthy __crypt_blowfish"),
                   "common": "encode Line::push Line::append Line::digits Line::close"}),
    "ifaddr": (29, {
        "": "aligned extent mask_byte",
        "lists": "fit part Last::tie Chain::append Named::text grows table cut give"}),
    "resolver": (218, {"": "Address::new Address::empty Address::wide",
        "transport": ("interval tcp_complete verdict reply_head asks split tcp_step be_bytes all_sent put encode some_server "
                      "open start_tcp waiting asked same_address sender move_answer receive_all transfer all_answered "
                      "send_all run exchange"),
        "name": ("response_status sort_key host_byte valid_host text set_text collect last_pointer Found::push from_null "
                 "mentions uncommented from_hosts prepare outcome read_answer from_dns count_dots from_dns_search policy_of "
                 "zeros loopback mapped scope_of common_bits source_for order some_family map lookup look_up"),
        "conf": ("option_digit scope_digit space seek token is_at Lines::open Lines::byte Lines::next Lines::skip_line "
                 "scope_number literal link_local option_at option keyword configure load ipv4 ipv6 interface"),
        "kernel": ("mask unmask publish now milliseconds socket close bind connect send receive send_parts receive_parts "
                   "source"),
        "query": ("classify count_down after_name Answers::new Answers::next send reply send_from send_raw ask join query "
                  "query_domain make_from make"),
        "hostent": "growing forward put hex reverse_query same_bytes reverse_hosts reverse reverse_name"}),
    "aio": (25, {"": "clamped deadline operation waits_for_writes aio_error aio_return visible_status", "list": "finished gather discard wait attend submit"}),
    "mqnotify": (1, {"": "message_arrived"}),
    "netdb": (110, {
        "reference_empty": "sethostent endhostent gethostent getnetent getnetbyaddr getnetbyname setservent endservent getservent",
        "res_state": "res_init",
        "": ("probed narrowed count allocation_size addrinfo_slot next_slot copyable release_count family_size host_error_code "
             "terminated names build_sock allocate fill sock_of append_num append_scope hand_out describe reachable without "
             "address_config name_info"),
        "service": ("number decimal buffer fits swap port_next open_name_errno space at_token has_name clean field by_name by_port alias_list "
                    "publish name_port"),
        "hostent": ("forward_width layout translate reverse_width reverse_layout reverse_name_fits numeric_name_end same "
                    "put_string put_addresses pack reverse_pack reverse_store"),
        "local": "services Table::next Table::close"}),
    "termios": (31, {"": "grantpt errno_from speed_get patch speed_set raw_flags cfgetispeed cfgetospeed cfmakeraw attr_req pty_open_error digit name_copy child_message name_bytes __ptsname_r give"}),
    "pow80": (1, {"":"pow80_split"}),
    "besseln": (5, {"":"besseln_nm1 besseln_phase besselnf_tiny besselnf_sign"}),
    "bessel0": (5, {"":"bessel0_band bessel1_signed bessel0_band32 bessel1f_phase"}),
    "lgammal": (2, {"":"lgammal_tag"}),
    "lgammar": (1, {"":"lgammar_quadrant"}),
    "gamma": (5, {"": "dispatch factorial_slot reduction_slot"}),
    "gamma80": (1, {"":"gamma80_degree"}),
    "wctype": (35, {"": "route advance mid btow wtob bit shifted direction unpack find lookup wctype wctrans __wctype_l __wctrans_l "
                         + WIDE_CLASS_ENTRIES + " " + WIDE_CASE_ENTRIES,
                    "descriptor": "same first value named_answer", "case_strings": "fold_delta match_step more_same"}),
    "tmpfile": (4, {"": "error remove_dir proc_retry close_owned"}),
    "regex": (58, {
        "": "regfree",
        "buffer": "Range::between Range::of Stack::rebase Stack::push Stack::pop",
        "bounds": "scratch window char_advance regex_range accum take_result_len gap child wins",
        "capture": "begin finish extent at_boundary checked slot publish",
        "chars": "class_named Subject::new Subject::byte Subject::load Subject::len Subject::is_a_slice",
        "object": "Blank::new Blank::count Blank::fill Owned::take Owned::is_a_value Owned::free value",
        "room": "Room::new Room::set put inside copy cut",
    }),
    "strtod": (263, {"scaled": "increment normal_bits", "limbs": "divide_step double_step halve_step", "float_parse": "scale_window scale_coefficient space digit limb append_split hex_word append_words divide_pair divide_words_five tight_words divide_and_trim_five up exponent_digits zero_negative exception_policy half_carry_policy guard_shape cut_words observed lower lc prefix strict_exp strict_infinity scan_flags below_quarter divide_digit plain_end fast_start small_decimal scale_exact norm_int small_bits lexer_fraction_digit lexer_keep_digit lexer_drop_digit lexer_first_nonzero lexer_generic_keep", "float_parse::hex": "digit head_digit tail_digit push_exp stage_scale head_slots tail_slots mantissa", "float_parse::binary80": "sign_exp round_carry infinity80 dec_shape pow5_word decimal_capacity compact_ok exponent80 fast_fields floor_dec80_admitted floor_dec80_image early_dec80_underflow masked_dec80_underflow_pc_word", "float_parse::binary80::workspace": "cell_product origin midpoint floor_order", "float_parse::wide_source": "project unit wide_prefix wide_exp project_end"}),
    "event": (8, {"":"decode legacy valid_size word_status ctl_id signed_word fd_signal_args fd_signal_options"}),
    "accounts": (83, {
        "reference_empty": "gethostid lckpwdf ulckpwdf setspent endspent getspent",
        "utmp": "endutxent setutxent getutxent getutxid getutxline pututxline updwtmpx",
        "records":"Line::new Line::drop Line::area Line::leave Area::of Area::at number fields cut inside User::read User::close passwd Passwd::new Passwd::give Passwd::copy Team::read Team::end more list Group::new Group::give Group::copy Groups::new Groups::add login shadow","":"digit accum membership_count login_fits err group_room copy_room colon_at comma_at record_match next_colon after_colon name_extent output_status member_separator shell_transition shell_line_extent shell_line_route","nscd":"length passwd_layout ordered"}),
    "hypot80": (4, {"":"rank80 primary_square_range"}),
    "cexp": (20, {"":"route route64 scale","csinh":"rotate_sign hyper_route","ctanh":"tanh_route flipped","catan":"atanh_rotate64 atanh_enter32 atanh_leave32","casin":"lower_lip"}),
    "exp10": (5, {"":"index64 index32 exp10l_slot"}),
    "invhyper80": (3, {"":"asinh_route acosh_route atanh_route"}),
    "cpow": (3, {"":"kind box_inf drop_nan"}),
    "erf": (8, {"":"regions tail_region split32 split64 erf80_key"}),
    "round80": (6, {"":"round_plan cast_cw preserve_inexact"}),
    "x87round": (3, {"":"__velc_x87word"}),
    "strptime": (25, {"": "white decimal alpha fold whitespace lane range_width range_value read_range field_slot match_bytes signed_bits date_year marked_year zone_digits meridiem date_window project_end date_error complete_match"}),
    "strftime": (57, {
        "": ("slot terminator next_used format_result classify width_digit width_step year_pad digit_step full_weeks iso_week leap num "
             "Out::byte Out::bytes Out::text Out::repeat Out::stop Out::number name_text pieces localized "
             "week expansion year_width run field_digits"),
        "wide": "field_width year_prefix WideOut::push WideOut::put WideOut::finish append convert run"}),
    "procfd": (15, {"": "error priority path_result same width ascii_at proc_path name_terminal"}),
    "identity": (5, {"": "number outcome read_number capability_number"}),
    "thread_meta": (40, {"reference_disposition": "pthread_setconcurrency pthread_getconcurrency pthread_mutex_getprioceiling pthread_mutex_setprioceiling", "nice": "need_base plan_priority denied", "": "short error aligned_top stack_step name_admission trace_end tail_count affinity_tail affinity_errno_word detach_state decimal_window sched_number sched_word set_affinity_plan schedule_request schedule_query count_byte count_step cpu_count __sched_cpucount thread_cpu_clock pthread_getcpuclockid"}),
    "spawn": (63, {"": "flags_valid wants valid_fd allocation err preserve_pipe dup_kind inherit_flags set_has mask_value read_result " + SPAWN_ENTRIES,
                    "actions": "Held::whole plain field init destroy block add Walk::new Walk::next Step::order Step::path",
                    "child": "close sig_defaults move_pipe act prepare run"}),
    "thread_unit": (49, {"": "reclaim_range owned_stack_base __velc_equal", "cancel_lease":"issue eligible find retire_slot retire_entries can_lock", "cancel_modes": "update explicit_pending implicit_pending checkpoint_result post_word", "state": "plan placement join_status release_owner detach_route cleanup_route"}),
    "wait": (195, {"queue": "enqueue unlink set_left take_first", "gate": "arrive Entrance::turn lock unpark unlock", "cond": "Visitor::turn wake ring count_out end_alone join withdraw wait_in_list choose_waiters await_leavers ring_all notify", "cond_steps": "step_is_sound", "normal": "park unpark attempt count_in uncount sleep wait_for count let_go give_back get private_normal lock keeps unlock finish unlock_entry destroy", "mutex_steps": "step_is_sound", "mutex_state": "open_mutex on_take record_end retire on_come on_count on_uncount on_mark on_sleep on_sure on_release", "": "pthread_mutex_init init_mutex pthread_mutex_destroy __pthread_mutex_unlock acquire_private checked_kind acquire_plain enter unlock_answer unlock_any unlock_special mutex_unlock unlock_and_stay passed cond_entry_preflight local_owner mutex_type cond_fields waiter_admission last_destroy_waiter exit_wakes futex_op mutex_kind time_left lock_handoff owned recurse_update recurse_release condition_result futex_wait_op", "pi": "command lock_result abandoned self_action unlock", "robust": "decision claim reset_depth release_word consistency consistent_word object_from_node boundary_offset tell depart release_listed unlock unlock_inheriting", "owner": "give leave_free leave_plain spoil keep waiting settle", "c11": "flavor mtx_init mtx_destroy mtx_unlock"}),
    "thread_sync_extra": (81, {"spin": "open_spin on_got on_hold on_free", "gate": "on_pass on_mark on_leave on_sleep on_return on_wake open_gate", "rounds": "open_rounds farther settled on_look on_come on_full on_count on_turn mark on_notice counted inside on_inside on_go", "": "pthread_spin_init pthread_spin_destroy pthread_spin_unlock spin_try spin_wait spin_give_back told_spin park unpark gate_lock gate_unlock count_left current register await_turn depart meet wait_in_crowd wake_crowd look begin_once wake_waiters leave_once end_once give_up_once run_once __pthread_once enter give_back once_state once_restore registered told next_phase last_leaver pthread_barrier_init barrier_limit barrier_route barrier_wake"}),
    "sem": (74, {"": ("initial count take publish wait_op deadline_error retry make try_take post wait_for_token wait_once park wake leave read hold_cancellation allow_cancellation malformed "
                      "marked post_answer try_answer wait_answer tokens_now sem_init sem_destroy sem_post sem_trywait sem_getvalue "
                      "sem_timedwait sem_wait"),
        "steps": "step_is_sound",
        "shared": "open_shop on_take on_miss on_post on_mark on_list on_unlist on_sleep on_return on_wake"}),
    "process": (8, {"": "error pid_arg fork_result","atfork": "register_count expected step selector inverse_positions"}),
    "msg": (11, {"": "step cap_batch raw_error clear send_all clear_all"}),
    "scan": (118, {"scanner": "Reader::advance Reader::retreat Reader::read Reader::back Reader::bound Reader::byte Reader::consume at store write_fp worth integer number directive Args::numbered leading_decimal scan number_read converted space decode accum Sum::new Sum::push Sum::decimal Sum::signed listed modifier radix fail observed width_digit admits decode_outcome alloc_initial alloc_extend alloc_extent", "scanner::text": "Set::contains Set::full Set::put Set::drop_blanks Set::name Set::all Set::parse keep put_one Store::resize Store::write Store::push Store::publish Store::drop field", "scanner::real": "keep_digit exponent_step scale scale_text Token::push Token::stored spell digit exponent Ring::push long refuse zeros lex convert_text convert value",
        "scanner::item": "Item::new Item::open Item::taken Item::get Item::unget Item::solid Item::skip Item::decimal_field Chars::new Chars::read Chars::back Chars::bound Chars::byte Chars::consume"}),
    "mb": (63, {"multibyte::uchar": "receive16 send16 pending_low split16 save_high join_low", "multibyte::locale_ext": "localeconv handle_kind may_release source masked route key kind info_slot", "multibyte::locale_map": "name_ok builtin part_length path_fits", "multibyte": "decode receive encode emit send narrow narrow_part widen widen_part start continuation push scalar utf_width unit ascii_back feed utf_bytes tag length_tag pack unpack initial mode_width category_valid"}),
    "execpath": (17, {"variadic":"lane plan assemble", "": "linux_errno legacy file_name_length prefix_budget candidate step last_errno before walk"}),
    "dl": (7, {"": "publish consume close_status info_route symbol_route bytes"}),
    "ldso": (344, {
        "audit": ("Guards::add Guards::spares Memory::covers Memory::readable Memory::reads Memory::writable Memory::writes Object::cells "
                  "Object::has Object::new Object::rest Object::search Object::takes admits admitted agrees all_admitted all_packed "
                  "arranged chain collect covers describes ends extent_of falls fewer fits found gnu guard known largest linked lists "
                  "locate mappable names_up_to object one_depth ordered packed packs part part_of path placed precedes reach relocates "
                  "says section segment_end settled sits sound sysv tables targets tied usable usable_program width_of word_free words_at"),
        "memory": "Row::text cell get half load load_half put same word",
        "records": ("Headers::next Headers::of_image Pairs::new Pairs::next Pairs::of Relocations::new Relocations::next Tags::get "
                    "Tags::has Tags::read Table::header Table::new Table::span Words::new Words::next Words::next_back assign auxiliary count first "
                    "header_at headers_fit headers_of last marks read_header search size written"),
        "relr": "packed rela_names relative",
        "mapping": ("Start::table_size Ehdr::written contents difference dynamic file_header fill half half_of inside long map place protection segment short short_of start "
                    "survey survey_image table word_of"),
        "shelf": "Shelf::bytes Shelf::clear Shelf::extend Shelf::free Shelf::fresh Shelf::item Shelf::list Shelf::push Shelf::read Shelf::set Shelf::take",
        "tables": ("Readable::find Readable::nearest Sym::own Sym::visible Text::equals Text::new Wanted::new by_gnu by_sysv "
                   "eligible gnu_hash listed located stem symbol symbol_count without64"),
        "paths": "at expand found last_slash token token_at tokens",
        "stores": ("apart distinct Relocation::apply Relocation::fill Relocation::in_block Relocation::pair Relocation::resolve_later addend "
                   "copy slot store store_half stored width"),
        "plan": "ceil floor gnu_step sysv_step tls_below tls_place within",
        "machine": "bare first_slot meaning",
    }),
    "temp": (39, {"tempfile": "fill temporary", "entropy": "gather", "checks": ("raw_errno allow_entropy window entropy_step template_span placeholders "
                              "letter name_letters replace open_flags retry")}),
    "timezone": (67, {"tzif": ("capacity read_be r_guard byte block layout time_at event_kind kind "
                                  "validate_events upper_bound historical_wall_band"), "": ("wall_to_utc peek digit low32 next_digit number skip off alpha designation parse_rule parse rule_text "
                          "floor_pair month_start leap month_length compat_weekday target_month_day "
                          "rule_local selected year_of transition_year same_tz add_offset unchanged answer rule_year summer_east")}),
    "civil": (34, {"": ("floor_pair split_day clock_fields weekday month_parts weekday_index month_index "
                        "two_digits in_tm_year normalized_secs write_year publish_time epoch_day month_of_ordinal "
                        "date_at decompose encode_fields fits_int32 legacy_year legacy_month __month_to_secs __year_to_secs "
                        "tm_at field output_tm __velc_tm_seconds __gmtime_r timegm")}),
    "fsmeta": (26, {"checks": ("raw_errno chown_number owner_arg needs_probe probe_success digit same_decimal "
                               "proc_fd fd_exec_retry fd_exec_errno nano timeval_pair timeval_unchecked utime_pair time_plan flush_number")}),
    "vector": (25, {"checks": ("raw_errno i64_word count_word floor32 offset_words positional_write retry_old "
                                "legacy_write_error dispatch2 normalize_select copy_timespec kernel_mask")}),
    "env": (28, {
        "decisions": ("name matches keep retain allocation append_size load put place Vector::new Vector::get Vector::count "
                      "Vector::first Vector::compact Vector::replace Vector::append Appended::publish assemble "
                      "Assembled::publish")}),
    "dup": (1, {"": "wide_request"}),
    "net_unit": (183, {
        "ether": "parse read_address write_address ether_line ether_ntohost ether_hostton",
        "sockets": "ret install_flags connected",
        "ip": "read_address write_text write4 write6 htons ntohs htonl ntohl",
        "wire": "decode16 decode32 encode16 encode32 load16 load32 ns_put16 ns_put32",
        "wire_names": "octets target skip usable label expand message",
        "sockmark":"mark_result at_mark",
        "query": "query_fields time_id plain finish_packet question now",
        "ether_checked": "octet upper hex_pair field_offset valid_delim end_ok",
        "legacy": "unpack_addr octet put_prefix lex_accept class_pair class_join read_dots read_address inet_makeaddr inet_lnaof inet_netof",
        "checks": ("raw_errno socket_fallback accept_fallback only_flags swap16 swap32 digit10 digit16 "
                   "decimal ipv4 hex_number group_slot expand_plan expand_slot expand_groups overlay_ipv4 "
                   "ipv6 zero_len compression append_at hex_ascii octet_dec text_put dotted_text "
                   "serialize4 serialize6 output_plan"),
        "wire_comp": "ascii_label text_marks pointer wire_marks label_equal matching extent wire_ref wire_image append_hint remember improved compress",
        "wire_records": "flags choose_index advance header_len record_start next_record following_index get16 get32 skip header layout kind tail spot publish_sections parse",
    }),
    "dirfd": (58, {
        "io": "break_query",
        "directory": "next dirfd telldir", "names": "Names::new Names::count Names::enlarge Names::push Names::discard Names::give",
        "scan": "get_plan selected finish_error collect",
        "lifecycle": ("initial descriptor position state discard refill advance take_close "
                      "seek_call seek_complete identity_call unsigned_id signed_id"),
        "checks": ("raw_errno clamp_dent_size dup_route dup_legacy_flags mode_is_dir mode_is_link "
                   "fifo_mode fetch little_u16 little_i64 record cursor_plan"),
    }),
    "getopt": (21, {
        "": ("required error_code next_index rotated_index mode selected reset_state short_position "
             "consume_cluster add_match option_class kind token_width prefix_kind occurs permute"),
    }),
    "linux": (64, {
        "path": "part saved directory getcwd Pending::left Pending::skip_slashes resolve realpath",
        "locks": "plan unlocked owner",
        "checks": ("error mmap_validate mremap_plan mmap_errno protect_pages fcntl_arg long_limit cwd_size "
                   "cwd_result extent symlink_step skip_slashes component_end parent_len leading_root "
                   "splice fcntl_plan ones8 affinity_count extra_conf memory_pages signal_stack legacy_conf sysinfo_plan prctl_words arch_prctl_words personality_words"),
    }),
    "stdio": (703, {
        "streams::stdio_ext": "setlinebuf setbuffer __fsetlocking __freadable __fwritable __flbf __fbufsize __fpending __freadahead __freading __fwriting __freadptr __freadptrinc __fseterr __fpurge borrow_buffer read_field",
        "sink": ("claim others none reach add_one add_bytes add_equal Array::new Array::over Array::cap Array::push Array::rest Array::store Array::store_equal "
                 "Array::widen Array::widen_equal send Target::room Target::is_stream Target::put_bytes Target::put_unit Target::put_equal "
                 "Out::limit Out::new Out::len Out::bytes Out::piece Out::unit Out::repeat Out::flood Out::fill Out::admits Out::release Out::terminate"),
        "stdio": ("Spec::read Spec::pad_word Spec::placed Spec::sign Spec::integer Spec::field numbered given_precision double double_parts long_double long_double_parts Spec::float_parts is_float address format word plan write render vsnprintf vsprintf"),
        "stdio::arguments": "Args::copy_from Args::distant fits_pointer fits_wide fits_byte units message save_count",
        "length": "length probe within skip_quiet",
        "reads": "wider longer moved enlarge take scan_view string_length Stream::next Stream::next_with Stream::unread Stream::scan_refill Stream::output Stream::output_any Stream::by_lines Stream::put_buffered Stream::byte_result Stream::send_byte Stream::put_byte Stream::put_with Stream::flush_pending Stream::put_string Stream::put_line Stream::text add_buffered add_byte read_delimited read_block",
        "stdio::monetary": "mon_width dim flags directive fill",
        "fragments": "leading_group next_group zero_groups aligned_rest hexadecimal",
        "fmtmsg": "boundary word token merge parse route select severity_index failed status",
        "stdio::wide_scan": ("width_digit set_contains disposition count_length text_extent text_growth text_room text_low "
                             "Spec::parse Set::parse Set::contains Input::unget Input::solid Stock::new Stock::reserve "
                             "Stock::publish Stock::write Stock::put Stock::drop clear release copy_own put_own Place::push Place::end text run"),
        "stdio::wide_print::wide_positional": ("Kind::code position_slot position_mode position_type_admits Plan::add Plan::add_spec Plan::complete "
                                               "sequential positions Access::new Access::argument Access::int Access::word Access::double_bits "
                                               "Access::long_double_bits Access::pointer"),
        "streams": "__fmodeflags setvbuf setbuf items partial write_count write_block overflow __velc_raw_fwrite __velc_raw_fputs __velc_raw_fputc __velc_raw_putc get_byte get_byte_with __velc_raw_fgetc getc_unlocked byte_guard put_held get_held fputc::shared fgetc_shared fputc putc fgetc getc __overflow",
        "streams::perror": "first next sep",
        "streams::err": "next_action signal_prefix signal_errno",
        "streams::wide_streams": ("decoder_width encode_count chunk_room wide_line_last encoded encode_piece Piece::add Piece::keep write_piece "
                                  "write_wide decode_byte next read_wide_line"),
        "stdio::wide_print": ("wide_byte wide_flag buffer_result rejected_pointer adjusted_count encoded_length takes_wchar extended_form "
                              "Source::accept Source::digit Source::peek Source::advance Source::digit_run Source::digits Source::argument_index Source::field "
                              "Source::directive Source::next_directive Directive::arg_kind Directive::resolve wchar piece number blanks "
                              "byte narrow_char long_char narrow_string wide_string span wide_format convert null_text to_array"),
        "streams::memstream": ("position available storage quotient product enlarge allocate resize "
                               "Fixed::new Fixed::seek Fixed::read Fixed::load Fixed::write Fixed::end "
                               "Growing::new Growing::seek Growing::reserve Growing::advance Growing::write Growing::put Growing::byte"),
        "streams::popen": "endpoints previous_close retry_wait reset_mask",
        "stream_lock": "attempt contend give_back abandon take_depth remaining_depth owner_id mark_waiter wake_needed tid tid_for Lock::acquire Lock::enter Lock::lower_depth Lock::leave Lock::hold Lock::hold_for Guard::finish elision alone end_elision note_threads",
        "float_fmt": ("round_up fp_slot round_hex hex_shift masked_flags signaling64 stack_alignment80 hex_discard80 rounded80 exponent80 "
                      "Repr::empty Repr::emit Repr::bytes_into Repr::bytes Repr::places Repr::name Repr::hex_text Repr::exponent is_upper hex_digit "
                      "raised carried render_hex wide_signaling_load render_into carried80 render80_into"),
        "compat_cvt": "significant fixed_precision general_precision zero_start is_digit finite digit_pos parse leading report give",
        "float80_decimal": "seed_split seed_limb shifted_limb binary_split halved_limb kept_limbs round_place residue decimal_carry limb_text decimal_shift64 decimal_shift decimal_cut has_seed_tail decimal_notation",
        "lines_math": "line_window spread equal_bytes first_equal delimiter_span whole_lines line_growth line_admits fresh_equal",
        "seek_math": "seek_origin relative tell_origin logical_position reopen_status",
        "buffer": ("received wanted store at before Buffer::new Buffer::replace Buffer::unbuffered Buffer::capacity "
                   "Buffer::reading Buffer::writing Buffer::unread Buffer::pending Buffer::room Buffer::hand_over "
                   "Buffer::stop_reading Buffer::stop_writing Buffer::start_reading Buffer::start_writing Buffer::window "
                   "Buffer::next Buffer::skip Buffer::take Buffer::push_one Buffer::push_back Buffer::put Buffer::append "
                   "Buffer::receive Buffer::send Buffer::receive_from Buffer::load Buffer::clear Buffer::add_one "
                   "Buffer::extend Buffer::peek"),
        "buffer_math": "read_front read_split write_step buffer_plan byte_orientation choose_orientation",
        "print_owned": "reserve_count finish",
        "format_grammar": ("scan_flags scan_literal scan_length conversion Input::new Input::again Input::peek Input::pop "
                           "Input::number Input::digits Input::flags Input::length Input::literal"),
        "vararg_verified": "gp_slot narrow",
        "stdio::narrow_wide": "route project ascii_byte fits length can_read letter item encoded character string",
        "stdio::pos_printf": ("digit_pos mask_slot complete kind_match exact_prefix register lane width_fits stores_count takes_errno takes_plain format_kind "
                              "is_digit position field directive preflight ignores_overflow replaces_overflow Marks::mark Marks::size Marks::add plan values "
                              "selected width_precision counts_precision render"),
        "output_bounds": ("append nul_at decimal_step star_width width_padding int_padding "
                          "signed_magnitude effective_precision render_digits digits_in decimal_scan str_len io_count mode_scan raw_mode_flags cached_line read_line"),
    }),
    "posix": (41, {"posix": "normalize_stat hand_over",
        "checks": ("rename_plan same_directory raw_errno error_raw stat_route statx_legacy statx_device statx_mask sleep_route readlink_len readlink_result "
                   "micros normal_ns current_times valid_or_special subsecond remainder previous_alarm utc_result bounded_field materialize timex_route adjtime_plan adjtime_split"),
    }),
    "wintparse": (43, {"scanner": "observe space decode digit_in leading prefix sign_bits scan", "":"space to_byte associate skip characters associate_projected finish store_end convert wcstol wcstoll wcstoimax wcstoul wcstoull wcstoumax"}),
    "intparse": (55, {
        "scanner": "observe space decode digit_in leading prefix sign_bits scan",
        "": "store_end report a64l l64a a64_digit a64_glyph a64_split a64_join a64_used a64_encode convert simple strtol strtoll strtoimax strtoul strtoull strtoumax atoi atol atoll",
    }),
}
# A permission may only appear from nothing where a trusted body says so.
conjured = {
    ("textdomain", "standalone"): 3,
    ("base", "errno"): 1,
    ("sem", "standalone"): 3, ("lock", "proof"): 1, ("lock", "sleeping"): 2, ("wait", "standalone"): 6, ("lock", "vm"): 1, ("lock", "seen"): 1,
    ("wait", "normal"): 1, ("wait", "owner"): 1, ("wait", "gate"): 2, ("thread", "rwlock"): 2,
    ("stdio", "stream_lock"): 1, ("thread_sync_extra", "standalone"): 5,
    ("base", "heap"): 1, ("regex", "chars"): 1, ("regex", "object"): 4, ("regex", "room"): 1,
    ("alloc", "allocator"): 1, ("iconv", "standalone"): 1, ("alloc", "block"): 1, ("alloc", "guarded"): 3, ("alloc", "memory"): 1, ("alloc", "pool"): 1, ("env", "decisions"): 3,
    ("stdio", "buffer"): 2, ("base", "caller"): 7, ("base", "auxv"): 2, ("base", "environment"): 2, ("scan", "text"): 2, ("bytes", "dup"): 1,
    ("stdio", "memstream"): 1, ("stdio", "sink"): 2, ("stdio", "reads"): 1, ("stdio", "narrow_wide"): 2, ("stdio", "wide_print"): 2,
    ("cat", "standalone"): 2, ("accounts", "records"): 1,
    ("ldso", "tables"): 3, ("ldso", "records"): 5, ("ldso", "shelf"): 3, ("ldso", "mapping"): 1,
    ("ldso", "stores"): 2, ("ldso", "audit"): 1,
    ("aio", "list"): 8, ("aio", "standalone"): 3, ("spawn", "actions"): 3, ("avl", "tree"): 6, ("search", "table"): 5,
}
trust = {
    ("civil", "standalone"): {"utc_name"},
    # The memory at the address of `errno`, and what only the allocator knows of a block.
    ("base", "errno"): {"Mine", "place", "load", "store"},
    ("base", "raw"): {"current_tp", "set_errno"},
    ("base", "mod"): {"native_tp", "record_base"},
    ("base", "plain"): {"open_call", "close_on_exec"},
    # The C caller's promise and its memory, one address, what the kernel does and
    # cancellation.
    ("sem", "standalone"): {"live", "fresh", "place", "store", "deadline", "word", "kernel_wait", "kernel_wake",
                            "cancel_state", "cancellation_point", "caller", "pause"},
    ("sem", "shared"): {"Call"},  # one call of one thread
    # The same for the locks. `Permission` is the right to change one word, and
    # `Queue` is the kernel's list of the threads that sleep on it.
    ("lock", "futex"): {"Queue", "kernel_wait", "kernel_wake"},
    ("lock", "word"): {"exchange", "exchange_weak", "swap", "recalled", "Permission"},
    ("lock", "proof"): {"live_marked"},
    ("lock", "sleeping"): {"pause", "live_signed", "pack", "borrow_guard_key"},
    ("lock", "vm"): {"words"},
    # Memory that is written by the only thread, or by the owner of the lock beside it.
    ("base", "alone"): {"Alone", "claim", "Settled", "new", "get", "set"},
    # The vectors that the kernel puts on the first stack, and the environment of the program.
    ("base", "auxv"): {"Slots", "Pairs", "slots", "pairs", "present", "read_pair"},
    ("base", "environment"): {"Text", "Vector", "string", "environ", "read_byte", "record"},
    ("lock", "locked"): {"Inside", "new", "open", "open_alone"},
    ("random", "standalone"): {"first"},  # the address of a static object
    # An array of atomics with an index in the record of a thread: this one, and all threads.
    ("thread", "keys"): {"Place", "place", "value", "set_value", "empty", "mark", "marked", "forget", "End", "end", "deletions", "function", "open", "close"},
    ("thread_sync_extra", "standalone"): {"live_once", "Init", "call", "relax", "live_spin", "live_barrier", "doze", "rouse", "name_of"},
    ("thread", "rwlock"): {"live", "address", "deadline_of", "pause"},
    ("wait", "normal"): {"live", "address", "relax", "thread", "swap_at", "forget"},
    # What one thread has seen, and atomic operations with what their orders pass on to
    # other threads.
    ("lock", "seen"): {"Eyes", "Hand", "comer", "exchange", "exchange_weak", "swap", "add_one", "subtract_one", "latest", "read", "write"},
    # The list of a thread, of which the kernel reads the pending entry, and its queue.
    # The load that finds the owner of a mutex, its count of locks, and the number of a thread.
    ("wait", "owner"): {"look", "me", "depth"},
    ("wait", "robust"): {"own_list", "announce", "address", "call", "hand_over"},
    ("wait", "pi"): {"hand_over"},
    # The kernel, a copy, one address, and
    # what the orders of the atomics give to the thread that finds something:
    # the state in `guarded.rs` behind its lock, `Drawer` and `Berth`.
    ("alloc", "allocator"): {"Drawer", "empty", "take", "put"},
    ("alloc", "block"): {"remap"},
    ("alloc", "guarded"): {"Cell", "new", "check_out", "join"},
    ("alloc", "memory"): {"Extent", "map", "unmap", "zero", "copy"},
    ("alloc", "pool"): {"new", "address", "Berth", "look", "fill", "task"},
    # A live condition of the C caller, whose promise is used up for the right to use it until the wait lets the mutex go.
    ("wait", "gate"): {"live", "Promise"},
    ("wait", "queue"): {"Root"},  # an end of the list, in the memory of a condition
    # Two operations on memory that others may take away afterwards.
    ("wait", "cond"): {"store_at", "subtract_at"},
    # Images as the kernel mapped them, address space that nobody else has, and C strings.
    ("temp", "entropy"): {"kernel_fill"},
    # errno, the string of the C caller, open and mkdir.
    ("temp", "tempfile"): {"writable", "attempt"},
    ("aio", "standalone"): {"Aiocb"},  # an opaque name for the control block of the C caller
    # malloc and free, the control blocks and the function of the C caller, and the thread that gets a batch.
    ("aio", "list"): {"Operation", "Notice", "obtain", "release", "outcome", "sleep", "begin", "delegate", "notify"},
    # Bytes of a buffer or a new block, the path of the C caller, getcwd and readlink.
    ("linux", "path"): {"put", "place", "shift", "named", "ask_directory", "read_link", "fill"},
    # An ioctl that gives a number, and the start of an array.
    ("termios", "standalone"): {"get_ioc", "front"},
    # An array of the call, getgrouplist, and the change in every thread.
    ("setxid", "standalone"): {"ask", "assign", "ask_array", "assign_array"},
    # The memory that malloc gives, the object of the C caller, and its list.
    ("spawn", "actions"): {"Actions", "obtain", "release", "kept", "lent"},
    # System calls, and what execve takes. The child uses nothing else.
    ("spawn", "child"): {"ask", "handled", "handler", "set_handler", "open", "chdir", "set_mask", "search", "execute"},
    # The functions of the C caller, and its tree.
    ("avl", "order"): {"Order", "compare", "Calls", "visit", "Heir", "take"},
    ("avl", "tree"): {"kept", "lent", "seen", "given"},
    # errno, a string, calloc, the object of the C caller and its table.
    ("search", "table"): {"Lent", "lend", "key", "zeroed", "field", "kept"},
    # The array of the C caller, and its function that compares.
    ("search", "array"): {"Test", "matches", "store"},
    # errno, directory streams, stat, chdir, a descriptor, and the function of the C caller.
    ("ftw", "system"): {"Dir", "open", "read", "status", "tell", "seek", "close", "look", "enter", "enter_root",
                        "Here", "new", "go_back", "leave", "Callback", "visit"},
    ("thread", "jump"): {"kernel_mask", "resume"},
    ("boot", "lib"): {"header", "program", "dynamic", "relocation", "packed", "adjust", "publish", "seal"},
    ("bytes", "dup"): {"allocate"},
    ("env","decisions"): {"environment", "enlarge"},  # what environ has, and realloc
    ("base", "vdso"): {"load"},  # one byte at a proven offset of the kernel's image; its contract promises nothing
    ("base", "heap"): {"obtain", "resize", "release"},  # C malloc, realloc and free with the promises of the allocator
    ("regex", "object"): {"fields", "kept", "lent"},  # the regex_t of the C caller, before and after regcomp
    ("regex", "room"): {"lend"},  # an array of the C caller
    ("regex", "chars"): {"string", "class_of"},  # the subject of the C caller, and wctype
    ("resolver", "name"): {"characters", "expand"},  # calls of C: mbstowcs, and dn_expand of the net unit
    # Other calls of C: inet_aton, inet_pton and if_nametoindex; res_mkquery and the
    # slot of h_errno.
    ("resolver", "conf"): {"read_ipv4", "read_ipv6", "index_of"},
    ("resolver", "query"): {"set_h_errno", "encode"},
    ("accounts", "records"): {"given", "bytes"},  # the block of a line
    ("resolver", "hostent"): {"by_name", "by_address"},  # the reentrant lookups
    ("resolver", "transport"): {"guarded"},  # run, between the push and the pop of the cancellation cleanup
    ("resolver", "kernel"): {"cancelability", "last_error", "set_error", "clock", "new_socket", "give_up", "set_option",
                             "bind_to", "connect_to", "send_to", "receive_from", "send_two", "receive_two", "own_address",
                             "wait", "open", "read", "close_file"},
    # inet_ntop and if_indextoname, the lookups of the resolver unit, and the
    # calls that ask the kernel for a way to an address.
    ("netdb", "standalone"): {"look_up", "reverse_name", "write_address", "interface", "datagrams",
                              "cancelability", "connect_to", "discard"},
    ("netdb", "service"): {"unsigned", "signed"},  # strtoul and strtol
    ("netdb", "local"): {"open_file", "fill", "close_file"},  # /etc/services
    # The struct tm of the C caller, timegm, constant C strings, and the texts of
    # locales and time zones.
    ("strftime", "standalone"): {"get", "offset", "zone", "seconds_of", "Key", "DAYS", "MONTHS", "HALVES",
                                 "FORMATS", "words", "own_format"},
    ("strftime", "wide"): {"parse", "widen"},  # wcstoul and mbstowcs
    # Arrays and strings of the C caller, memcpy, an array that is known to have values,
    # a slice as rights and rights as a slice.
    ("base", "caller"): {"ptr_add", "read_volatile_byte", "lend", "lend_valued", "show", "prefix", "own_string", "cells_of", "slice_of", "over", "slice", "first", "filled", "copy", "array"},
    # errno, the argument list, the objects it names, and the stream.
    ("scan", "lib"): {"errno", "Args", "next", "again", "promised", "Stream", "refill"},
    # The storage of an item, the array of the C caller, and mbrtowc.
    ("scan", "text"): {"Block", "enlarge", "give_back", "Array", "array", "claim", "feed", "complete"},
    ("scan", "real"): {"room", "joined", "long_double", "narrower"},  # storage without a value, and velc-strtod
    # Directory streams, fnmatch, a copied component, the kind of a file, and the
    # function of the C caller.
    ("glob", "system"): {"Dir", "Pattern", "open", "read", "close", "new", "matches", "free", "mode", "there", "Handler", "ask"},
    ("dirfd", "io"): {"entries"},  # getdents64
    ("dirfd", "names"): {"Copied", "new", "free"},  # a copy of a record, from malloc to free
    ("dirfd", "scan"): {"Choice", "takes"},  # the function of the C caller
    # 16 bytes at once on AArch64.
    ("mb", "wide16_aarch64"): {"odd_marks", "zero_marks", "widen", "widen8", "widen4"},
    # Files and mappings of the kernel, errno, and the handle that a C caller has.
    ("cat", "standalone"): {"err", "e", "open_file", "close_file", "status", "fill", "Mapping", "region", "body", "protect",
                            "unmap", "given", "contents"},
    # The unit mo, and malloc and free with the only right to a block.
    ("cat", "gettext"): {"translation", "Block", "bytes", "bytes_mut", "block", "discard"},
    ("textdomain", "standalone"): {"registered_domain", "published", "messages", "current", "source", "allocate", "long_name", "install"},
    ("execpath", "standalone"): {"start"},  # execve
    ("procfd", "standalone"): {"terminal", "target", "places"},  # isatty, readlink, stat and fstat
    ("msg", "standalone"): {"send_one", "clear_pads"},  # one element of the array of the C caller
    ("net_unit", "query"): {"clock"},  # clock_gettime
    ("net_unit", "ether"): {"octet_at"},  # an octet of the C caller
    ("net_unit", "legacy"): {"unsigned"},  # strtoul
    ("net_unit", "sockmark"): {"ask"},  # ioctl
    # fcntl with a number, and socketpair.
    ("net_unit", "sockets"): {"control", "new_pair"},
    ("glob", "standalone"): {"wordfree_release_slot"},  # one C slot load + native free; allocation/lifetime is caller-owned
    # The promises of a C caller about its memory, C functions and the kernel.
    ("stdio", "buffer"): {"lend", "given", "valued", "copy", "copy_within", "zero", "kernel_read", "kernel_readv",
                          "kernel_writev", "Reader", "call", "lent"},
    ("stdio", "memstream"): {"allocate", "resize"},
    # The array of a printf, memset, the stream behind it, and errno.
    ("stdio", "sink"): {"Grant", "grant", "whole", "printed", "set_bytes", "send_wide", "broken", "started", "last_error"},
    ("stdio", "stdio"): {"decimal", "long_decimal"},  # floating output in decimal
    ("math", "representation"): {"encode_transport32", "decode_binary32", "encode_transport64", "decode_binary64"},  # H1
    ("base", "fp"): {"rint64", "rint32", "to_i64_64", "to_i64_32", "round_i64_64", "round_i64_32",
                       "max64", "min64", "max32", "min32"},  # H7, H9
    ("math", "rounding"): {"mx_round64", "mx_round32"},  # H8
    ("thread_unit", "standalone"): {"current_record"},  # E13
    ("math", "decomp_sse"): {"fp_effect32", "fp_effect64"},  # H2
    ("bytes", "scale"): {"arm_scale_step32", "arm_scale_step64"},  # H3
    ("cpuclock", "standalone"): {"convert_elapsed"},  # H4
    ("wctype", "standalone"): {"map_or_case"},  # O1
    ("intparse", "standalone"): {"l64a_buffer_address", "store_digit"},  # H6, M11
    ("os", "rng"): {"store_seed"},  # M11
    ("bytes", "fenv"): {"install_fenv_image_x86"},  # H5
    # The rounding of the floating point unit, and the exceptions that it records.
    ("stdio", "float_fmt"): {"rounding", "raise_hex_flags_masked", "wide_signaling_load", "raise80_invalid"},
    # The argument list, strerror, and bytes that have a value as a slice.
    ("stdio", "arguments"): {"Args", "again", "int", "word", "pointer", "double_bits", "long_double_bits", "error_text", "promised"},
    # The wide string of %ls and the multibyte one of %s, each while the precision asks
    # for more; wctomb, mbrtowc, wcrtomb, btowc, strchr and wcschr; errno; and
    # numbers on their way to a stream.
    ("stdio", "narrow_wide"): {"Here", "locale", "letters", "write_char", "last_error"},
    # The block of a line, realloc, and the stream: ungetc, flags and errno, the backend.
    ("stdio", "reads"): {"Block", "block", "resize", "Stream", "new", "buffer", "underflow", "start", "line_byte", "send", "refuse", "to_read", "pull"},
    # iswspace, wctomb and errno; the stream or string of a wide scanf and the scanner of
    # numbers; the blocks of its %m.
    ("stdio", "wide_scan"): {"space", "encode", "no_memory", "Input", "new", "get", "back_byte", "back_wide", "number", "Block", "enlarge", "give_back"},
    # wctomb, mbrtowc and errno; the encoding and the flags of the locked stream, and its output.
    ("stdio", "wide_streams"): {"encode", "decode", "illegal", "is_utf", "orient", "broken", "continues"},
    ("stdio", "pos_printf"): {"has_dollar"},
    ("stdio", "wide_print"): {"Letters", "letters", "letter", "single", "decode", "encodable", "widened", "collected",
                              "no_pointer"},
    ("stdio", "wide_positional"): {"has_dollar"},
    ("stdio", "output_bounds"): {"ExFile"},
    ("stdio", "streams"): {"file_lock"},
    ("stdio", "stdio_ext"): {"null_storage"},  # O13: thin pointer null test
    ("stdio", "stream_lock"): {"cached_tid", "kernel_tid"},
    # A literal, errno, the statics of functions that C calls not reentrant, and the units of the other methods.
    ("crypt", "common"): {"failed"},
    ("crypt", "des"): {"stored", "store"},
    ("crypt", "standalone"): {"shared", "elsewhere"},
    # What musl takes for granted as well: the tables of a mapped object, records
    # that the kernel or the static linker made, C strings.
    ("ldso", "tables"): {"image", "image_with", "string"},
    ("ldso", "records"): {"vector", "vector_mut", "process", "words", "headers"},
    ("ldso", "relr"): {"adjust", "settle"},
    ("ldso", "stores"): {"target", "source"},
    ("ldso", "shelf"): {"Block", "cells", "over", "all", "give"},  # the allocator, or cells that the caller gives away
    # The kernel: read, pread, mmap, munmap, mprotect, each at a proven place.
    ("ldso", "mapping"): {"Space", "last_error", "read_head", "read_on", "read_at", "reserve", "replace",
                          "clear", "word", "open_up", "unmap", "file_size", "open", "program_path"},
    # x86-64 only: a mapped file has the memory that its headers describe.
    ("ldso", "audit"): {"Memory", "row", "memory"},
}


# All functions of velc-lock with a proof, but no `spec fn` and nothing that is trusted.
LOCKS = (
    "locked::Held::leave locked::Held::state_mut locked::Locked::enter locked::Locked::enter_leaf locked::Locked::if_alone "
    "threads::Mode::sample threads::Mode::threaded seen::bare "
    "pocket::Pocket::new pocket::Pocket::take pocket::Pocket::put "
    "seen::everywhere sleeping::Lock::acquire sleeping::Lock::release sleeping::Lock::try_acquire sleeping::attempt "
    "sleeping::Lock::with_storage sleeping::Key::take_storage sleeping::Key::put_storage "
    "sleeping::for_all_threads sleeping::give_back sleeping::on_return sleeping::on_sleep sleeping::park "
    "sleeping::proof::arrive sleeping::proof::arrive_in_crowd "
    "sleeping::proof::crowd::follow_crowd sleeping::proof::crowd::on_announce "
    "sleeping::proof::crowd::on_crowd_return sleeping::proof::crowd::on_crowd_sleep "
    "sleeping::proof::crowd::on_crowd_wake sleeping::proof::crowd::on_enter sleeping::proof::crowd::on_exit "
    "sleeping::proof::crowd::open_crowd sleeping::proof::crowd::recall "
    "sleeping::proof::crowd_steps::crowd_stays_calm sleeping::proof::crowd_steps::done_for_ever "
    "sleeping::proof::futex::ticket sleeping::proof::history::History::begin "
    "sleeping::proof::history::History::follow sleeping::proof::history::History::remember "
    "sleeping::proof::ledger::Entry::associative sleeping::proof::ledger::Entry::commutative "
    "sleeping::proof::ledger::Entry::op_unit sleeping::proof::ledger::Entry::unit_valid "
    "sleeping::proof::ledger::Entry::valid_op sleeping::proof::ledger::new_book sleeping::proof::ledger::no_share "
    "sleeping::proof::ledger::settle sleeping::proof::shared::advance sleeping::proof::shared::on_claim "
    "sleeping::proof::shared::on_release sleeping::proof::shared::on_return sleeping::proof::shared::on_sleep "
    "sleeping::proof::shared::on_take sleeping::proof::shared::on_wake sleeping::proof::shared::open_lock "
    "sleeping::proof::shared::restock sleeping::proof::steps::step_is_sound sleeping::proof::told "
    "sleeping::proof::view::Transfer::prepare sleeping::proof::view::Transfer::open sleeping::proof::view::Transfer::sent_right "
    "sleeping::proof::view::At::initial sleeping::proof::view::At::open_acquired sleeping::proof::view::At::open_recalled "
    "sleeping::proof::view::ReleaseRead::empty "
    "sleeping::proof::view::Staged::stage sleeping::proof::view::Staged::publish "
    "sleeping::proof::word::signed::glance sleeping::proof::word::signed::observe "
    "sleeping::proof::word::unsigned::glance sleeping::proof::word::unsigned::observe sleeping::queue "
    "sleeping::unpark sleeping::wait vm::enter vm::guests::for_all_threads vm::guests::on_come vm::guests::on_count "
    "vm::guests::on_counted vm::guests::on_empty vm::guests::on_enter vm::guests::on_go vm::guests::on_inside "
    "vm::guests::on_leave vm::guests::on_nobody vm::guests::on_rest vm::guests::on_rise vm::guests::on_wake "
    "vm::guests::open_count vm::leave vm::look vm::rest vm::tell vm::wait vm::wait_for "
)
# The crates that units import, and the shared folders that they have for now. All of these words have to be
# recorded for each file, so that nothing trusted comes in with a move or later; a file without a row has none.
WORDS = re.compile(r"verifier::\w+|\w*assume\w*|\badmit\b|\b(?:axiom|uninterp)\b|\bexternal\w*|\bunsafe\b|\bextern\b|\w*asm!|\binclude\w*!|"
                   r"\btransmute\w*|\b(?:no_mangle|export_name|link_section|link_name)\b")
crate_words = {
    "velc-net/src/protocol.rs": {"unsafe": 18},
    "velc-c/src/netdb.rs": {"unsafe": 16, "no_mangle": 6, "extern": 6},
    "velc-misc/src/subopt.rs": {"unsafe": 1},
    "velc-c/src/stdlib.rs": {"verifier::assume_unsupported_attributes": 4, "unsafe": 40, "no_mangle": 15, "extern": 15, "link_section": 1},
    "velc-text/src/domain.rs": {"verifier::type_invariant": 1},
    "velc-text/src/mo.rs": {"unsafe": 7},
    "velc-c/src/libintl.rs": {"global_asm!": 1, "unsafe": 6, "no_mangle": 2, "extern": 2},
    "velc-thread/src/cancel.rs": {"unsafe": 12, "transmute": 1, "extern": 3, "no_mangle": 2, "asm!": 2, "global_asm!": 3, "include_str!": 2},
    "velc-thread/src/keys.rs": {"verifier::external_body": 14, "unsafe": 16, "transmute": 1, "extern": 2, "asm!": 1, "global_asm!": 1, "no_mangle": 1},
    "velc-thread/src/attributes.rs": {"unsafe": 2, "asm!": 1},
    "velc-thread/src/mask.rs": {"unsafe": 41, "asm!": 1},
    "velc-thread/src/sigwait.rs": {"unsafe": 8},
    "velc-thread/src/process.rs": {"unsafe": 4, "extern": 1, "global_asm!": 1, "export_name": 1},
    "velc-os/src/rng.rs": {"unsafe": 22, "asm!": 1, "verifier::exec_allows_no_decreases_clause": 1, "verifier::external_body": 1},
    "velc-thread/src/jump.rs": {"verifier::external_body": 2, "unsafe": 5, "asm!": 1, "extern": 1},
    "velc-c/src/setjmp.rs": {"unsafe": 6, "extern": 2, "no_mangle": 2, "verifier::assume_unsupported_attributes": 2, "global_asm!": 2, "include_str!": 2},
    "velc-thread/src/signal.rs": {"unsafe": 31, "extern": 2, "global_asm!": 2, "asm!": 5, "no_mangle": 3, "assume_init": 1},
    "velc-c/src/signal.rs": {"unsafe": 69, "extern": 31, "no_mangle": 31, "global_asm!": 1, "verifier::assume_unsupported_attributes": 2},
    "velc-thread/src/rwlock.rs": {"unsafe": 11, "verifier::external_body": 4, "assume_new": 2,
                                 "verifier::exec_allows_no_decreases_clause": 2, "asm!": 1},
    "velc-c/src/pthread.rs": {"unsafe": 85, "extern": 56, "no_mangle": 56, "global_asm!": 3, "link_section": 11,
                              "verifier::assume_unsupported_attributes": 42},
    "velc-c/src/threads.rs": {"unsafe": 5, "extern": 3, "no_mangle": 3},
    "velc-thread/src/cancel_state.rs": {"unsafe": 4},  # initialize a new record and reset the lock after fork
    # What a C caller promises about its memory. `arch/mod.rs`: barrier, TLS read and pointer subtraction.
    "velc-base/src/caller.rs": {"verifier::type_invariant": 3, "unsafe": 42, "verifier::external_body": 15,
                                 "uninterp": 1, "assume_new": 9, "asm!": 1},
    "velc-base/src/plain.rs": {"unsafe": 10, "verifier::external_body": 2},
    "velc-c/src/fcntl.rs": {"unsafe": 3, "global_asm!": 1, "verifier::assume_unsupported_attributes": 1, "no_mangle": 1, "extern": 1},
    "velc-c/src/unistd.rs": {"unsafe": 8, "no_mangle": 3, "extern": 3, "global_asm!": 1},
    "velc-base/src/raw.rs": {"unsafe": 11, "asm!": 1, "verifier::external_body": 2, "no_mangle": 1},
    "velc-c/src/errno.rs": {"verifier::assume_unsupported_attributes": 1, "unsafe": 1, "no_mangle": 1, "extern": 1},
    "velc-base/src/gate.rs": {"unsafe": 4, "asm!": 1},  # one instruction
    # the right of the only thread, and what is written with it
    "velc-base/src/alone.rs": {"verifier::external_body": 6, "unsafe": 6, "verifier::reject_recursive_types": 1},
    # the auxiliary vector and the environment: what start.S and the C caller promise, and one read each
    "velc-base/src/auxv.rs": {"verifier::external_body": 6, "uninterp": 4, "unsafe": 16, "assume_new": 2},
    "velc-base/src/environment.rs": {"verifier::external_body": 6, "uninterp": 4, "unsafe": 20, "assume_new": 2, "no_mangle": 1, "global_asm!": 1},
    "velc-base/src/program_name.rs": {"unsafe": 6, "no_mangle": 2, "global_asm!": 1},
    "velc-c/src/auxv.rs": {"global_asm!": 1, "unsafe": 1, "no_mangle": 1, "extern": 1},
    # The clock: the memory of the caller, and the image and the function of the kernel.
    "velc-base/src/clock.rs": {"unsafe": 7},
    "velc-base/src/vdso.rs": {"unsafe": 42, "extern": 1, "verifier::external_body": 1, "transmute": 1},
    # malloc, realloc and free of C with their promises, and the arrays in their blocks
    "velc-base/src/heap.rs": {"unsafe": 13, "extern": 1, "verifier::external_body": 3, "assume_new": 1},
    "velc-base/src/block.rs": {"unsafe": 2},
    "velc-base/src/buffer.rs": {"verifier::type_invariant": 1, "unsafe": 9},
    "velc-base/src/translate.rs": {"unsafe": 3, "extern": 1, "global_asm!": 2},  # the hook of the locales, and its default
    "velc-base/src/arch/mod.rs": {"unsafe": 5, "asm!": 2, "verifier::external_body": 2},
    "velc-base/src/arch/fp.rs": {"unsafe": 18, "asm!": 18, "verifier::external_body": 10},
    "velc-base/src/arch/syscall.rs": {"unsafe": 6, "asm!": 1},  # svc, and the timeval of a select
    "velc-base/src/arch/valist.rs": {"unsafe": 9},  # the arguments of a C caller
    # malloc, and the string that is written into its block
    "velc-bytes/src/dup.rs": {"unsafe": 8, "extern": 1, "verifier::external_body": 1, "assume_new": 1},
    "velc-bytes/src/fenv.rs": {"unsafe": 20, "asm!": 8, "verifier::external_body": 1},
    "velc-bytes/src/fenv_aarch64.rs": {"unsafe": 12},
    "velc-bytes/src/scale.rs": {"unsafe": 4, "asm!": 4, "verifier::external_body": 2, "uninterp": 2},
    "velc-bytes/src/scans.rs": {"unsafe": 2},
    # C arrays of wide characters, with the copies that the compiler knows
    "velc-bytes/src/wmem.rs": {"unsafe": 11, "extern": 2},
    # The C names. An entry is a name for the linker and one call.
    "velc-c/src/complex.rs": {"unsafe": 20, "no_mangle": 17, "extern": 18, "global_asm!": 1, "include_str!": 1,
                              "verifier::assume_unsupported_attributes": 8},
    "velc-c/src/fenv.rs": {"unsafe": 24, "no_mangle": 12, "extern": 12},
    "velc-c/src/fenv_x86_entry.rs": {"verifier::assume_unsupported_attributes": 1, "unsafe": 3, "no_mangle": 1, "extern": 1},
    "velc-c/src/quotient_entry.rs": {"unsafe": 4, "no_mangle": 1, "extern": 1},
    "velc-c/src/math.rs": {"verifier::assume_unsupported_attributes": 8, "unsafe": 85, "no_mangle": 66, "extern": 83, "global_asm!": 14, "include_str!": 10, "asm!": 1},
    "velc-c/src/string.rs": {"verifier::assume_unsupported_attributes": 2, "unsafe": 6, "no_mangle": 2, "extern": 2},
    "velc-c/src/wchar.rs": {"verifier::assume_unsupported_attributes": 2, "unsafe": 15, "no_mangle": 5, "extern": 5},
    "velc-boot/src/lib.rs": {"unsafe": 39, "verifier::external_body": 8, "asm!": 1, "global_asm!": 1, "no_mangle": 1, "extern": 1},
    # malloc and its relatives: ten names, and the drawers of whole mappings that wait for the next call
    "velc-alloc/src/allocator.rs": {"unsafe": 28, "extern": 12, "verifier::external_body": 4, "uninterp": 1, "assume_new": 1,
                                    "verifier::assume_unsupported_attributes": 4, "export_name": 10, "link_section": 1},
    "velc-alloc/src/block.rs": {"verifier::external_body": 1, "unsafe": 1, "asm!": 1, "assume_new": 1},  # mremap
    "velc-alloc/src/guarded.rs": {"unsafe": 6, "extern": 1, "verifier::external_body": 4, "verifier::type_invariant": 1, "uninterp": 2, "assume_new": 3},
    "velc-alloc/src/lib.rs": {"global_asm!": 1, "unsafe": 1, "extern": 1, "link_name": 3},  # includes test-only realloc
    # the memory of a mapping, the two calls for it, and two instructions that fill and copy
    "velc-alloc/src/memory.rs": {"verifier::external_body": 5, "uninterp": 2, "unsafe": 4, "asm!": 2, "assume_new": 1},
    # the addresses of the classes and the number of the thread
    "velc-alloc/src/pool.rs": {"verifier::type_invariant": 1, "verifier::external_body": 6, "assume_new": 1, "uninterp": 1, "unsafe": 5, "asm!": 1,
                               "no_mangle": 1, "extern": 1, "global_asm!": 1},
    # The contracts between units. The base exports the entry macros.
    "velc-base/src/errno.rs": {"verifier::external_body": 4, "uninterp": 1, "assume_new": 1, "unsafe": 2, "verifier::type_invariant": 1},
    "velc-base/src/contracts.rs": {"unsafe": 6, "extern": 6, "assume_specification": 3},
    "velc-base/src/words.rs": {"uninterp": 2},
    # the line of the kernel and its two calls, which a unit makes with a macro
    "velc-lock/src/futex.rs": {"verifier::external_body": 3, "uninterp": 3, "verifier::atomic": 1, "verifier::loop_isolation": 3},
    # the state behind a lock
    "velc-lock/src/locked.rs": {"verifier::external_body": 4, "verifier::reject_recursive_types": 4, "verifier::type_invariant": 1, "unsafe": 10},
    # the one state of a word that is a lock
    "velc-lock/src/pocket.rs": {"verifier::reject_recursive_types": 1},
    "velc-lock/src/proof.rs": {"verifier::external_body": 1, "assume_new": 1},
    # what a thread has seen, the thread itself, and the atomic operations that say so
    "velc-lock/src/seen.rs": {"verifier::external_body": 11, "uninterp": 7, "unsafe": 1, "assume_new": 2, "verifier::atomic": 8},
    # a pause, the futex call, and a lock that stays closed beyond a call
    "velc-lock/src/sleeping.rs": {"verifier::external_body": 4, "verifier::exec_allows_no_decreases_clause": 1, "uninterp": 1, "unsafe": 5, "assume_new": 2, "asm!": 2},
    # the list of the threads, their number and the mode, which no proof has
    "velc-lock/src/threads.rs": {"unsafe": 8},
    # the two words and the futex call
    "velc-lock/src/vm.rs": {"unsafe": 2, "uninterp": 1, "verifier::external_body": 1, "assume_new": 1, "verifier::exec_allows_no_decreases_clause": 1, "verifier::loop_isolation": 1, "asm!": 2},
    # the atomic operations, for each type of word
    # The shared math folder: only bits is compiled both ways.
    "velc-math/src/adjacent80.rs": {"global_asm!": 1, "include_str!": 1, "unsafe": 2, "no_mangle": 2, "extern": 2},
    "velc-math/src/cbrt.rs": {"unsafe": 7, "asm!": 5, "no_mangle": 2, "extern": 2},
    "velc-math/src/core.rs": {"verifier::assume_unsupported_attributes": 10, "unsafe": 10, "no_mangle": 10, "extern": 10},
    "velc-math/src/representation.rs": {"verifier::external_body": 4, "unsafe": 2, "asm!": 2},
    "velc-math/src/decomp.rs": {"verifier::assume_unsupported_attributes": 8, "unsafe": 24, "no_mangle": 15, "extern": 15, "asm!": 1},
    "velc-math/src/decomp_sse.rs": {"uninterp": 2, "verifier::external_body": 2, "unsafe": 2, "asm!": 16},
    "velc-math/src/hypot.rs": {"unsafe": 7, "asm!": 5, "no_mangle": 2, "extern": 2},
    "velc-math/src/inverse.rs": {"unsafe": 4, "asm!": 2, "no_mangle": 2, "extern": 2},
    "velc-math/src/inverse32.rs": {"unsafe": 8, "asm!": 6, "no_mangle": 2, "extern": 2},
    "velc-math/src/logbase.rs": {"unsafe": 9, "asm!": 5, "no_mangle": 4, "extern": 4},
    "velc-math/src/near.rs": {"unsafe": 10, "asm!": 6, "no_mangle": 4, "extern": 4},
    "velc-math/src/rounding.rs": {"unsafe": 34, "asm!": 10, "no_mangle": 18, "extern": 18, "link_section": 6,
                                 "verifier::external_body": 2, "verifier::assume_unsupported_attributes": 4},
    "velc-math/src/rounding_aarch64.rs": {"unsafe": 17, "no_mangle": 9, "extern": 9, "link_section": 8,
                                         "verifier::assume_unsupported_attributes": 8},
    "velc-math/src/atan.rs": {"unsafe": 2, "asm!": 2},
    "velc-math/src/atan32.rs": {"unsafe": 2, "asm!": 2},
    "velc-math/src/complex.rs": {"extern": 1},
    "velc-math/src/csqrt.rs": {"unsafe": 5, "asm!": 5},
    "velc-math/src/exp.rs": {"unsafe": 3, "asm!": 3},
    "velc-math/src/float32.rs": {"unsafe": 10, "asm!": 10},
    "velc-math/src/float32/powf.rs": {"unsafe": 1, "asm!": 1},
    "velc-math/src/fma64.rs": {"unsafe": 3, "asm!": 3},
    "velc-math/src/fmaf.rs": {"unsafe": 4, "asm!": 3},
    "velc-math/src/hyper.rs": {"unsafe": 6, "asm!": 6},
    "velc-math/src/invhyper.rs": {"unsafe": 4, "asm!": 4},
    "velc-math/src/log.rs": {"unsafe": 4, "asm!": 4},
    "velc-math/src/pow.rs": {"unsafe": 2, "asm!": 2},
    "velc-math/src/fmod.rs": {"unsafe": 4, "asm!": 4},
    "velc-math/src/remquo.rs": {"unsafe": 4, "asm!": 4},
    "velc-c/src/trig80.rs": {"global_asm!": 5, "include_str!": 5},
    "velc-math/src/trig80.rs": {"unsafe": 10, "asm!": 5, "extern": 4},
    "velc-math/src/trig.rs": {"unsafe": 12, "asm!": 6},
    "velc-math/src/trig32.rs": {"unsafe": 18, "asm!": 11},
    "velc-math/src/trig32/tanf.rs": {"unsafe": 1, "asm!": 1},
    "velc-math/src/sqrt.rs": {"unsafe": 2, "asm!": 2},
    "velc-math/src/scalb.rs": {"unsafe": 5, "asm!": 5},
    "velc-math/src/selection.rs": {"unsafe": 12, "asm!": 6, "no_mangle": 6, "extern": 6},
    "velc-math/src/selection_aarch64.rs": {"unsafe": 5, "no_mangle": 5, "extern": 5,
                                           "verifier::assume_unsupported_attributes": 4},
    "velc-math/src/toward.rs": {"global_asm!": 1, "include_str!": 1, "unsafe": 9, "no_mangle": 1, "extern": 1, "asm!": 6},
    "velc-lock/src/view.rs": {"uninterp": 1},  # the first write of an RMW suffix
    "velc-lock/src/word.rs": {"uninterp": 6, "verifier::external_body": 5, "verifier::atomic": 4, "assume_new": 1},
}
# Of each crate and machine: how many items are proved at least, and some of them.
# The memory of a C caller, which the entries of most units use.
CALLER = "caller::Room::copy caller::Room::copy_at caller::Room::get caller::Room::new caller::Room::of caller::Room::over caller::Room::pointers caller::Room::set caller::Room::split caller::Room::spot caller::Span::address caller::Span::advance caller::Span::item caller::Span::limits caller::Span::new caller::Span::room caller::Text::again caller::Text::bytes caller::Text::known caller::Text::limits caller::Text::new caller::Text::peek caller::Text::place caller::Text::skip caller::Text::span caller::at caller::at_mut caller::bytes caller::ended caller::extent caller::first_end caller::head caller::limited caller::look caller::loose caller::measured caller::put caller::regroup caller::string caller::tail"
# Blocks of the C allocator, and the array that grows in one.
BLOCKS = "heap::entry::request heap::boxed heap::unboxed heap::checked_release heap::at heap::give_back heap::write heap::read heap::fresh heap::array heap::discard heap::byte heap::elements heap::placed heap::aligned heap::bytes heap::few heap::inside heap::obtain heap::resize heap::release heap::Block::nothing block::grow block::grown buffer::Buf::new buffer::Buf::filled buffer::Buf::reserve buffer::Buf::push buffer::Buf::extend buffer::Buf::pop buffer::Buf::truncate buffer::Buf::is_a_slice buffer::Buf::drop"
# The auxiliary vector and the environment.
START = "program_name::basename auxv::aux_field auxv::empty_aux auxv::aux_update auxv::environment_words auxv::startup auxv::lookup auxv::privilege_step environment::name_bytes environment::compare environment::search environment::advance"
BYTES = "dup::write_duplicate dup::duplicate dup::strdup dup::strndup scans::given scans::read scans::width scans::fill_byte "\
        "scale::narrow scale::plan scale::plan32 scale::scale32_word scale::quiet32 scale::quiet64 scale::nan scale::nanf "\
        "wmem::span wmem::read_word wmem::first wmem::cmp wmem::uniform wmem::fill wmem::wmemchr wmem::wmemcmp"
# The entries with a contract.
ATTRIBUTES = "attributes::stack_ok attributes::guard_ok attributes::field_ok attributes::clock_ok attributes::scope_result attributes::pack attributes::table_bytes attributes::table_offset attributes::default_stack attributes::modular_add attributes::modular_sub attributes::kernel_error attributes::normal_default attributes::default_parts attributes::default_word attributes::merge_defaults attributes::init_thread attributes::init_word attributes::initialized_image attributes::read_int_attr attributes::set_int_attr attributes::set_guard attributes::set_stack attributes::encode_word attributes::word_admit attributes::update_word attributes::decode_mutex_type attributes::decode_mutex_robust attributes::decode_mutex_protocol attributes::decode_mutex_shared attributes::decode_cond_clock attributes::decode_cond_shared attributes::decode_barrier_shared"
SETTERS = ("pthread_attr_setguardsize pthread_attr_setscope pthread_mutexattr_settype pthread_mutexattr_setpshared "
           "pthread_condattr_setclock pthread_condattr_setpshared pthread_barrierattr_setpshared "
           "pthread_attr_setdetachstate pthread_attr_setinheritsched pthread_attr_setschedpolicy pthread_attr_setschedparam "
           "pthread_attr_setstack pthread_attr_setstacksize pthread_rwlockattr_setpshared")
GETTERS = ("pthread_attr_getdetachstate pthread_attr_getguardsize pthread_attr_getinheritsched pthread_attr_getschedparam "
           "pthread_attr_getschedpolicy pthread_attr_getscope pthread_attr_getstack pthread_attr_getstacksize "
           "pthread_mutexattr_gettype pthread_mutexattr_getrobust pthread_mutexattr_getprotocol pthread_mutexattr_getpshared "
           "pthread_condattr_getclock pthread_condattr_getpshared pthread_barrierattr_getpshared pthread_rwlockattr_getpshared")
PLAIN_ATTR = SETTERS + " " + GETTERS + " pthread_rwlockattr_init"
ATTR_ENTRIES = PLAIN_ATTR + " pthread_attr_init pthread_getattr_default_np pthread_mutexattr_init pthread_condattr_init pthread_barrierattr_init"
COMPLEX_ENTRIES = " complex::conj complex::conjf complex::cproj complex::cprojf"
ENTRIES = "complex::crealf complex::creal complex::cimagf complex::cimag fcntl::__velc_open_plain fcntl::__velc_open_plain::as_agreed errno::__errno_location errno::__errno_location::as_agreed pthread::pthread_rwlockattr_destroy pthread::pthread_rwlock_destroy setjmp::__sigsetjmp_tail setjmp::longjmp signal::__libc_current_sigrtmin signal::__libc_current_sigrtmax pthread::pthread_attr_destroy pthread::pthread_mutexattr_destroy pthread::pthread_condattr_destroy pthread::pthread_barrierattr_destroy string::strdup string::strndup wchar::wmemchr wchar::wmemcmp"
ENTRIES += " math::nan math::nanf" + "".join(f" pthread::{name}" for name in ATTR_ENTRIES.split())
ALLOC = ("guarded::Hold::state_mut guarded::Guarded::enter guarded::Guarded::leave guarded::Guarded::new guarded::Guarded::open "
         "guarded::contended usable::lookup memory::Bytes::split "
         "memory::Bytes::join memory::Bytes::apart memory::Bytes::into_header memory::Bytes::of_header memory::Bytes::into_value "
         "block::Block::class block::Block::whole block::apart block::header_of block::describe block::owner block::carve block::hand_out "
         "allocator::eight allocator::row allocator::obtain allocator::allocate allocator::allocate_zeroed allocator::retire allocator::block_for allocator::zeros "
         "allocator::aligned_block allocator::malloc allocator::free allocator::realloc allocator::malloc_usable_size pool::Right::lend pool::Right::knows pool::Right::accept pool::slot_fits "
         "pool::Geometry::new pool::State::empty pool::State::map_slab pool::State::take pool::State::put pool::Class::new pool::Class::configured pool::Class::acquire "
         "pool::Class::release pool::fresh pool::publish pool::lane_hint pool::read_hint pool::save_hint pool::acquire pool::search resize_tx::capacity resize_tx::keep_in_place "
         "resize_tx::grown_extent resize_tx::grow resize_tx::execute resize_tx::reallocate_live plan::mapping_len "
         "plan::padding plan::place plan::requested_alignment plan::power_of_two plan::multiple pool_logic::slot_holds pool_logic::route "
         "pool_logic::range pool_logic::slot_of pool_logic::product pool_logic::resize_size pool_logic::bank_count pool_logic::bank_index "
         "pool_logic::trim_bank pool_logic::fork_coordinate pool_logic::stripe_lane pool_logic::hint_bank pool_logic::hint_word "
         "pool_logic::stripe_trim pool_logic::recycle_slot pool_logic::recycle_publish pool_logic::recycle_idle_extent pool_logic::recycle_depth pool_logic::recycle_index pool_logic::burst_idle_extent "
         "pool_logic::SlotStack::reset_idle pool_logic::SlotStack::take pool_logic::SlotStack::put pool_logic::SlotStack::take_offset "
         "pool_logic::SlotStack::put_address")
BOOT = ("Window::from Window::covers Image::writable headers map_at image ordinary table destination shift apply_packed "
        "relocate_value apply relro bootstrap")
MATH = "complex::crealf complex::creal complex::cimagf complex::cimag trig::product_end trig::compression_count trig::upper trig::quadrant trig::split_large trig::workspace_end trig::source_index trig::mantissa_scale trig::tan_route trig::tan_odd trig::tan_high trig::tan_complement trig::sincos_route trig32::route trig32::split_large trig32::grow trig32::sincosf_div trig32::sincosf_quadrant trig32::sincosf_phase trig32::tanf::odd_quadrant trig32::tanf::shortcut atan::classify_atan atan::quadrant atan::ratio_regime atan::atan2_route atan32::split32 atan32::angle_route atan32::quadrant atan32::flip csqrt::complex_kind csqrt::sign64 csqrt::sign32 csqrt::unpack32 csqrt::pack32 complex::project80 complex::project32 complex::project64 complex::flip32 complex::flip64 complex::clog_pack complex::clog_fields hyper::split64 hyper::split32 hyper::sinh_route hyper::cosh_route hyper::tanh_route hyper::power64 hyper::power32 invhyper::split64 invhyper::split32 invhyper::asinh_route invhyper::acosh_route invhyper::atanh_route log::domain log::near log::reduce pow::split_mask pow::log_slot pow::exp_slot pow::extreme pow::sign pow::parity pow::log_window pow::y_exception pow::neg_odd pow::exp_range exp::input_class exp::table_split exp::shift_range exp::exp2_usual exp::exp2_class exp::exp2_adjust float32::exp_scale float32::exp_usual float32::exp_route float32::log_usual float32::log_route float32::log_split float32::exp2f_class float32::powf::log_split_pow float32::powf::parity float32::powf::special float32::powf::pow_exponent float32::powf::scale_key fma64::mantissa fma64::product fma64::jam fma64::jam_tail fma64::min_subnormal_marker fmaf::midpoint fmaf::tweak fmaf::product_inputs fmaf::finite_product fmaf::locate_binade sqrt::unchanged32 sqrt::unchanged64 fmod::residue fmod::normalize64 fmod::normalize32 fmod::compute64 fmod::compute32 fmod::semantic64 fmod::semantic32 fmod::scaled_mod fmod::order_value remquo::add_low remquo::quotient remquo::normalize remquo::qsign remquo::pack scalb::route scalb::limit significand::residence_exp bits::abs64 bits::sign_copy64 bits::sign64 bits::finite64 bits::classify64 bits::abs32 bits::sign_copy32 bits::sign32 bits::finite32 bits::classify32"
MATH += " representation::ieee_fields32 representation::ieee_fields64"
# These five proofs used to be counted in velc-alloc and the 27 units that included the module.
ERRNO = "raw_checks::open_args plain::opened plain::open_path raw_checks::errno_from_raw raw_checks::wrap_result raw_checks::host_error_offset raw::errno_pointer raw::failed raw::wrap errno::errno errno::set_errno errno::Errno::for_this_thread errno::Errno::get errno::Errno::set"
crate_proofs = {**{("velc-thread", m): (168, ATTRIBUTES + " attributes::live_defaults attributes::stack_default attributes::cached rwlock::rwlockattr_setpshared rwlock::wait_in_crowd rwlock::wake_crowd rwlock::enter rwlock::tell rwlock::leave rwlock::take rwlock::expired rwlock::count_waiter rwlock::unlock rwlock::state::count rwlock::state::attempt rwlock::state::leave rwlock::state::announce rwlock::state::announcement_preserves_conflict rwlock::state::choose rwlock::state::sharing rwlock::state::command rwlock::state::deadline rwlock::state::waited rwlock::state::fresh_attribute rwlock::state::configure rwlock::state::shared_value jump::mask_route jump::mask_address jump::direction jump::reentry_value signal::supported_sig signal::errno signal::kernel_flags signal::min_alt_stack signal::userspace_flags signal::stack_error signal::mask_for_abort signal::legacy_bit signal::restart_edit signal::mask_operation signal::pause_word signal::previous_hold sigwait::errno_code sigwait::retry sigwait::wait_result sigwait::copy_signo mask::empty_word mask::app_signals mask::status_signal mask::mutable_signal mask::signal_index mask::insert mask::remove mask::contains mask::public_word mask::valid_how mask::unite mask::intersect mask::is_empty mask::status_code mask::errno_code mask::queue_head mask::queue_word mask::queue_args mask::group_target cancel_state::start_fields cancel_state::exit_fields cancel::bypass cancel::interrupted cancel::terminates "
                                            "keys::find_free keys::key_index keys::slot_offset keys::keep_round keys::make keys::retire keys::look keys::keep keys::take") for m in ("aarch64", "x86_64")},
                ("velc-base", "aarch64"): (163, ERRNO + " auxv::get auxv::find alone::Raw::clone arch::valist::register_step arch::valist::quad_padding clock::nanos_from_micros gate::error gate::word vdso::get vdso::same vdso::gnu_count vdso::version vdso::find " + CALLER + " " + BLOCKS + " " + START),
                ("velc-base", "x86_64"): (161, ERRNO + " auxv::get auxv::find alone::Raw::clone clock::nanos_from_micros gate::error gate::word vdso::get vdso::same vdso::gnu_count vdso::version vdso::find " + CALLER + " " + BLOCKS + " " + START),
                ("velc-lock", "aarch64"): (90, LOCKS), ("velc-lock", "x86_64"): (90, LOCKS),
                ("velc-boot", "aarch64"): (24, BOOT), ("velc-boot", "x86_64"): (24, BOOT),
                ("velc-alloc", "aarch64"): (132, ALLOC), ("velc-alloc", "x86_64"): (132, ALLOC),
                ("velc-bytes", "aarch64"): (49, BYTES + " scale::scalbn scale::scalbnf scale::ldexp scale::ldexpf scale::scalbln scale::scalblnf environment::selected environment::without environment::with environment::mode environment::replace_mode"),
                ("velc-bytes", "x86_64"): (65, BYTES + " environment::checked_fesetenv_x86 environment::read_flags environment::add_flags environment::clear_flags environment::mode environment::replace_mode scale::classify80 scale::packed scale::sign80 scale::copy_sign80 scale::encode_scale80 scale::prefix_bounds scale::quiet80"),
                **{("velc-os", m): (19, "rng::srand rng::rand rng::rand_r rng::initial rng::advance rng::advance_r rng::output rng::output_r rng::pack48 rng::unpack48 rng::advance48 rng::positive48 rng::signed48 rng::seed_words48 rng::ieee48") for m in ("aarch64", "x86_64")},
                ("velc-math", "aarch64"): (327, MATH + COMPLEX_ENTRIES),
                ("velc-math", "x86_64"): (368, MATH + COMPLEX_ENTRIES + " trig80::split_exponent trig80::source_index trig80::product_end trig80::grow trig80::accepted_chunks trig80::refine80 trig80::quadrant80 trig80::tan_odd80 hyper80::sinh_route hyper80::cosh_route hyper80::tanh_route cbrt80::cube_plan cbrt80::cube_seed log80::small_log1p exp80::exp_route exp80::exp2_route fma80::fma80_spread rem80::quotient_magnitude rem80::signed_quotient select80::nan select80::route logb80::top80 logb80::exponent80 decomp80::frexp_plan decomp80::modf_plan decomp80::stored_nan"),
                **{("velc-text", m): (10, "mo::extent mo::table_room mo::index_offset mo::search_mid mo::step_search mo::pin_room domain::DomainGate::new domain::DomainGate::lock_word domain::DomainGate::take domain::DomainGate::put") for m in ("aarch64", "x86_64")},
                **{("velc-misc", m): (8, "subopt::getsubopt subopt::first subopt::cursor subopt::prefix subopt::match_key") for m in ("aarch64", "x86_64")},
                **{("velc-net", m): (8, "protocol::take protocol::same protocol::find_id protocol::find_name protocol::plan") for m in ("aarch64", "x86_64")},
                **{("velc-c", m): (63, ENTRIES + COMPLEX_ENTRIES + " pthread::write_defaults stdlib::getsubopt stdlib::rand stdlib::rand_r stdlib::srand" + (" math::scalbn math::scalbnf math::ldexp math::ldexpf math::scalbln math::scalblnf" if m == "aarch64" else " fenv::install::fesetenv")) for m in ("aarch64", "x86_64")}}


def check_crate(crate, homes):
    """What the files of a crate trust is what is recorded. `homes` are its folders `src`."""
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools/structure"))
    import moved
    for path in sorted(p for home in homes for p in home.rglob("*") if not p.is_dir()):
        home = next(h for h in homes if path.is_relative_to(h))
        folder, source = home.parent.name, path.read_text()
        name = f"{folder}/src/{path.relative_to(home)}"
        if path.suffix == ".rs":
            check_file(folder.removeprefix("velc-"), path, crate, home)
            source = moved.bare(source, marks=True)
        elif path.suffix != ".S":
            raise SystemExit(f"neither Rust nor assembly: {name}")
        words = {}
        for word in WORDS.findall(source):
            words[word] = words.get(word, 0) + 1
        if words != crate_words.get(name, {}):
            raise SystemExit(f"review what {name} trusts: {words}, recorded {crate_words.get(name, {})}")
    gone = [n for n in crate_words for home in homes if n.startswith(f"{home.parent.name}/") and not (home.parent.parent / n).exists()]
    if gone:
        raise SystemExit(f"recorded, but not there: {gone}")


def check_proofs(crate, machine, report):
    """The report of Verus has at least what is recorded."""
    if (crate, machine) not in crate_proofs:
        raise SystemExit(f"record what is proved in {crate} on {machine}")
    least, names = crate_proofs[crate, machine]
    missing = [n for n in names.split() if f"{crate.replace('-', '_')}::{n}" not in report["func-details"]]
    if missing or report["verification-results"]["verified"] < least:
        raise SystemExit(f"{crate}: {report['verification-results']['verified']} verified of {least}, missing: {missing}")


# `comer` of `seen.rs` and `caller` of sem promise that they run once in a call from C. So each one is in an
# entry, or in these functions, to which a call comes once and only with nothing in use.
COMERS = {("thread_unit", "standalone.rs", "release"), ("stdio", "streams.rs", "byte_guard")}


# These functions of velc-base and velc-lock make a right from nothing, on the word of who calls them, and `kernel_calls` makes
# trusted functions. The crate has to export them, so every place in the units and crates that names one is recorded.
# A function of the same name in another file is there too: nobody has to know which one is meant.
MAKERS = ("comer", "live_signed", "live_marked", "claim", "reopen", "enter_leaf", "from_word", "recalled", "kernel_calls")
makers = {
    "velc-alloc/src/guarded.rs": {"reopen": 1},
    "velc-alloc/src/pool.rs": {"reopen": 2},
    "velc-cat/src/gettext.rs": {"reopen": 1},
    "velc-dl/src/standalone.rs": {"claim": 1},
    "velc-linux/src/linux.rs": {"comer": 3},
    "velc-lock/src/futex.rs": {"kernel_calls": 2},
    "velc-lock/src/locked.rs": {"reopen": 1},
    "velc-lock/src/proof.rs": {"kernel_calls": 1},
    "velc-lock/src/sleeping.rs": {"live_signed": 2, "kernel_calls": 1},
    "velc-lock/src/vm.rs": {"kernel_calls": 1},
    "velc-mb/src/locale_map.rs": {"reopen": 1},
    "velc-mntent/src/standalone.rs": {"reopen": 1},
    "velc-namedsem/src/standalone.rs": {"reopen": 1},
    "velc-process/src/atfork.rs": {"reopen": 1},
    "velc-process/src/standalone.rs": {"reopen": 1},
    "velc-random/src/standalone.rs": {"reopen": 1, "enter_leaf": 1},
    "velc-rt/src/lib.rs": {"claim": 3},
    "velc-rt/src/loaded.rs": {"claim": 4},
    "velc-scan/src/text.rs": {"claim": 2},
    "velc-stdio/src/sink.rs": {"claim": 1},
    "velc-stdio/src/stream_lock.rs": {"live_marked": 4, "kernel_calls": 1},
    "velc-stdio/src/streams.rs": {"comer": 1, "reopen": 1},
    "velc-thread/src/rwlock.rs": {"kernel_calls": 1},
    "velc-sysadmin/src/standalone.rs": {"from_word": 1},
    "velc-thread_unit/src/standalone.rs": {"comer": 2, "from_word": 2},
    "velc-thread_meta/src/standalone.rs": {"from_word": 1},
    # The two destroy definitions are mutually exclusive under cfg.
    "velc-thread_sync_extra/src/standalone.rs": {"comer": 5, "recalled": 1, "kernel_calls": 2},
    "velc-timezone/src/standalone.rs": {"reopen": 1},
    "velc-thread/src/keys.rs": {"reopen": 1},
    "velc-wait/src/cond.rs": {"recalled": 1, "kernel_calls": 2},
    "velc-wait/src/gate.rs": {"kernel_calls": 2},
    "velc-wait/src/normal.rs": {"kernel_calls": 2},
    "velc-wait/src/robust.rs": {"comer": 1, "claim": 1},
    "velc-wait/src/standalone.rs": {"comer": 7},
}


def named_makers(source):
    """{maker: how often it is called, named with a path or imported}"""
    found = {}
    for name in MAKERS:
        n = len(re.findall(rf"(?<!fn )(?<!macro_rules! )\b{name}\s*(?:::\s*<[^()]*>\s*)?[(!]|::\s*{name}\b(?!\s*[(!:])", source))
        n += sum(len(re.findall(rf"(?<!::)\b{name}\b", use)) for use in re.findall(r"\buse\s[^;]*;", source))
        if n:
            found[name] = n
    return found


def check_makers(crates):
    """All files of the units and crates name the makers where it is recorded, and nowhere else."""
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools/structure"))
    import moved
    found = {}
    for path in sorted(crates.rglob("*.rs")):
        source = path.read_text()
        if any(name in source for name in MAKERS) and (names := named_makers(moved.bare(source, marks=True))):
            found[str(path.relative_to(crates))] = names
    if found != makers:
        wrong = {p: found.get(p) for p in sorted({*found, *makers}) if found.get(p) != makers.get(p)}
        raise SystemExit(f"review who makes a right from nothing: {wrong}")


def check_comers(owner, path, source, home):
    file, found = path.relative_to(home).as_posix(), []
    for use in re.finditer(r"(?<!fn )\b(?:comer|caller)\(\)", source):
        head = list(re.finditer(r"^[ \t]*([^\n]*)\bfn (\w+)", source[:use.start()], re.M))[-1]
        if ('extern "C"' not in head[1] and (owner, file) != ("lock", "seen.rs")
                and (owner, file, head[2]) not in COMERS):
            raise SystemExit(f"a thread comes from C in {head[2]}: {path}")
        found.append(head.start())
    if len(set(found)) != len(found):
        raise SystemExit(f"a thread comes from C twice in one function: {path}")

    # A table of relocations is worked off once in a call.
    begun = [re.findall(r"\bfn (\w+)", source[:use.start()])[-1] for use in re.finditer(r"\bWork::new\(", source)]
    if begun != (["packed", "relative"] if (owner, path.stem) == ("ldso", "relr") else []):
        raise SystemExit(f"a table of relocations is begun in {begun}: {path}")


def check_report(prefix, file):
    report = json.loads(Path(file).read_text())
    s = report["verification-results"]
    if report["verus"]["commit"] != "fb5279106582f89d3b3124a4650f55c31780443c":
        raise SystemExit("unknown verifier version")
    threshold, modules = units[prefix]
    required = {"::".join(filter(None, ("velc_" + prefix, module, f)))
                for module, names in modules.items() for f in names.split()}
    missing = required - set(report["func-details"])
    if (not s["is-verifying-entire-crate"] or not s["success"] or
        s["encountered-error"] or s["encountered-vir-error"] or s["errors"] or
        s["verified"] < threshold or missing):
        raise SystemExit(f"{prefix} verification incomplete: {s}, missing: {sorted(missing)}")
    print(f"Verus {prefix}: verified={s['verified']} errors=0")


def check_source(prefix):
    crates = Path(__file__).resolve().parents[1] / "crates"
    src = crates / f"velc-{prefix}" / "src"
    files = [(prefix, path) for path in sorted(src.glob("*.rs"))]
    if not files:
        raise SystemExit(f"no Rust sources for {prefix}")
    # Some units still include the lock sources.
    if any("velc-lock/src" in path.read_text() for _, path in files):
        files += [("lock", path) for path in sorted((crates / "velc-lock/src").glob("*.rs"))]
    if prefix != "crypt" and any("velc-crypt/src" in path.read_text() for _, path in files):
        files += [("crypt", crates / f"velc-crypt/src/{part}.rs") for part in ("common", "digest", "sha")]
    for owner, path in files:
        check_file(owner, path, prefix, path.parent)


def check_file(owner, path, prefix, home):
    """One file that the unit or crate `prefix` has."""
    source = re.sub(r"//[^\n]*", "", path.read_text())
    if (owner, path.stem) == ("base", "contracts"):
        # The caller's side of an entry; verification/contracts.py has the other one.
        source = source.replace("pub assume_specification[ $name ]", "")
    if re.search(r"\b(?:assume|admit|assume_specification|axiom)\s*[(<\[]", source):
        raise SystemExit(f"unexpected proof assumption: {path}")
    names = re.findall(r"#\[verifier::external_body\]\s*(?:#\[[^\]]+\]\s*)*(?:pub(?:\((?:super|crate)\))?\s+)?(?:const\s+)?(?:unsafe\s+)?(?:proof\s+)?(?:fn|const|(?:tracked )?struct)\s+(\w+)", source)
    if (len(names) != source.count("verifier::external_body") or
            set(names) != trust.get((owner, path.stem), set())):
        raise SystemExit(f"review trust boundary {path}: {names}")
    conjuring = source.count("Tracked::assume_new")
    if (owner, path.stem) == ("lock", "word"):
        # This stub preserves Verus metadata but must not exist during proof.
        stub = r"#\[cfg\(not\(verus_keep_ghost_body\)\)\]\s*\{\s*vstd::prelude::Tracked::assume_new\(\)\s*\}"
        if len(re.findall(stub, source)) != 1:
            raise SystemExit(f"review the code-generation-only word transfer stub: {path}")
        conjuring -= 1
    if conjuring != conjured.get((owner, path.stem), 0):
        raise SystemExit(f"review ghost state from nothing: {path}")
    check_comers(owner, path, source, home)
    marker = "verifier::assume_unsupported_attributes"
    if marker in source:
        # Exact syntax/profile constraints are also checked by boundary.py.
        funcs = re.findall(r'#\[verifier::assume_unsupported_attributes\]\s*#\[[^\]]+\]\s*(?:pub(?:\(super\))? (?:unsafe )?extern "C" )?fn (\w+)', source)
        if owner in ("accounts", "intparse", "wintparse", "wait") or (prefix, path.stem) in (
                ("velc-c", "pthread"), ("netdb", "reference_empty")):
            pairs = re.findall(r'#\[verifier::assume_unsupported_attributes\]\s*#\[unsafe\(no_mangle\)\]\s*#\[unsafe\(link_section = "\.text\.velc\.(\w+)"\)\]\s*(pub )?(?:unsafe )?extern "C" fn (\w+)', source)
            private = {"mtx_destroy", "mtx_init", "mtx_unlock", "pthread_mutex_destroy", "pthread_mutex_init", "__pthread_mutex_unlock"} if owner == "wait" else set()
            if any(label != name or (not public) != (name in private) for label, public, name in pairs):
                raise SystemExit(f"entry section/name or visibility mismatch: {path}")
            plain = [name for name in funcs if name in PLAIN_ATTR.split()] if prefix == "velc-c" else []
            if owner == "intparse":
                plain = [name for name in funcs if name in ("a64l", "l64a")]
            funcs = [name for _, _, name in pairs] + plain
        if owner == "civil":
            funcs += re.findall(r'#\[verifier::assume_unsupported_attributes\]\s*#\[unsafe\(no_mangle\)\]\s*unsafe extern "C" fn (\w+)', source)
        if prefix == "stdio" and path.stem == "stdio_ext":
            funcs += re.findall(r'#\[verifier::assume_unsupported_attributes\]\s*#\[unsafe\(no_mangle\)\]\s*unsafe extern "C" fn (\w+)', source)
        if prefix == "stdio" and path.stem == "streams":
            funcs += re.findall(r'#\[verifier::assume_unsupported_attributes\]\s*#\[unsafe\(no_mangle\)\]\s*'
                                r'unsafe extern "C" fn (__velc_raw_fgetc)\b', source)
            funcs += re.findall(r'#\[verifier::assume_unsupported_attributes\]\s*#\[unsafe\(no_mangle\)\]\s*'
                                r'#\[unsafe\(link_section = "\.text\.(getc_unlocked|getc|putc)"\)\]\s*(?:pub\(super\) )?unsafe extern "C" fn \1\b', source)
        if owner == "math" and path.stem in ("core", "selection_aarch64"):
            funcs = re.findall(r'#\[verifier::assume_unsupported_attributes\]\s*#\[cfg_attr\(not\(test\), unsafe\(no_mangle\)\)\]\s*'
                                r'pub extern "C" fn (\w+)', source)
        if owner == "math" and path.stem in ("rounding", "rounding_aarch64"):
            funcs = re.findall(r'#\[verifier::assume_unsupported_attributes\]\s*#\[cfg_attr\(not\(test\), unsafe\(no_mangle\)\)\]\s*'
                               r'#\[unsafe\(link_section = "\.text\.velc\.(\w+)"\)\]\s*pub extern "C" fn \1\b', source)
        if (owner, path.stem) == ("mb", "locale_ext"):
            funcs += re.findall(r'#\[verifier::assume_unsupported_attributes\]\s*#\[cfg_attr\(not\(test\), unsafe\(no_mangle\)\)\]\s*'
                                r'extern "C" fn (localeconv)\b', source)
        if owner in ("thread_sync_extra", "thread_unit"):
            funcs += re.findall(r'#\[verifier::assume_unsupported_attributes\]\s*#\[unsafe\(no_mangle\)\]\s*extern "C" fn (pthread_spin_unlock|__velc_equal|__velc_self)\b', source)
        if (owner, path.stem) == ("avl", "standalone"):
            funcs += re.findall(r'#\[verifier::assume_unsupported_attributes\]\s*#\[unsafe\(no_mangle\)\]\s*'
                                r'unsafe extern "C" fn (tsearch)\b', source)
        if owner == "spawn":
            funcs += re.findall(r'#\[verifier::assume_unsupported_attributes\]\s*#\[unsafe\(no_mangle\)\]\s*'
                                r'#\[unsafe\(link_section = "\.text\.velc\.(\w+)"\)\]\s*pub extern "C" fn \1\b', source)
        if owner == "net_unit" and path.stem in ("ip", "ether"):
            section = r'unsafe\(link_section = "\.text\.velc\.(\w+)"\)'
            if path.stem == "ip":
                section = rf'cfg_attr\(not\(test\), {section}\)'
            funcs = re.findall(r'#\[verifier::assume_unsupported_attributes\]\s*#\[cfg_attr\(not\(test\), unsafe\(no_mangle\)\)\]\s*'
                               rf'#\[{section}\]\s*pub extern "C" fn \1\b', source)
        exports = {
            "accounts": {"reference_empty": "gethostid lckpwdf ulckpwdf setspent endspent getspent",
                         "utmp": "endutxent setutxent getutxent getutxid getutxline pututxline updwtmpx"}.get(path.stem, ""),
            "netdb": {"reference_empty": "sethostent endhostent gethostent getnetent getnetbyaddr getnetbyname setservent endservent getservent",
                      "res_state": "res_init"}.get(path.stem, ""),
            "civil": "__month_to_secs __year_to_secs __velc_tm_seconds __gmtime_r timegm",
            "cpuclock": "difftime",
            "confquery": "getpagesize pathconf fpathconf confstr",
            "sysadmin": "issetugid",
            "thread_meta": {"reference_disposition": "pthread_setconcurrency pthread_getconcurrency pthread_mutex_getprioceiling pthread_mutex_setprioceiling",
                            "standalone": "pthread_getcpuclockid __sched_cpucount"}.get(path.stem, ""),
            "spawn": SPAWN_ENTRIES,
            "dirfd": "dirfd telldir",
            "textdomain": "__gettextdomain textdomain",
            "makeshim": "ctermid",
            "search": "insque remque",
            "avl": "tsearch",
            "wctype": "wctype wctrans __wctype_l __wctrans_l " + WIDE_CLASS_ENTRIES + " " + WIDE_CASE_ENTRIES,
            "mntent": "hasmntopt",
            "net_unit": {"ip": "htons ntohs htonl ntohl", "ether": "ether_line ether_ntohost ether_hostton",
                    "legacy": "inet_makeaddr inet_lnaof inet_netof", "wire": "ns_put16 ns_put32"}.get(path.stem, ""),
            "velc-alloc": "malloc free realloc malloc_usable_size",
            "velc-c": {"complex": "crealf creal cimagf cimag conj conjf cproj cprojf",
                       "fenv_x86_entry": "fesetenv",
                       "errno": "__errno_location", "fcntl": "__velc_open_plain", "setjmp": "__sigsetjmp_tail longjmp",
                       "signal": "__libc_current_sigrtmin __libc_current_sigrtmax",
                       "pthread": "pthread_attr_destroy pthread_mutexattr_destroy pthread_condattr_destroy pthread_barrierattr_destroy pthread_rwlockattr_destroy pthread_rwlock_destroy " + ATTR_ENTRIES,
                       "stdlib": "getsubopt rand rand_r srand", "math": "nan nanf scalbn scalbnf ldexp ldexpf scalbln scalblnf",
                       "string": "strdup strndup", "wchar": "wmemchr wmemcmp"}.get(path.stem, ""),
            "random": "srandom initstate setstate random",
            "regex": {"standalone": "regfree"}.get(path.stem, ""),
            "wintparse": "wcstol wcstoll wcstoimax wcstoul wcstoull wcstoumax",
            "intparse": "strtol strtoll strtoimax strtoul strtoull strtoumax atoi atol atoll a64l l64a",
            "setxid": "initgroups",
            "termios": "__ptsname_r cfgetispeed cfgetospeed cfmakeraw grantpt",
            "mb": "localeconv" if path.stem == "locale_ext" else "",
            "math": {"core": "fabs copysign __signbit finite __fpclassify fabsf copysignf __signbitf finitef __fpclassifyf",
                     "decomp": "modf modff frexp frexpf nextafter nextafterf logb logbf"}.get(path.stem, ""),
            "linux": "getcwd realpath",
            "cryptmd5": "__crypt_md5",
            "cryptsha256": "__crypt_sha256",
            "cryptsha512": "__crypt_sha512",
            "crypt": {"standalone": "__crypt_r crypt", "des": "__crypt_des setkey encrypt",
                      "blowfish": "__crypt_blowfish"}.get(path.stem, ""),
            "wait": {"c11": "mtx_destroy cnd_destroy mtx_init mtx_unlock",
                     "standalone": "pthread_mutex_destroy pthread_mutex_init __pthread_mutex_unlock"}.get(path.stem, ""),
            "stdio": {"stdio": "vsnprintf vsprintf", "stdio_ext": "__fsetlocking __freadable __fwritable __flbf __fbufsize __fpending __freadahead __freading __fwriting __freadptr __freadptrinc __fseterr __fpurge setlinebuf setbuffer", "stream_lock": "contended enter kernel_tid leave", "streams": "__fmodeflags setvbuf setbuf __velc_raw_fwrite __velc_raw_fputs __velc_raw_fputc __velc_raw_putc __velc_raw_fgetc fputc putc fgetc getc getc_unlocked __overflow"}.get(path.stem, ""),
            "thread_unit": "__velc_equal __velc_self",
            "aio": "aio_error aio_return",
            "thread_sync_extra": "__pthread_once pthread_barrier_init pthread_barrier_wait pthread_barrier_destroy pthread_spin_init pthread_spin_destroy pthread_spin_lock pthread_spin_trylock pthread_spin_unlock",
            "sem": "sem_init sem_destroy sem_post sem_trywait sem_getvalue sem_timedwait sem_wait",
        }.get("math" if prefix == "velc-math" else prefix, "").split()
        if owner == "math" and path.stem in ("rounding", "rounding_aarch64"):
            exports = "lrint lrintf llrint llrintf".split()
            if path.stem == "rounding_aarch64":
                exports += "lround lroundf llround llroundf".split()
        if (owner, path.stem) == ("math", "selection_aarch64"):
            exports = "fmax fmin fmaxf fminf".split()
        if not exports or sorted(funcs) != sorted(exports) or len(funcs) != source.count(marker):
            raise SystemExit(f"review linker-only attributes in {path}")


def main():
    if sys.argv[1:] == ["--test"]:
        check_source("mb")
        try:
            check_source("no-such-unit")
        except SystemExit as error:
            if str(error) != "no Rust sources for no-such-unit":
                raise
        else:
            raise SystemExit("accepted an unknown source unit")
        example = "fn byte_guard() { comer(); }"
        home = CRATES / "velc-stdio/src"
        check_comers("stdio", home / "streams.rs", example, home)
        try:
            check_comers("stdio", home / "other.rs", example, home)
        except SystemExit as error:
            if "a thread comes from C in byte_guard" not in str(error):
                raise
        else:
            raise SystemExit("accepted byte_guard in the wrong file")
        print("unknown source unit and wrong-file caller rejected")
    elif sys.argv[1] == "--source":
        for name in sys.argv[2:]:
            check_source(name)
        check_makers(CRATES)
        print(f"{len(sys.argv) - 2} units trust only what is recorded")
    elif sys.argv[1:] == ["--makers"]:
        check_makers(CRATES)
        print(f"{len(makers)} files make rights from nothing, as recorded")
    else:
        unit, output = sys.argv[1:]
        check_source(unit)
        check_report(unit, output)


if __name__ == "__main__":
    main()
