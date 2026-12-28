// AArch64 variadic stdio entries; the entry macro is in velc-base/src/arch.
.text
.hidden __velc_stdin_data, __velc_stdout_data, __velc_stderr_data
.hidden __velc_vmon, __velc_vmon_l
entry strfmon, __velc_vmon, 3
entry strfmon_l, __velc_vmon_l, 4
entry snprintf, vsnprintf, 3
entry fprintf, vfprintf, 2
entry printf, vprintf, 1
entry warn, vwarn, 1
entry warnx, vwarnx, 1
entry err, verr, 2
entry errx, verrx, 2
entry sprintf, vsprintf, 2
entry asprintf, vasprintf, 2
entry dprintf, vdprintf, 2
entry syslog, __velc_vsyslog, 2
entry swprintf, vswprintf, 3
entry fwprintf, vfwprintf, 2
entry wprintf, vwprintf, 1
entry fwscanf, vfwscanf, 2
entry swscanf, vswscanf, 2
entry wscanf, vwscanf, 1
.weak __isoc99_fwscanf, __isoc99_swscanf, __isoc99_wscanf
.set __isoc99_fwscanf, fwscanf
.set __isoc99_swscanf, swscanf
.set __isoc99_wscanf, wscanf
.weak __isoc99_vfwscanf, __isoc99_vswscanf, __isoc99_vwscanf
.set __isoc99_vfwscanf, vfwscanf
.set __isoc99_vswscanf, vswscanf
.set __isoc99_vwscanf, vwscanf
.purgem entry
.section .note.GNU-stack,"",%progbits
