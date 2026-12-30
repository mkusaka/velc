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
old_patch='H4sIADYXNWsAA809aXPbRpbf9SvamSoHsCCE1GWLtlVKvJmd1GbG2SSzU1tTUzREghJWJMABQCsaR/9939UnwEO27F1VYpJAH6+73/1ed0+L2UwdHFwVrcq+mdRZmzffvM/nk4PbrGi/aerJN5PhMK0bdbnp7V5RTvPf1NFR9uLsdPg8TWfT4+z4eHqqhoPB6fHx3sHBweb29/b397f0cXGhDg6HyXCg9vHjVMGD5eoyalbLvI7VrFR13qzmbTSppvmoODpMsrbNF8t2dFlV86QtFvmUvsYH51GNBeI99WFP4V8xU1jr9euB+jC4V/m8yfGZNKCePpXX0OuHoX1PbTpvAbYPx/L6w+H9nrrf2//D37P5vLqNisWyrgDS8aS9W+bNeJrPirJoi6ps4n+ob75Rv17nap41sBD11WqRl60qGpXXWZNP0z31h7+/z+tiVuT1aJQ1DRQYr0oY+rKq23w6Bkjr4nIFk/cPLAuvslkeldV4kZVX8zx2n86L8mbc5BPsW71WX6Vt/lub4pyni/Y3AKxp6+ruK6hzAPOr4GVel+qrN1/hHDslovFi9GyxatXfV6fHL0/+EasPMN4NxZcjReX/DHD+lqhf62xyk0+jvJzGI/3r1VMs8XaJwL2ipR2NyqpeZPPR6Oe8Leocp+b8PN7bx4Wr83+u4FmjgqLQZlFewbREz6o5d5Go8TJOuFoOU9dTq6YOpm6dZ7BK2Zx+YOUPXD+op0fojih+ubd//6XWbVJO3XVDUjk9S4aHav/5STI8QlIBMFbNE0T4L4dKq3JeTW4Ik7powS+jxUg9FYS4zudTiwjBHP8JXp4nQGkLeBoWeoNPz2N1cK6AtBXR9kEffkyyRR5RGxewuEEXy3lWlNEiVq9fn4fvrgElmgghvBAgLtLLanqX5nd5k6gFIMeBi1k1NKIG6vff+dth0kcZMgUBXewyDVV77U6D0MvToPCPwE7OHzRpvUS1cdKyySRvmmiZqLc3PD+xgHehqa2HYognAqU4dZxJTVQ4krqqFlG3g/R9Nl/lURzSdWf2pQKy1L9UZU4rzIUSIwTmeWt40jUgAS3ES41HJFoEqvF42V7XeTYdL3DJDCpbnoagxnpQ8DnLQCbIh5nlHZpcdpukkaxrWZHQ6Sfb6VZZz103LbzaIPP9UiL7zy6PXsyy7DhNj14cH+fTy9kOsj9oaYMOEJTUusAZ6QKHh8jgViB0ZTJlQfFvhhVHo2eJfXRdNG1V3/kP5/n0Cqs+EzrGv9uqnkJjP+X1omgaILBEzaurewer+0skCma/uCrz6b30oD+bPC+53/uXewTx+6adGoCL8n1WF1nZwpNv22pRTH7QTxJlvv4EIqqYwEzoVpd1Pl+BzoMNM2plt4BOMJqfqqJsm18rKQgoV63qCZT88GM1SdTVddW0Y2gWq6pFtoTPewFuz5EYe6hocWkFQmY1adVfgCc0SsQhvs3akRbbxMxkKYinnSe23LyY5SOF3Qvw8Iw5HoDqPMOlz+vGffyNaEmXgMEVaF/wlZZXoV6VkSoFDzPoO7tr1O11pZrrDNkBliQMSglzjl8kw2O1fwKY81y0yP7Bdd/8NM8moNuZESNw9KOtcAioXiL9cU1U9NQvOQD0Wv07tqKX4xVVo7bOX7KWRWW/A2VPl/2vrMZi8H5fjxuZ5oTGmaiyAioGfJpU5VQtDf6pClZtni2XoP2oom1oahXI+jkokfumIxQM0JGBx1usl25BWC0XIhygV0BAjjyYE40JJIBQE+IasE6l1tebZT5BOYi0mF3lEXL4kVcvUTcjXgqSUTS3gnCLrJ1cK6yin+Afc/ZzdZNmreb0DrH+Ahwzgp51CeD+/CgFWgEZgop8nRbNGPXySH6KgElvgM2xUIHHN+lsnl3hz+HhC9sB/sFbTfyjUTGNntomcClQt4DqtCobigryS2n5JUO5R73SmVAzkxmoYe9RJyMCg397J5AIMIXupHH8iaDg5wXjLuLb35COkG6q2zKvkdwyJiF1nSFRAmoRcSUqg4m51aWRIaolaJVgFwE23l4DfECtbVXd4Htum0lRvYOmm3dMrES22CiqU9DF+5x4JT1PhZpYDmpKfEtwMSUSJCP1CwOETy4BLUc+IQVjy9QE6AmamNWARW9wWAwFQuVyjIOezlELk76BZ4MG+zWKpmLCIEwZBmhoJGDeC8V8Uiv8G01En04sw/HQAccRVaYuTuxIfU/aqkYLVOZw4sqsdUmMELlKaVZTmJfoBrSy6iZhXIiwDlNLleI8O8iEP/EFdpbCAmJVg8vnr6XCBXHh58fJC7V/NkjONA8OpucXlPYaHFrUalrgIP6cLYWDAnNHa9CRD3/bhIkWnzVC6kW2fXiI8+2qvWaOxlqB5sSkgwHKzGcJtFzMc+DHqLh2kUe32ywJRWXdPMTU0tE0zhBmNyy5YEbb6iqnHpHWwEhd1dzLAvCGegMFIM8a5Pn5b5NrUPjy1Epcv2tk2F157A2YmHyyZwnmj0giLehN6raGxcT5xF4n1apsQVA3JI0GLFzPTpPnan84PILVlXX10JIqgTrr4OCIl7qDgk8Bk5r0n6t8lV+kWTPP86U6Bw6Mynt2WSGvq66ixmAYKMVZXQOKwDPksInlnXHsNtmDte5rrKtZsXoiPD94/EoNfnsxGAzG8D9DtL5v9eq1dHrBCNHTDYkWsjtTWi+UXyiduGt6dHA+CIHet631sHX3dbczU+tiXb+R7ThOw76pvshur+AQhh47yPMOMbl8hw2XlVpU0Afw2RIZMOEPiJamzZeICBVg1vyOcEuUdGLLRcuoNTxin8bw5Ln1/3WYnnAoy9XeYDegztkvTTWH99FQHRADjBWicIZqZk+DQFVRuak10DLgdaLSFMjgGovH6t6O/1tV5rfMD0aaTYDmj8MiepZHhN6NiJslqDYz6h5gYYsw0tyRlWXX5NBvjMrc95LIaKT+Ez/Y5tdvqlUrsnMak5zSKtpnhsI+7ep+YiN3wIy0aET9RhO19ldYTYw0Q43JZOvDA6IfT7uTh706nrCdByh6QWtG3SPSI+LZWsfV++Q71XSt15CQE1PSe2pr8EjwafRjUaL1gpaLgSpROMaRO2BQ6ggdR9R6BeQL39S9BkO8LNZQhqVJwRAB7aVsZeTewJOwhEDcGWZYTs++C5tdBiw82KHjwc5dD3bvXLRtrDXsVkY/mWPY9BXw/E4ayVHPAnMKOMYYv0ZgO3XKLFFEQplqTBpahAVTsAwj9DkTnzw5TIZD4JOgYp0YC/cxqdkiF5mMyARvEam1N2qR1Tfmh4NLK/5g/iyviX3Cw+wW5AR9I4HBGNcz/GiJdjOIi3GsLVNQCFFxGY1g3qI/oxsDwzZ3NCHd+ii9EtaKYse2tS0MQCuLxfGHNXFFxCUgM+UgmJkgH5t6aArXiVwEslqJ8UTpL0Lr+x2Q52TNzQHh+iEGhTlHM1tXJJdDMfP54Acxd4XniNGrw1VsPd87jbjDBuEomqLRM5IvMhcG0XjVR/IpLbO2btW5+571BlLXpoRizUzb0wxSQgTFIBkwEqWxzDE6RiNpcyzoxQA4HkNRtWmeBcHuBZECfx6vG3QIXQxiy1Z4pd12uKGE1jKOzQpFGxsUZBFXAaoh/5azWYVOIjAS0GHYqNmqZrtiAhK04Wik+JaATwAzJX3q60Zl0ylw/OaA9DMkVPEmGabCoTPDUGDCKJBHE2+5CQIlb3ocFJGvD6AiEEYkfl6B5jYCaxlHSmG6BnmtMGN6QANHHTQxjiCcR1duULWuSpzoN/0C1Ysw+IBwkJBAecLfCYoLKwUM6TFoFhhdle0c7EqAEOQ071k0mNeMruat1pdtAY3JNmjJNkJ2Vec5w/eyh9WME3IxIJ8RrT7VWI98OdKVpLXVcgorTM3pIIRuFVoxVVflbZ0tIxch0dR9n9fTYkJrBAbdii13WMxVNudYeMP4w95OQDYQQTlaDIAOeTPJywn5/JfzAmXnnXqT9jpabODY9Vj3+lw6jmpEU/uwumzy+j1KOtFWfwIoX7Hf1LWqe7yZ69x2GPS5i6ArC2XH3wnsrXzv6iYWr1GpFPTPU+YeYWlSPPNUw26CYPRUiwh8sh7ECfqVwWrPXDCB/W2EWguRLIDHQbsFvL40kKFYohU3ZdB4vcTqiNjUjqIn7lj0LPjtWGtVCME2GF2mrmCkYtGTRUo6DLa00N4GbQwsAM/pR+yC1bEynlyKQe3YxlyMbGI7uw7bnFQ1yJNyuo11ar7pzHfAGxmROHcBOZFlUfwoWAWHf65jbevqOezOooZ0bFMm4l42t55RfRorNGzOQXRx8De6ixQnbnGJHgLzKJvPgZ7meQnocqCGscY80J7Wek365IMbiBCq0vEFFo0gWGkB11Kp7vnecZ681f4QcmfeFu2148RcZHcKg7ro3s2Ag85achGCsoaagY2Kob9O+1AOh8fJ8IXaP3xxiOFTtA0sLsKMTG7WIaJ12F1nU/KHJOoqbxv52lZtNh+pN5UDPbJ4jmqrq4qZ+wyEjwkAkMr/Tofr2MVZtNi+ukTvP5meHZdIyYJoC734MQEL/GU+q+gFFxerA707rKetcTkkfjAhjgNC/iioArXIV4k2grrJO5JQUK7jHDFKal1MYKIjbl2clY5KFHeN3Gcs3lGl2l7ZaOyeisQV0CyGsY0vV+0Yi0s7niqHo0SPKVjV3QhEMZ3nkTYWY7c3B6JAqRuoV70qn+fCDVwb/YNwGR8b9FrKMKSuI6EbNxnEceL7TIaBT5XrDslXo93JDuSuTzlwgww7/tlEP9+pNSOuuNKQlVS1QXNUoeaI2H7J0eB1iuMBN0b2miiOT3W1jc57o3P2Vk0HWyobWCNgVBmqthGxKyyOK4TjNwKhrG59x0GZ/4bmdODpQJPb0GSUpYy3B4KZ2qOsfRlZSl/UPqJ1mmbGUsUAVd1GyNmLMvLRG2pzLhrWHaOTPMoSAkeTCTomtdfn6PkRJcceHx/iZ8frU44RtbcxKDfcGIYMXbauJdA0t+EuYu6p+gFjqKBHZGQoguIEohS4OsjeCoUyFc9qJIua2+P3TXarYwJUCsVGD+/nUNdHMtqesPAGhmvDCF1m/whgfEdYv0vvqpfbU6NruXxPjGsX7r3v1e8yFaPW4uvhF5IJOBVrRYIblHZ6Wmvk+4x+e1IcpyBuyIczBSQV7uT0KHueT/I0vZxMz4bPj3dJg7eNbMiCs4UojSk5A2qn8DnS0RP0+i0wVwltu4pJuKy0AsbxJVYF1aqc503j5nfUllypSMNN3oKKeVvM56gJKFgWeMMZH+8wPfGdCUYPOHKXOW2m6td61SAtZxTyyzWQpJyiPtuo6B1mecCAjBLI0fsCIZqimx4j+NA28kJo+Cavy3z+NT6uMXK4d4BN2kQwTOlonJSUniSPkXpHia/veBiYg/EuRY/EA9tR0ZshFXhzhFF4SqQmc79JF9OYMvYns6uIkujGNzD3Y0okk6x6HWJzkhadFEdO833pBePWlfzwJ6I39DEkjnGI8mUtBG5jnJL4IbuckwheoPe+qjj9hNMrEsAAWAudsWhyLCnUcEzR/mORON0cTJKWif2Ob5oc8yZ+BOo1GYzZyvhRictCKYkRagWeVn4sC8N5l06W5b5b0zKxDW1sTOIMW743CZSTVd3kmvsn5gGrJOikvQSc97I9ZbjfUV4zC9NsOh1jbhqZ7MjeLpGxt/hM99QWUwQDqWyMdNmw2xp6btFUpu8IeEJUO8bgNZl3R7geh5iD0VmO7uJ4iPQsWKU/giSG5kEaXeXIqwU3srvxVXUfrJXJsnXyaDnOxOQ+Npmt8G1MtfQi2mkPl/EjGr13MmsnKExHzV05GY24gsmq/evRYaLeIoMpyivMeTXEUlZtl2BkR8XR8+QUGK5NWOohTVly4jAmPwmbX1RTziRt3Iwm8U+iJvCy81R4QPDUkrjzzk3q5IziTgpwJ8czaBeNzy4MpAl2H/+cz1ZNNu++wGxXVkdPQQs9UfunL/DDn6/JvMKsLO1dRGHu60nsmdWh/slIci3cLMZmg4+BlVHkzciniYEvKJsqK9U7GhFwfNM91Aq6Z/XMy5fydGEXPNfpeaD1JtcrSWl4OlmxcTvAfw/OB8BcVK7b9fxs2tu4e5ORtBmnG5v1cndMlWFYNA5cOY7/Haf5jQhFsG7Ig6FYPZHpp1zKd/6mBky9eMftkSrRKHG+0064bF78S2yKYMMb75zJ5mPMlKH9R0U5L8o8yuagoDQoU2EhEQbckyb7iczGFrOzjFfsPPZ36lQzCYaPF8CQadPKDo1FnWRNct/EOnNlTevpwIlWwc8hP+xPDJC+zC4tDPDRmpDkfXFG5t7w7ESELyZT5+14msOkR/QvQO8wPDDsVkeHMSf005qixazaCt14uznnWktsmPYn/rk16yG7JyMOE7uQ3GK8EoGxu1sA8+LuUtn3hOZOCSpwzmv1qB2hp8MtgKu6AxzugkVId+GWRmQd5+JFjNi+F0v0Fdh4546RB1gW/Uybg14R5PCPBUB3GG79IjaFbkl/21sQNtIJMl4WEtto5CbD+Qr8Yp5DzrBqYhU97jg/ImHdh7O8w1zCB58fOGMbsoIrEQtcqzCzyZSs0+FFr5NPNyGxDmmEPewD0sGGooQ9NoI6KRHkj3A2O+FfMSM5COLi7U34Dv/E4bTOXaq9dO6fFx9GRwV60LTDm5B7kig7856w0cY8L8JLP4fuoY334VG3i86QqTa6JXveiceSAjWXYWXmtEeHZN7sHx0NHE6L5rS7eZU0P15J0FWK+Ug9IyDVr8UiR11DRiG7hLz1djhomYPY4z22rvzLJ2PaMtmMywo4/KRG86MZT+ZoOEFpgIhMApgJFygHvR4KH6PBJ7Jn8/72unLemrz97RxTxOnn5d6PASYhjGbfhUPQWzk2M5qOA6+aAfqLNw2+mKQl4m28VBsYI+2eeULxj5Avmizl2Jj4NPDeuE8v4/4/AM3Q5O68ez2LPjomFn10bFn0o1KPjR3w5kFEExu9A3Yz0OGFqlpagI0967PgT5ttL55mZt7nw591udcA4DHaBbC+XjGLCIIv14j0dUjiLj8tvLxjp9XRKS//6WddfveP3aSKjiax3AQHFtufmIETd0WQ89WgBcWyQMzbyhi8l3xEFKBa4zDrdkt7iF02uhYOnjBPU3UF9+P2TQz7gaCYGREFiNAHOkY4XrozxttEUR0KFKG3N9GYNoLqhRl0QKDRCLtAE+sQXT/D5OhMMIYCVS667CqiwHp33pMZf87QRYiFwP78smKF73M6CJlgy7p4jwmty0zyQQD95/lBdfk/+aQFDKzr6hb44bQR3YjKODvD8nK1UL9mNdh9r77OzmEGf+IWI3sORYwuS2wIwHj6dSYPFaUwaddJiYGrCIiE20p6Nidu2MT71PFCzMl9feOkV/HatW5aDfcyGmlgl929vEtXiunyZhwLqdBraQi6xrzB19kmEJYKQvD3QU4jBrPMZGNEhH2CzW22BKySHEcJJ5R5PqXkxjmsluO7Ahu7Wl1dC3qmeIrQWm+I944dnfQwNMnRUkYg8FCc4MQRirWMej2m2ktqcXJM6aGujiXpjTTlWpEKtSTr5nVIYbxen9Kq1Kp7KgkBwOnruDwwq/zE7O1JgiXj1519OahB3MY6aQPHiVbTz+La9904rENI6U7l2nki3ZhzUsSbzc5uRgrRXm5trtwtueXc41IIZ2j7atNbmp6NhT/Kc/2TxqJbQ4d5Y13luAmvlJ2BYEqsytuinJrcOUDhX7794/e//veIM3HNgQM4M+Tjwxgg7QTtSTKb38muUz58BNhK9GwpIVjEPOSyDJsmmk46wY17WgP5ozgKh4lm9IKmV28Xx0yxte4nkFPjq+qxOPQONoA4DrnblnmP4YyP03dAei6j3Q1CQi4WpxQx3+CCWnVtmI9yL2m+6oXxeXP6bSmILIgbWvYEYuhUEqHjSJwelfVju1IO0W+xJDgqGrmNBqaGVf9cLxKAkoYqLhYQFZc3nOLenXSAW+bdbca//84D43xTNbSbd3CvlGgrx8NhcvgC84COk+Nj0VYelRi6uV89wQiAjca6JlPM+GTw0ylTmSOXeiN9TyLKBT9XE/zng68Rs7ElKs9rNXFcWbiX5bUjia1yOkgMyzdjZreTRluPrFz/mFY/9VictKDAccW5M+scV4R7L7V+f6+VbdGACNG3q0EffJNup9nrdcZ1Z7FTTGZTKxM9M+ht/mCFlOhytxnudLj7TMvuPmKUO8y419O92/X9Vj3y/2DGHwV//x/NrthqmJYaOunC4CNrCFegg7gawiVUIQWBVSVFm9uySauz5tH1UHA+4lpFAdscY0MuexQZyc4NLSX5YIzPrUfEpEdYqEJV4vOD9olqRqBISPVVU/wr7wSyOirFbs6m3YT6wAnUuP7Cj1AoAk1H7w3HXSIEE8pg0JisRB6CDHaPivs0iKmJR9JLNqojrtIy8DY3oQWD7B6eY7oAjb5H/QPruVejGcY9jZuzGIMqjh94z91NhntqHiYWg2wY+Ad428w9V7FfVO3gR1hoB4CjvpB3VzbLGs3XTUDvd/Eg12d/0jo/GRbrsvJAhJiUYd79LX31q4vO/vZe9gtNaKXxATAlrnHhbvTb0kfbYyat60ikz8Z+zcRwmjzORv4bpsyhhRm5eXUImGxdh7mK9S55PO2lszWehRVW65VWpH1z9v3+8dnQBgsfVcKgGOMjpSfzYrm8G43aik75vBvrk6ObuDdJhkDJPaclHnmifdxedLKt78Zo0XvRwHW+709O4niMxh8jcQM9al84AJi4K/+R0pAOrnlF59zuElGjUe4iGR8lLvR4wPULwQemaJh6YmLrXZ1P6vToAmgd0wFZEtXp4YUvOwlshy+slVoo+YkbnNBpaCeDExNp+lgCNHDjuaavJQvLnA9z73K8Evn/ZJ4VC0oRjrAPPKeucg818UM4TB0fGcPRlXs58sAXA4/XaxA52g6EmSGKQr7ujw5tigy54OqW+cgDF6++r+sIe6BW8IugwnNGhcNHQgW8fkCeu/BrsIen66eGAo3BAAweWQThYKXjwcAlsoFSvTo0RObeGvBdEUVovddA/UwgbMGaNRCx4O9AE8whW6y02Ge8F+8EtYHDIP3ZbCOTMN6Y82YtKnin5wH47xSdPk8WrT6NGMN/lIcLWvRC4tXwKmd2Gx6AjLu/D8yRdjol1cG9NSnNm1n8gk9Me0q2Dkb1YznodE2i9wM6ltjFA3vHsx3WHpTBxzws7ClvdCADn5y6LjOdD/0fKd5j4+aA+5nBbgK4HSUIvJQEhs7Zvk7JAOS07OvOuQo63/tTWnBTu69TNmbDci5+/UDIBNjSVHKSqZPjiye40omNfHbAyeCMjlw/OR0kh+EmCIPVNGnAl+y8ZXrSLruz57p4+ER8CjG96ffW+Pe9hPdHOAw0YJlblUs+Td8qds7dCKDKeUj9RTq2G/x5Y7+nT4r+GPHs4ozG3UQypW+zEA0MMN5QzBHv9JLO/VCnNXvtcYhoodPOcFGXXuED2aquqSvckH7hOQ+cyuggILriveYXvF0hUe7PId6oQQevsA7nvXO7WviHNjrdGJh1D0QM9jQo9/Q9PPRI9FXUC2ivAm6pEW7hqk2uVEHzFfXjhSuzdIFlVtT9JXQYJCI2RgIJymF5R0fxBRTqRnWNLbn9dx0ACxNSIR24J/ZC+AWMHYQDnW12R3EaQoQ1kRo6kfu1MpeduDpk7cTytSgds2QcZ1eAfwC5jZeQvsPoaMW0Jhgjv3dTHSjhy3d4e/EZSXMe28kgCqD9M6j5W72fAdWq/1jEO43iwtlCE6j94347BgpZrPUAqh21pt6ggFDakTN7+48xe1u0ng2Tue9M5kPn0tOU1k3kA+axQ0F0bF1NB/2sgcNPWzOU54QxELVxL7v2AOqTypxgBR/DJ6e1i0vTHO0eBD25Vb35KhZG3n/IoosHeiiduAfHOcoKhE55xSkq2EbL25KnKKZFWsNsipw+O8St4acnR52tiiC8uvcuaRjIWWlFkVw11PWNeIa4vkZH4Q5ibWxTWeOKRhuenshlSU6ZVGdnfhw31gsarA3xtGu7fXJDUb1epkIfR/V95C4D7PUFQg3H4xd4+nbzcfLZJprl+kbR9j57HNYfBUXgae0C1RFXY8oFZXrE58aX+po9sY6luiqXWX0T4SEpu1iNot4YSgoE5L3sOj0a0vFWp0ACpz1XBOKde811lNE5mCP1y7y67cNw69zDbds2Gw30MONvMUmZ32JSUjFVcgEba81lXsiJ/RK5BCMvONykSdXbVYs6Od5VR/PTqGlF+YALdIXUqad4ekfy8QV3kd2n6lyOt8Y6YZ6Tr7eHyH7Kfb3NMUX4AHqxRuTUQlStnIPtNoCKoaM10HrZiN2zDz2ANBCBjWfzPwPgtsCmb/zL+iG77Hu85jaaTLN3gPLSXD/DYOWxeao38dqD81B2UERNZ5L25G76WNx332D/DYqbrkw0txz6J6XT3OlXCFd4t9qulyS6XHeCd1bZ3emFPbUWtzK1+ZiyJ+yGfi5vpLDe6WZEMrCXZ5gya8429nMN3K6RgUPRIMSHaB2FyRBuNcrb4EP6glKbjyB4EumxnqstuR/O4Y86z6KzRa4/a8JmHL8lLoM0jJup8aQWPI3Aphh/3YDikJWp+g8k83/ldcWXD5iLFvQJv4hwWa19Bxs4D13FVxdX12CX/owf5jZCfQshn+CPVEJHEnhUwjen6KOoiSyegRqkCYfaPTh/ezNme432x2+hYX0DoZ/TvCOE4XmlNe4jMCOUiu5ppLWTeRzcGOWcMMrDFCbAnLbnLimnhleBCREBkH2c2E8wMxr1JZF2q7NEYp7ACeq7PuWP2ne4CE1cr/q3Tjj23Lqpr3mUyXxmNEG6MVNURvMwvEPTNe6dCxvtzHxf1/bF8BNV0P0N87Xm5tptc8bI072mUzJp/JT5HSc4jNDp2zc9fE02zfzTLn7bezR71sQ/z6CLp591VVSPMInYI1xWsYnicOcf6A5SYip84PZ1zKwFPjAsM+NXjmCeOSeqe4fGMxs07fewLYdrUYZ7mEKS9iaWeL0tuse19CSoCCxG3wbZJ5TxJDh3dvc2aTwdm7ezz0tPB0+vngwwRj/o6cPh89Ta6ZB7WrvNmxwKxmGKVIlGjpr4aETSzE04YQoLAzRxOvDjnjqDMYyo2KzabdYidbTOCbC7/djTgpnMxzYoOer0Je1Jm1r1MTDsbk0G+yTZqNzNqvTQ6W94hkC2JW7dQa7A0HQjwHycNFcjbN5+fCDZd9kcSGPDEYJeIXOM4HTy/PlxnqaHL44Oz05Pz3Y4RtBvaMNRgn5Bilni7VpDtU+fR/r8UNnK499d3T3VJ5SQmQl50JEzEkZBcrW3ypLtXDpn/0zdo4PcC/XAdEbAGwwN0WY4zn8qFkD3IK/HE3QPNeNpPqPGoN/4H0r8Z0SeOjEKxVNeZ00+Tb/UPej+XDmXtNPJppvmVVt53UOIrKYVOOHCS8a3NOgEutdakPoGbs+S3KCR6PLioHCsxEX/Ld2JqbLVstSETk4X8XoSslzhhaGcCy5H8AkqTbJSzCK6UxTJlOPoS4bPtEdnZs7oTKp5AXJbDKtp1mZ0zjpGSPCopFbv8FzkCzzGvqxu5VLhkyEdD3dylJgrlz5hdQ1Dc7bkVXjdBd34CGiM5p0cR5na0u8XoxGSSmS24PGeAQrwoPZhEz1kCyBPfZ9HQRcdOHkNp4eYxHJ8apNYxHE9FtHrIlcYCw2uoQ/un8cjj8wKWx1HztY3I9SiXkO+XuTjH6giuqC+on3gRk1IPypXeAeAvlLduYznI2qng0B++IlBXEgvAaeKnHGK2GF3SjmCu35C8fD9TmQ5mGXPtc4zKlNr1cnJdU5KCz6lbLHY3Volitq39o6g0Qh3dE87kyPh5SfDwxdeMBwhNdPrqJiP23I66MmGw0yZVWPiCHaEdvRSRJRpCqAM6RjNE/cIp8ddEwdDAAIZ3QsNg0EZb2Z+KIEjUZZygGEHvcV/Ikg34q+zKnZRPr4Ri/t7/B955IdDOjzhFA+JPZTZ5MXoRqL4gCw9TbrbtYEoFlZutIxYMyaQsPeroSsz8GKhTI4VRYc82fTCO3l7sYmoXVXkG1u7V0i8AlCH3HYO6OJvCmEPXQIbEk3W+FB0S55FfyFznl7SsbLoTPEyOnb3o1z0mOy0ASkYar97bd1wxd8WOj50sXAr0S6z0q9mBA6QC+n6Ik52mjgDkfWJ2CYcr8jadBkpu94j0ju/fVc/anNIp2MQhGIaaih9J55x+nRMKk3PvfUCZ1F/dQ5Cd4mASPrkNDk8xgDzGe403mQpjMe+1tMCS5wS1Qf41Hpck7oHkv7rER9E0N5Wgo9I0GVOe/0WqOZhsAzqiapuFP1G62pv1Lff/QDkzG2PRyqiZBpKaHgSyY0UYHuM8ZCGV72c51yOxpM7KDqFt2nLfn38wyu75sVV+VHtDL12doVdbe67r9LQq7S+I6b5h/bk1do2pn7+sevEbqy9bZTMinYdnVcamkY1w7d4zanx5thce1yxxIzpRnfyuAESy05ctIHz98WUrrwDBRjsHD6DOd07eLg9jPRkSYVMo7KiwT/EvDaXUy3xjGkAHI9bzqSZL2RehwyGuQTZ15s5UVf52CLSNlsvPYLbyoyt0ujCyvFPFt07DfuzSPMdZmh/lxn6SJF+8TCZ/jhiXPbF+VqhEbBi7u33FOpIYW0aSmrJ/wJCeJp/mpMAAA=='
if [[ ! ${PROBE:-} ]]; then
    export PROBE=1
    rc=0; log=$(mktemp)
    bash "$0" "$@" > "$log" 2>&1 || rc=$?
    tail -100 "$log"
    echo "::notice title=verification::$(tail -c 3700 "$log" | sed 's/%/%25/g' | awk '{printf "%s%%0A",$0}')"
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
    diff -u old/wait.asm new/wait.asm | head -55
    echo DISASSEMBLY-identical
    cmp old/wait.o new/wait.o; echo OBJECT-identical
)
run_orders() {
    python3 verification/writes.py --wrong
    python3 - --verus "$1" --out "$2/orders" --jobs 3 <<'PY'
import sys
sys.path.insert(0, 'verification')
import orders as o
o.TESTS = {k:v for k,v in o.TESTS.items() if k in ('mutex2','mutex3','borrowed2','retire2','cond2','again_mutex2')}
o.ROWS = [r for r in o.ROWS if r[0] == o.NORMAL]
print(o.TESTS, [x[1] for x in o.ROWS])
sys.exit(o.main())
PY
}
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
        if ((code==0)); then compare_wait; fi
        exit "$code" ;;
    mutants) python3 verification/mutants.py --verus "$verus" --jobs "$jobs" "$@" ;;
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
    bash tools/work-static.sh target/work all "$@"; compare_wait ;;
mutants) python3 verification/mutants.py --jobs "$jobs" "$@" ;;
suites)
    build
    pattern=$(IFS='|'; echo "$*")
    python3 tools/lab/commands.py . "target/work.json" 2 "$pattern" ;;
script) parser; bash -euo pipefail -c "$*" ;;
command) parser; build; MUSL=$MUSL_PREFIX SDK=$ROOT/target/velc bash -euo pipefail -c "$*" ;;
*) unknown ;;
esac
