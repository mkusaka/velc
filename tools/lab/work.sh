#!/usr/bin/env bash
# work.sh TASK [NAME...]: one part of the checks on the processor of this machine, for work in progress.
# A pass here is no evidence for a release; ci.yml runs everything before a change goes to main.
#
#   verify UNIT...     prove and lint the units, and compare the objects of Verus and rustc
#   mutants UNIT...    the wrong versions of the units; MUTANTS=K/N for a part
#   bounded HARNESS... Kani (AArch64)
#   orders TEST...     the weak memory litmus tests (AArch64)
#   contracts NAME...  the trusted functions against their contracts (AArch64)
#   suites GROUP...    AArch64: groups of tools/aarch64/check.sh
#                      x86-64: the commands of make check that match one of these patterns
#   script COMMAND     a command with the tools but without a library, such as tests/syncfs/negative.sh
#   command COMMAND    a command after a build, with MUSL and SDK set
#
# No name means all. The x86-64 library of "suites" and "command" is built without proofs.
# AArch64 needs WORK, REFS and VERUS as tools/aarch64/check.sh does. On x86-64 run it with ci-x86.sh.
old_patch='H4sIAA5KNWsAA9U9aXPbRpbf9SvaSZUCWhBMStRF2So5nkwmtZk4G2cmtZWa4kBkU8QIBBgAlKxR9N/3HX3ioChL3uyoyqYI9PH69bv79dM0mc3E7u5lUon41aSIK1m+upbpZPcmTqpXZTF5NRkMoqIUF+vebiXZVH4Us+kwHg6nh1E0PBpeXBxNh2LQ7x8Oh1u7u7vrx9/a2dl5YI7zc7F7dBweiR36H75ey2JVvhB3W0J+rGSRiS/efSFmmVhUH8erLM0nV8FyJF4uVpX466qSH0Mxl+l0JH4u4smVnL4uV0tZjEZZXizidDT6C7w8C0VezeGpafR+WSV59nq71vj7uKzOoPUkX7itVat3+PSsJ3bPRABvk/293pbAn0L+tkoKWQrVcBIvZEBjnPdCUZsjnkxkWQbLULy/ChB0bEPgwS88Hv7Ue6VpfiOngdOHJ4gu8ultKOorKfJ8ETQniK7jdCWDHsy0i7PIrFwh4IV480b0xe+/8297uoNISvFDnkl4eKYahVs763s+DpLoCsiMx3DnwP3Hn1RWehuCeU+8oc0+1WgvV2kVqPnG42U1L2Q8HS+QLAythKY/AtHTECj8wddZnJZSffS2pg/zTp5N1zEPv1bcMzw5nJwc719E0dF0ujcdHl1swj1qiHXso5og/wyOkH/of/i6KqXeAoXD7795+/fvfvg21Pzy4btvf3j7/Td/AswkC1ku5QR+WxVZGYpf3n73MzX9BSZCJMkMP3icS4ADBo2LIrkGhCF6Q8FovldNXNQrEnMZUdGOfoST/JRczivVewm0MjNg48+PwJCh+O+VXMGEH+ZxAR/T/N9JdhmKKxAOMh1PgDVKh3Fu8mIKY/woi0VSlsDlCGOZXGZyClAivvYHiC/6vxVfiNtxWdFqX4beM7ksR6M/5bmLEt307l0OyMoA3m/hO///A0gCQCsvUsxj+H0R345XSHD57L6Gort5nk6hCX2MEfJlGifZfQ1td6VMZ6EghDpt85tMFmMWL6pnKJD77jvRO8PtsotkhpteIi5eMq4Gw2E4GAB18Sc8AlFcri4q4KlqHFdGFr+t8kUy+ds+io5iitLzPX7QTmkGHCM0PStXt3/Mk2xLvHr1Svw8lwJ3UhaAFxELJHRFW6VIqpIpKxJ/LvKFAP7NRJ6JOCNWFsz3iFmg1ykPWOGAsGkJCnpxgz1gRNgBIJAr+AJz0SSyAGSVObUvcJtw/spCAwOW0Zb48tckS5NMBnF6E9+WvX9s7QIiQDqNL/NgMRLbirfGNIZdIu38WV1HKaWk8YIi3EUL4vNreMa6BvQMk4lRM7S3waJHEpMIgKUroD5Vo0XyFglvAfItvkhl8NK8AdG/44HuqtIu8Jmvay8N+z5qKTveUlyiDRbeRI3ltK5FuMqIX8+SLE51A3GTABkGdcQ4bdTYqHJ26zIMQZoTn3kL7PEq6i0d4BsdxP2WYMr8ZR6DbtFEC4BMS/gCz5AcYQ34cgoiJiIGHA6Pw0Ff7NAnMeBydcE6ryfKqlhNKvF+VaEyQ5355a9kKQSTNFkub0ejKs/Hizi7HcfF5WoB0gnWbt7dLuUYOi5T+TGpboGmW8jcnQ7IBmEcJ9k4TcoqIIUgth3Wn8OSRuIbECGhqOIk1b9n+VQqSvs+ya4ACFz8rd+Z5aj7iDdklVU40ktg57ISf8NvgGvLc2t5K8muXXr8CidJJiScnVa0Z70m3ev3C7nIC5ew/0oPzpRk7oLQZa2NWWgtxDzf08EW7jBsCdlWNUM3UPRlxn0doOCuyp/z12avYFbzkLbYfWBb9Sx0epq6EZ3PEAUh6VamKKalntGdgWIxxBQwOEhAqZbKlKaoS1FUL+T9OY/i6bQQL8i+3NX6rluWElbIvHaEqTXte2ov8Ge9FKsNVB/Fk2BFNDiP+tGyKgIEiRcyBpTguqAnvR/Y92q5+HTPPqV1O71oviLaO+/5lnXFOyGYLMSdSJk5FSdOZJrCKGzgGJbFp6rJGI0tcQ9mOaP/lEXW4TA8AYl1eBAO9moS6zlEiDVWjIwFkHqW7JdxUTlfCek95TSAAP5aVjcSTAAwHSTYEFNS9/LjZB5nl5K+KNmcZ+ktmLkx2mQ3STWHxiKeEJlGTSQGk3meTABSmg9w8i8gfwnOyq4xvgDDycyS3J2x3jTNXchZXqghkOBOAbn3TGdqAEt0ODcRGkylnKzR6DVbhdpU/EnOVmWcngWBS5K9qA/oqT0aGJfs1M5hoN2mxh7I9SHr0Ksup3oB902UoXhEvoAVoJEAo6PVpQeY497cK/xhN9a00FgbL3UBXlfW23qCnl7UhsO0anJvtMZaOhcAE2Gnli44HraEFvjR0WKRoP9NH6cbuKcMOrHnGi/Vb6Wc1b2+3JtcxHtRNDseSDk72tvAWa2NtMZnrbVEUXFwgq4Y/H+s5IRAo0R8HZe45ODbeV5Wf4+L16BHQHGoqA1FaXALsH2+lJkxh8CVJf+kyov4EiQecMXI6wVe40iQU0ba7SLPUy0PF3E1mRMjCcdD4uDHmbiKwC5TwRBHe3zIUbD2TAuQvfyIZXFPbG+DcE5KkHdJFaivzcgHPL6KZml8iV8He8eWAT9hglr8RfGvmbZnB8cfb+oA+L0G3zbCQ0oTiLu/2t8DgpYpbM8dvbjvbYnacNrbHo2SqTNvhKxJ2umKfl3XVDlmqrV203imezSlyTU97FPc43BgqQepwZBBfgPeZ5CNRBZXtN3vcjAESoDc/AK7Ca9DEUXoSmLzHklcV2Wx4MXxYHAOLgWaP9n0dGMN+o0Cuv3lbxjQGOm4hn7aJFeFXLTDdKN8BeZjQKEQEHTfJzNZN6AsdRIxA9EixXB0DR7snvVrBKketpIlQXreTpubDd9Bjv6kTaKsTUyU2Qbok+mzNqihUvwlgha9h/u45Kp+p55OWIVGU+05xGlaek9tD0YArf171AB34BmOLFTgwgJqRi6ewD0uUymXIxodoxzwG2Ag3EBr8PasURimgdIVh7J/cnJ8MImi4WxwcjQ4Od5AV9hB1qgJ24iMyf4gHACb4+ehij9NkH3dqEuH68Rc4vhDYKc779+j1X7GGA9wei9YhW2V276Lbvv7jEzDZZFcA9BiGYM9iA/I/djNL/4lJ2gdFEV+Q0EjZQ15xmW0tSuz1UL8DN64rF5/FZ/Btv7IIwbWWYTN/ZoGQqPjq1g9BFB2t3a1cCtkKkFLjisaKkCfkn4LRQqSYxOtt8v8sG3UZUrB1quefcM6sdKN8YdnGY001Mumblr2wmZ7s6CF6kA6ALr4rLVQDEhqSXFIWyvNcmomQA1ix4QSS1isNenjUpRg8I9G5U28BDMV8OxE+DIJYhXEPxheyhdgqxqcgHx1CSaBrFZFRjHAa1kkswTFGZ9NxekYTbt/+O9icmb+weS73+fwzeAEP1X8FMBwY6eKilXcdAJUA6DeZhM91GjUEkvF3UJi1mElXDb5obBrV7J0FjIrJGgZtEVhJ/gFyRyOOlFUdPpQiJPJzBLZUzjOvtVr8E/l9Cmc57/VYorfwLMzL5JZQ+b/EwCJB8iMDdDBh1b05TWYJK52xyjLCr1fPQbBibERP/Jb53qH5SkcElEEKgbp2KOTR5A/r0Fr0+FAiWsNBUVPVRzC78EddFzDHmp64qExif+gJgc+GQTCjAqKWJ24yIE3pjrCy369jvC6g/oNbH+Kk5BOBxgBlKhENCt9Oo/LABsQTKGyHskg7osz0M0fj/v9/hj+0WknLewNmx0Da3Ogvu2FKnI7DIdDYP39/XBfs/6zslPTXyT6BTBKPiq7QD8KHVDo1+FdUktoQZ9OmzzVkQulBAjShzWB0wB/yGZmKQY24XVcJLDPL3Cd2HjS0kMDcIl8opXoGzE5bTbLUYNYaRqKn5g9fP6N1HLHrJyJaD2XfsI6pxkwakyogzgaaXk2VhypRgo15oMLgoPkR5PIdaCEiB0DJN5M9+7U9w+q0j8A40aZaoUdosnZwP5/DHZVhGoj1HnxtybKbEz4MxOnmeizoW1Ho4umwSM0CwWN6B1rWfvjMrn27I8L6ELmxzIuSwzwZ2CaxZMqvWUDGswVtEKApLtPWnHMMQ7UEJ1KuZKkNOoVTdzuI5X/WyOgR1aKXUDNUPkPgJ/23xwGcfdVmfzbOUF7HoOlZkto5x+UMOOn3cV/VoPlU0GwInIjMwcD8NqaMc2e2e5Za+64RlHfi+LgmQ6KLHi+e9anvjWk6PBdq8U06LUMbnLIal1M1M05f6dzDQx4P8ruuC4rcA6L+Ga8rMAHg/9ACs7c9K92cbuBr7rQTqZzhoAAfvKUjpmF1CfwXBJPDrX367zviEugruEgiC8k/GYdR2BWcSGZUXhUEIWrudrNWuccplUV2POUqsWo7QJM6SIPztB1mNyDmwfmXT7flAZPpJwIOZgjMcavZcAHSOpLTtpZoQ4PyEiUYMTZYI+o//7URJquZKsipQOR4T6diAxUNmxbHFqFoMYcKLNxsJ5Wxf+E5f+TD+pIw6rNxoMXzm5KVD4VHZ4DiBRJLUHb4ncWdJh1FXlx8EkKTac2uj5TsXAnDgfzwhdWT41QUz6z1qKN4ChBsKhHcykEFDRltZJUJJaChQ1WqwjyJ0zSOYcybrpRoNIFRioVDylpRDrTSU9x0UAbfHAcDg5gh8ErHBx2bbE9F9aDx3rki+YUTFhoXBVVcBGBeQ5QRbV1mSA1+LLxA22QA0zgEw07TrUVYCCKd9HWTtvjkEhtBo/mbAd+VQp1gIq2381cqly9pOSDdZB6gMupXFZzGLKRuPQJyUmch2XJEXd7JCiuUhW3Y5x1RHsR1jJ2nDzY9SkxTMloCvE5TOLGbJRlFPCG4Sb1zs700cZj+oSuFdjIj9HpA7w+JH5D1/trUkusmvMzrhGqqM/fX+MD/D44N4zm6Ef/jdCN++a0iBki4HZoPGBWgPt1gEkN2FJZNN47d6qFfwzlTGNg1jNEKNA1UG5STm1dQQ3833+nJpQU43XaO6dJNAADDcDg3J4A76zByROxQIJvzQL18bSTUeJi666hH1QWibUpxsojxIMuleqA7KbEaY+zeA6OWRPREX0jiefprOamHDtJNI6LiokT8M0YUKvspoiXgVbP+EO6lpgHEcFGaDZqD4PxqPjJ1pA6Tq4raSLBoLCiQGX8TDUnt74LxTi+BL6se8TsAWc5ICy7BJhI+KnIewzCL57qZCOwjDnj83B4Eg6GYudw7wA1RQP1V1Iuy7bTryxvenk6AchL0dUAfpfxIYY6CSlNMtSlBPzB82lSLtEKl0W7Y+4DphNhm5CRVfuJ6c/mqk17DnToJO1tnP/cCnfHAcKzwO47qHSI6zG1fYTnyiaPb7l+ddteL3O156EsaXXH5snZ0o90hgyw6z2ih6VTQ2jU+F8zun9byHo9Cynq7rDr3LTa59DDRnBa/MRaHOeTPBGTXxZ5Mb4NgVp+HhAM7szBI5AQyWbQO/jcuDtv2FlykqdW2TIuruCl3tEumIwT5Elk/y3KZhKPh4eolw7JUWoIx6fLIC0c32cqPqm881Bk8hokeAx8PJOFzCYgxnP4yiI+Tik9Vge8YKmXOUZBcxPj9L0pygP4ABYvZwEw/b1HE9ke+VszkRO7taHCzVqEVT0B3NxzhBE53qdlwS8AUEAxPNvYpJrX44s6uBeycqNdODpE92Xn8KDFjYF9AImRlHPQjzj/iBb6GKEJRnItqckQVYdwI6ORIkY8Z/2QAyEYjRhzi5A9E4ru6JuVOlvbDk3qw09MckdZhtq/SfM447HM3U49Gr46J5Nu3TyUURT4fZyrmqIJAu1fXCnHVnGIE7wjhqTA3Xlb5K7+3Mnv0oE9GpPjdOftsb37rnDlkxSL2TW1j7SpwEku6sd2A9GwZ8ShMv2mKDgTjS3/gbt/G4wHVtwmQ4q1Q9LWjGs7Ywfoc8qm4zOo75Q5p4K1jHyTfqajptBEb0gtcrqW/mu0r1LcYJUqN0/Fs+Lstuu+k/2OZnLPResDLNEyh9+qPhU6S/XJNiT+O59TXK2llZajktS9X2eMU79/4EDCSbc4CKgpEoAnB6SGjvba1NBziD9WQ28xVyfBOElZFfktnr2WoIkSCqbEmTpyA1ePA8JS+xNlhNfCkL+nGNKlWKWY5pToBHRSkUnvAO1lzkrqFEiTRvaTrEAK4/2xs47YFrtNsjs+R26t9IMHJoQIPhmRP1gFxA6oSgN8ZJwuf2RzheJTB22E9lrWj3K0AwWer1AP8R3tked81O+3kYbayMDEn7NpnRiaM+pDuHs3IZFI4IruD5bgYqd0ldkmtn1VEn9F4r9wD/4tixwbqOBbpU9rsRU4dXGhj81UeE85juwTIl4S8Ad5MpwmVmP/iBvBI1H5g6U2mkDbTWISREmF95XXUJtVfiN9U1qVa9DmCydDI5rxN1/c8RXgOzdT/iV46Dpxn8bdPXt/Ne5rT8mmkB/tDygYe9Q/DvfqrvaTYewaS1sJvr+54eDulQUUcIW+/VM4HbUk2ybVYt3J2m0Bm+gZMBZVeIuZt+WigmLGrh6NqwY0H12qhnbvr3oWKq83q0fbznRz9s0E5XfswtpLSHhDb+3cb+14Dj9dMDH3Lsn6BtA5/lo3l9EF8zrX7hc4t/7ad9NWOHBOB9x93HH30bnAZS5u0UBRv1c7e+QtV/M0724hfhxj1Lazr/W9Lvfmo5rM3uDSgvLB0LtS7yCrituuSMpDt1WZdJtFWlSmgn9ndcPAC/UxgZeafa65JfSN807bXLdfG2rx6qq0kLkKvhhyN/YlWZdPjMr4pVk6AW8vuvKZYGq7cKoCWlneMwf9PPkdVcVhy5Ek+rzHshw+AKpgxq8oCM8if9brmbNVdwqlzsz4LXrCURMUnKrHpdqjVToQcYQ38sEFPtpvj9M+nSWsOapj/W2h/fZA+vqY2LqY+iaBMt3uEcEym66hA1Vccec5Q2WPAGv5WaDwkBhM6HK2HzjbLHKGP8qHqLk8awNodV/K8dV1UK3h1KiulonwR50lE8iun0oPXEeVH6N/ql81MntctCBG/CifT0+bRZKJlRsk3MC/ZgWWLFoOZLkWAixLWKpYSaBKVTWHN4dDjc0xnrXP1o3tiPqWTFsGWNYHqKvGtgEZmaymH77mRf5gnMJS11z18hrpKnCTk+OTWXwQRRez/sXR4Gi2wXUvf6A1V778hnz6eBAeDMQOfR6r5HkTQyhvEN82xpvlDauhfgO+Eett1h26ydysVWDShGg/Vrfp8eAuEn/OC3aeHO+LIrxYCSHDO1b4VdcgQp+zM6fVDbs049V11WAW9KiKOx2nZ/Wyci12T/vRmWfdPMUs6DQ2KFvWjRZtpjm70EOBqKZNWav455dV2ShA00zi8EoOmsSPJs7rRiiBGG6yJ9teUT23+1qTdOczbpqKirpBzVqGRFHPj1DyWPk7Xn24ZuEKFfZ0I451TxFAeGFMWZzMXJK3PmTNDq3l7Rsd3mJHPr+p6tyqqUk07yy/Zme85M3y4rquKWv9wy4LGAnluQzgR579KlC8M01eNMVkH4sEZ5R8ZVW7GtG5o+Gs1U3boAi4G1fWWKgdGrnYnHebzl4fbaprSrapfPaKhVdUqHFDRfe0hcUM3E0Lb2ezuQFwss06IfDGCWog1E/xG7bRQ+cFjiHq3bjRlKTsTbWB9QQzZmmVGs1pnlgFyCTaoE6OtRpPMs4xTJOLIsaKUFS5h69u54uklFxgULWeYT3Bd+YmLNoAtn4g1xzsUt9+9beucmS1OrSbqZhmyT+/fIIK2njb/PgSgH6d1Mep2eeo/afH8uNoNjbzRxT/66g365XpVKa7/trhA3C12U4foEXFqDMzXv+pX/NzzZy1Crcs2nz7p9Vx8PLU6MI85vHqVDDkGpStsSobimdNFMpQLMNZvSaXjZId8qyVWTzTfTqW2bQjWtply3UUb65XbdZLfKCcXUtcsMM0O7eFmdutM6+4W6t5dt5SetnP0W3GC1urLouWE2ltMLsjbALCuvBf6wxtITyndpfFgbKffPWhQ2B+1LUljNLrDjfv+jQEDuPto2XuQ2UOPZveFCf8VDm8QfnAljVtxhht0vfTVvcIifzISoaq5uCgq+YggQC2ys08Z3OEgpM0VMdVdUVtTGdGWhcmS7CrZGt7FbhGP0ufrR3ZMHLItmUBioDvVYoU1bU/PD6oF7b/8tdVVsYzGWC5xXEpOWHjjfgiAnCqCGMjUXs58y9QnPp18bvqnn8OCVuri/+wYPUr4T9VzJ4/Ts7+R4nWuoKsC0vmMXNwfXyMJTaPTg7gQ9U+Y5qqUYemDapfflHk8XQCe2mo4x081tYZQgLWwM08Sd00ApVbYKJjYKrnkySumCnJPsaSNpQyyNNgWC9QZdNBROMcai+sxFYFlD0i5S5V2XJXgHqvE/JKkD0oLnU19xY6hncuKrScKOVvKJci+IywFmjwQf72rqzULYljSvLYOe6r6vvdqHCi+1xRSAwGpzp8a7OPVe18td+ud6y1nhZv3MJNEt6kr6Iq3dksk2pRQpe+epbMTJ1MulXiFNgnAmkihPLWAFmcBHO8t0eI2TtRRWC7MWOnelGbSiGK3/rIMrXdx+rPQCDJrBaYeCt1/U6tDlSmFwUnslWa4gVsRoBSgDoQbOvFY/l5Rf9038IJDKfJNZvKwFh4/aOkLhGP1ADLOtYGQPvIDZM5ICtOvhPbLxd4X6UbftWf1Y5RKxnV/L5MJWoLtPC/FB/geXXLO4M3D4ewNcMD/FwnPaxuoT2rgB+nzsZtzL4uY1lSn9A1qDfCLDfYfglyDxZtw2R4uYkQg3JVXwHQdLLjDcWpWJ3D7bQMR/LLG7JOeicHhuyEopS3osgvVqUuvss3aPlybVJSfh0uPynxb0GIW8l/dED/qYKLRN2HTEozIHZBlbgEmRoRIRL53eSrdEonlhiZWC2J5jAFPbI4ZEMtx2K2QfOqhJNw6lx9VZk8JuT0+++Cb8wyN/8k0/gjXr7YFv2PR7PZbAz/Ztip4gPgnYcmt1h1ATBPXSB2XCCoxSMAMbIrA+yWfK5qYIIpX1Ql5joxx7h7S1FBSyYvq7IXgXa7r11AYG453GNuORo+kVv0j21WymoSZxOYDaknGDgsjsZc4J1o3nvizz+6sle9lUo2BMJV9rSmA7uqRBk0zuSN2cq1p2BxxdG0JZZyp4zTKdXJ4zZeXuBXTgahnl4fvXbMrzngw9s/f/Pz/4xEjpcqdAAPAVLBBqfaNsk9l8u5GBE9DvxMEHVxfxKpyh2KxQ3hN9QRSpFQ4J9IcDWsJdI1HTy12nXCrbM3Np9xXY+2KU+1McnIsdTTSXQLylFo0h3R/vEeWpnHJ8MHrMw1lH+/5ZYs+IPtw0Xb32B4FisRobwBeuO/m6Rkx8mAEoFP9g6McdiFCPzZvom40r7zqIhvBC+WrtG6l12cqxJz+7eVast0OmBahqPfam9bOZQL2Z2wKXeyPwyPH1gG1snIptF6c862aNq/hVS12Te14E6f24LrgmJzo+xUk0/NFHyBC7+Mr+V4tQwJCwhkqGZbY8P9L+DN4pvQbwAA'
extra_task='controls'
if [[ ! ${PROBE:-} ]]; then
    export PROBE=1
    rc=0; log=$(mktemp)
    bash "$0" "$@" > "$log" 2>&1 || rc=$?
    grep '^::notice title=chunk' "$log" || true
    grep -v '^::notice title=chunk' "$log" > "$log.rest" || true
    grep -E 'of them took|wrong versions rejected|tests, .*wrong versions|verified=|^clean 1/1|^ +[0-9]+ +0 +0 .*wait.o$|^18 tied words|OBJECT-DISASSEMBLY|^ok mutex_word|^1 checks|\btests in [0-9]|wrong inputs lose' "$log" >> "$log.rest" || true
    tail -40 "$log.rest"
    echo "::notice title=verification::$(tail -c 3700 "$log.rest" | sed 's/%/%25/g' | awk '{printf "%s%%0A",$0}')"
    exit "$rc"
fi
compare_wait() (
    set -euo pipefail
    if [[ $(uname -m) == aarch64 ]]; then
        v=$VERUS; extra=(-Ctarget-feature=-outline-atomics -Cforce-unwind-tables=no)
    else
        v=$VERUS_DIR; extra=()
    fi
    d=$(mktemp -d); mkdir "$d/old" "$d/new" "$d/crates"
    python3 tools/crates.py --plain --out "$d/deps" --verus "$v"
    mapfile -t plain < <(python3 tools/crates.py --plain --out "$d/deps" --verus "$v" --imports rustc) && wait $!
    cp rust-toolchain.toml "$d"; cp -R crates/velc-wait "$d/crates/"; cd "$d"
    for version in new old; do
        if [[ $version == old ]]; then echo "$old_patch" | base64 -d | gzip -d | git apply -R; fi
        rustc --crate-name velc_wait --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc --emit obj -D warnings "${extra[@]}" "${plain[@]}" --extern "vstd=$v/libvstd.rlib" -L "dependency=$v" -o "$version/wait.o" crates/velc-wait/src/standalone.rs
        (cd "$version"; objdump -dr wait.o > wait.asm; size wait.o; sha256sum wait.o; nm -S wait.o | grep -E '(pthread_mutex_(un)?lock|mtx_(un)?lock)$')
    done
    if cmp -s old/wait.o new/wait.o; then cmp old/wait.asm new/wait.asm; echo OBJECT-DISASSEMBLY-identical; if [[ $extra_task != bench ]]; then exit; fi; fi
    diff -u old/wait.asm new/wait.asm | grep '^@@' || true
    if [[ $extra_task == guard ]]; then cmp old/wait.o new/wait.o; exit; fi
    if [[ $extra_task == inspect ]]; then
        for file in old new; do
            objdump -drC "$file/wait.o" > "$file/decoded"
        done
        python3 - <<'PY'
from pathlib import Path
import difflib,re
for name in ('velc_wait::normal::finish','__pthread_mutex_unlock','mtx_unlock','__pthread_cond_timedwait'):
    def body(version):
        text=Path(version,'decoded').read_text(); start=re.search(r'^0+ <'+name+r'>:\n',text,re.M)
        return text[start.end():].split('\n\n',1)[0].splitlines() if start else []
    a,b=body('old'),body('new')
    def branches(lines):
        return [m[1] for l in lines if (m:=re.search(r'^\s*[a-f0-9]+:\s*[a-f0-9][a-f0-9\s]*\t(j\w+|call\w*|b(?:\.\w+)?|bl|cbn?z|tbn?z)\s',l))]
    print(name,'identical' if a==b and a else 'diff',len(a),len(b),'branches',branches(a),branches(b))
    lines=list(difflib.unified_diff(a,b,n=1)); print('\n'.join(lines[:26]))
PY
        exit 0
    fi
set -euo pipefail
# Named locks link their owner into the TLS robust list. AArch64 uses the native thread layout.
for version in old new; do
    nm -g --defined-only "$version/wait.o" | awk -v tag="$version" 'NF==3 {print $3,tag "_" $3}' > "$version/names"
    objcopy --redefine-syms="$version/names" "$version/wait.o" "$version/bench.o"
done
cat > run.c <<'C'
#define _GNU_SOURCE
#include <assert.h>
#include <pthread.h>
#include <sched.h>
#include <time.h>
#include <stdio.h>
#include <stdint.h>
#include <string.h>
typedef int op(void *);
extern op old___pthread_mutex_lock,old___pthread_mutex_unlock,new___pthread_mutex_lock,new___pthread_mutex_unlock;
extern op old_mtx_lock,old_mtx_unlock,new_mtx_lock,new_mtx_unlock;
static op *locks[]={old___pthread_mutex_lock,new___pthread_mutex_lock,old_mtx_lock,new_mtx_lock};
static op *unlocks[]={old___pthread_mutex_unlock,new___pthread_mutex_unlock,old_mtx_unlock,new_mtx_unlock};
static _Alignas(64) uint32_t word[16];
static _Alignas(64) unsigned long value;
static pthread_barrier_t start,done;
static int cpu[2],n,which;
static void pin(int i){cpu_set_t set;CPU_ZERO(&set);CPU_SET(cpu[i],&set);assert(!sched_setaffinity(0,sizeof set,&set));}
static void run(void){op *lock=locks[which],*unlock=unlocks[which];for(int i=0;i<n;i++){assert(!lock(word));value++;assert(!unlock(word));}}
static void *peer(void *p){pin(1);for(;;){pthread_barrier_wait(&start);if(!n)return 0;run();pthread_barrier_wait(&done);}}
static long stamp(void){struct timespec ts;assert(!clock_gettime(CLOCK_MONOTONIC,&ts));return 1000000000L*ts.tv_sec+ts.tv_nsec;}
int main(void){
    cpu_set_t allowed;assert(!sched_getaffinity(0,sizeof allowed,&allowed));int j=0;
    for(int i=0;i<CPU_SETSIZE&&j<2;i++)if(CPU_ISSET(i,&allowed))cpu[j++]=i;
    assert(j==2);pin(0);pthread_t tid;assert(!pthread_barrier_init(&start,0,2));assert(!pthread_barrier_init(&done,0,2));assert(!pthread_create(&tid,0,peer,0));
    unsigned kind[]={0,1,2,128,129,130,1};
    for(int r=0;r<=20;r++)for(int k=0;k<7;k++)for(int t=1;t<=2;t++)for(int i=0;i<2;i++){
        memset(word,0,sizeof word);word[0]=kind[k];which=(i^(r&1))+(k==6?2:0);
        n=t==1?300000:65000;value=0;long begin=stamp();if(t==2)pthread_barrier_wait(&start);run();if(t==2)pthread_barrier_wait(&done);
        long delta=stamp()-begin;assert(value==n*t && !word[1] && !word[2]);if(r)printf("%d %d %d %.4f\n",k,t,which&1,(double)delta/value);
    }
    n=0;pthread_barrier_wait(&start);assert(!pthread_join(tid,0));
}
C
if [[ $(uname -m) == aarch64 ]]; then
    (cd "$OLDPWD"; tools/aarch64/check.sh "$WORK/run" "$REFS" "$VERUS" library)
    cc=("$SDK/bin/velc-cc" -mno-outline-atomics)
    libs=()
else
    cc=("$MUSL_PREFIX/bin/musl-gcc")
    libs=(deps/rustc/velc_lock.o)
fi
for align in natural line; do
if [[ $align == line ]]; then
    for version in old new; do
        mapfile -t sections < <(objdump -h "$version/bench.o" | awk '$2~/^.text/ {print "--set-section-alignment=" $2 "=64"}')
        objcopy "${sections[@]}" "$version/bench.o"
    done
fi
: > samples
for order in 'old/bench.o new/bench.o' 'new/bench.o old/bench.o'; do
    "${cc[@]}" -static -O2 -pthread -fno-pie -no-pie -Wl,--gc-sections run.c $order "${libs[@]}" -o timing
    timeout 150 ./timing >> samples
done
echo "$align"
python3 - <<'PY'
from statistics import median,quantiles
from collections import defaultdict
s=defaultdict(list)
for row in open('samples'):
    k,t,i,d=row.split();s[int(k),int(t),int(i)].append(float(d))
for k,name in enumerate(['normal','recursive','checked','shared','shared-rec','shared-checked','C11-rec']):
    for t in (1,2):
        a,b=s[k,t,0],s[k,t,1];assert len(a)==len(b)==40
        print(name,t,*[list(map(lambda v:round(v,3),quantiles(x,method='inclusive'))) for x in (a,b)],round(median(y/x for x,y in zip(a,b)),4))
PY
done

)
run_orders() {
    python3 verification/writes.py --wrong
    CARGO_NET_OFFLINE=false python3 - --verus "$1" --out "$2/orders" --jobs 3 <<'PY'
import sys
sys.path.insert(0, 'verification')
import orders as o
o.TESTS = {k:v for k,v in o.TESTS.items() if k in ('mutex2','mutex3','adapter2','retire2','named2','cond2','again_mutex2')}
o.ROWS = [r for r in o.ROWS if r[0] == o.NORMAL]
print(o.TESTS, [x[1] for x in o.ROWS])
sys.exit(o.main())
PY
}
mutants_named() {
    python3 - "$@" <<'PY'
import sys
sys.path.insert(0,'verification')
import mutants as m
names='__pthread_mutex_unlock mtx_unlock unlock_entry unlock_and_end lock keeps let_go give_back finish unlock unlock_any unlock_answer mutex_unlock unlock_and_stay wait_in_list destroy mtx_destroy pthread_mutex_destroy retire record_end on_take on_release open_mutex'.split()
m.ROWS=[r for r in m.ROWS if r[0]=='wait' and r[1] in ('normal.rs','standalone.rs','mutex_state.rs','cond.rs','c11.rs') and (r[2] in names or r[2] in (None,'const'))]
print(sorted(set(str(r[2]) for r in m.ROWS)), len(m.ROWS))
sys.exit(m.main())
PY
}
regen() (
    if [[ $(uname -m) == x86_64 ]]; then parser; else CARGO_NET_OFFLINE=false cargo fetch --quiet --locked --manifest-path tools/ledger/Cargo.toml; fi
    export CARGO_TARGET_DIR=$PWD/target/ledger
    gens=(tools/ledger/ledger.py verification/proof_map.py verification/contracts.py tests/contracts/table.py)
    for t in "${gens[@]}"; do python3 "$t"; done
    python3 tools/ledger/ledger.py
    for t in "${gens[@]}"; do python3 "$t" --check; done
    python3 tools/ledger/test.py; python3 verification/proof_map.py --test
    git diff --stat -- docs/porting tests/contracts
    git diff --binary -- docs/porting tests/contracts | xz -9 | base64 -w 3500 > target/payload
    [[ $(wc -l < target/payload) -le 8 ]]
    i=0; while read -r line; do ((++i)); echo "::notice title=chunk$i::$line"; done < target/payload
)
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."
task=${1:?TASK}
shift
jobs=${JOBS:-$(nproc)}
export PYTHONDONTWRITEBYTECODE=1 VELC_VERIFY_JOBS=${VELC_VERIFY_JOBS:-4}
unknown() { echo "no task $task on $(uname -m)" >&2; exit 2; }

if [[ $(uname -sm) == 'Linux aarch64' ]]; then
    verus=$(realpath -- "${VERUS:?}")
    export VERUS_Z3_PATH=$verus/z3 VERUS=$verus MUSL=$REFS/musl-prefix SDK=$WORK/run/sdk
    out=$WORK/run
    mkdir -p "$out/log"
    build() { tools/aarch64/check.sh "$out" "$REFS" "$verus" build "$@"; }
    if [[ $extra_task == inspect ]]; then compare_wait; exit; fi; if [[ $extra_task == controls ]]; then extra_task=guard compare_wait; fi
    case $task in
    verify)
        python3 - "$@" <<'P'
import sys
sys.path.insert(0, "tools/aarch64")
import build
unknown = set(sys.argv[1:]) - {u[0] for u in build.units(None)}
if unknown:
    sys.exit(f"no such units: {sorted(unknown)}; files of a crate that is no unit are proved in the units that include them")
P
        code=0
        python3 tools/aarch64/build.py --lint --out "$out/lint" --verus "$verus" --jobs "$jobs" "$@" || code=$?
        python3 tools/aarch64/verify.py --out "$out/verify" --verus "$verus" --jobs "$jobs" "$@" || code=$?
        if ((code)); then
            for log in "$out"/verify/*.verus.log; do
                if grep -q '^error' "$log"; then echo "== $log"; grep -A14 '^error' "$log" | head -n 300; fi
            done
        fi
        if ((code==0)); then if [[ $extra_task == controls ]]; then mutants_named --verus "$verus" --jobs "$jobs" wait; run_orders "$verus" "$out"; extra_task=bench compare_wait; python3 tests/contracts/run.py --verus "$verus" --lib "$SDK/lib" --out "$out/contracts" --jobs "$jobs" wait/mutex_word; else compare_wait; if [[ $extra_task == regen ]]; then regen; fi; fi; fi
        exit "$code" ;;
    mutants) mutants_named --verus "$verus" --jobs "$jobs" "$@" ;;
    bounded)
        python3 verification/bounded.py --kani "$REFS/kani" --vstd "$REFS/verus/source/vstd" --out "$out/bounded" \
            --jobs $((jobs / 2 + 1)) "$@" ;;
    orders) run_orders "$verus" "$out" ;;
    contracts)
        build
        python3 tests/contracts/run.py --verus "$verus" --lib "$SDK/lib" --out "$out/contracts" --jobs "$jobs" "$@" ;;
    suites)
        code=0
        build "$@" || code=$?
        for failed in "$out"/log/*.failed; do
            [[ ! -e $failed ]] || { echo "== $failed"; tail -n 60 "${failed%.failed}.log"; }
        done
        exit "$code" ;;
    script) bash -euo pipefail -c "$*" ;;
    command) build; bash -euo pipefail -c "$*" ;;
    *) unknown ;;
    esac
    exit
fi

[[ $(uname -sm) == 'Linux x86_64' ]] || { echo 'needs Linux' >&2; exit 2; }
source tools/env.sh
# The parser of tools/ledger, which no cache of this machine has; Cargo.lock has the hashes.
parser() {
    CARGO_NET_OFFLINE=false cargo fetch --quiet --locked --manifest-path tools/ledger/Cargo.toml ||
        echo 'no crates for tools/ledger: ledger.py, contracts.py and proof_map.py cannot run here' >&2
}
build() {
    python3 tools/lab/quick.py
    bash tools/quick-build.sh "${MODE:-matrix}"
}
if [[ $extra_task == inspect ]]; then compare_wait; exit; fi
if [[ $extra_task == proofs ]]; then parser; export CARGO_TARGET_DIR=$PWD/target/ledger; python3 tools/ledger/ledger.py --keys wait | grep -E ":(wait_in_list|live|private_cond_wait|shared_cond_wait|__pthread_cond_timedwait|forget|swap_at):" | cut -f1-2; python3 tests/contracts/table.py --show normal.rs:live | head -3; fi
case $task in
verify)
    known=" $(python3 verification/components.py modules) ldso "
    for unit; do
        # The core and the startup code are proved by the whole build only.
        [[ $known == *" $unit "* ]] || set --
    done
    if (($# == 0)); then
        # Work in progress has no pin yet.
        sed '/^python3 verification\/boundary\.py$/d' tools/build.sh >tools/work-build.sh
        exec bash tools/work-build.sh default
    fi
    # The script of the release with other units, so that the options are the same.
    sed 's/^    all) modules+=(ldso) ;;$/    all) modules=("${@:3}") ;;/' tools/static.sh >tools/work-static.sh
    ! cmp -s tools/static.sh tools/work-static.sh || { echo 'tools/static.sh changed; adapt work.sh' >&2; exit 2; }
    mkdir -p target/work
    bash tools/work-static.sh target/work all "$@"; case $extra_task in bench|layout|inspect) compare_wait ;; review) compare_wait; parser; export CARGO_TARGET_DIR=$PWD/target/ledger; python3 verification/proof_map.py --test ;; regen) regen ;; controls) mutants_named --jobs "$jobs" wait; run_orders "$VERUS_DIR" target/work; regen; extra_task=bench compare_wait ;; orders) run_orders "$VERUS_DIR" target/work ;; esac ;;
mutants) mutants_named --jobs "$jobs" "$@" ;;
suites)
    build
    pattern=$(IFS='|'; echo "$*")
    python3 tools/lab/commands.py . "target/work.json" 2 "$pattern" ;;
script) parser; bash -euo pipefail -c "$*" ;;
command) parser; build; MUSL=$MUSL_PREFIX SDK=$ROOT/target/velc bash -euo pipefail -c "$*" ;;
*) unknown ;;
esac
